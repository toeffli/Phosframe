//! Synchronous MP4 writer (Media Foundation Sink Writer): H.264 + AAC with back-pressure,
//! used for editing/export where frames are produced faster than real time.

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::HSTRING;

fn e(x: windows::core::Error) -> String {
    x.to_string()
}

/// The file being written: a new name next to the target, removed again unless the export finished
/// (an existing file at the target, or a source clip of the export, is replaced only by a complete one).
struct Partial {
    tmp: std::path::PathBuf,
    target: std::path::PathBuf,
    done: bool,
}

impl Partial {
    fn new(target: &std::path::Path) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let stem = target
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        // keeps the .mp4 extension: the sink writer picks the container by it
        let tmp = target.with_file_name(format!(
            "{stem}.writing-{}-{nonce:x}.mp4",
            std::process::id()
        ));
        Self {
            tmp,
            target: target.to_path_buf(),
            done: false,
        }
    }

    /// Puts the finished file in place of the target. If that fails (the target is open in
    /// another program), the finished export stays under its temporary name and the error says where.
    fn commit(mut self) -> Result<(), String> {
        self.done = true;
        std::fs::rename(&self.tmp, &self.target).map_err(|e| {
            format!(
                "{}: {e} (the finished video is {})",
                self.target.display(),
                self.tmp.display()
            )
        })
    }
}

impl Drop for Partial {
    fn drop(&mut self) {
        if !self.done {
            let _ = std::fs::remove_file(&self.tmp);
        }
    }
}

pub struct Mp4Writer {
    // dropped in this order: the writer lets go of the file before it is removed
    writer: IMFSinkWriter,
    file: Partial,
    video: u32,
    audio: Option<u32>,
    width: u32,
    height: u32,
    fps: u32,
    frames: u64,
    audio_frames: u64,
    /// Audio waiting to be interleaved with video (the sink writer stalls if one stream runs far ahead).
    pending: std::collections::VecDeque<i16>,
}

impl Mp4Writer {
    pub fn create(
        path: &std::path::Path,
        width: u32,
        height: u32,
        fps: u32,
        bitrate: u32,
        with_audio: bool,
    ) -> Result<Self, String> {
        // SAFETY: COM objects are reference counted; MF started for this thread.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(e)?;
            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 1).map_err(e)?;
            let attrs = attrs.ok_or("attributes")?;
            attrs
                .SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)
                .map_err(e)?;
            attrs
                .SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)
                .map_err(e)?;
            let file = Partial::new(path);
            let writer =
                MFCreateSinkWriterFromURL(&HSTRING::from(file.tmp.as_os_str()), None, &attrs)
                    .map_err(e)?;
            let pack = |a: u32, b: u32| ((a as u64) << 32) | b as u64;

            let out = MFCreateMediaType().map_err(e)?;
            out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(e)?;
            out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)
                .map_err(e)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, bitrate).map_err(e)?;
            out.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(e)?;
            out.SetUINT64(&MF_MT_FRAME_SIZE, pack(width, height))
                .map_err(e)?;
            out.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1)).map_err(e)?;
            out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))
                .map_err(e)?;
            let video = writer.AddStream(&out).map_err(e)?;

            let inp = MFCreateMediaType().map_err(e)?;
            inp.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(e)?;
            inp.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
                .map_err(e)?;
            inp.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(e)?;
            inp.SetUINT64(&MF_MT_FRAME_SIZE, pack(width, height))
                .map_err(e)?;
            inp.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1)).map_err(e)?;
            inp.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))
                .map_err(e)?;
            inp.SetUINT32(&MF_MT_DEFAULT_STRIDE, width * 4).map_err(e)?; // top-down rows
            writer.SetInputMediaType(video, &inp, None).map_err(e)?;

            let audio = if with_audio {
                let ao = MFCreateMediaType().map_err(e)?;
                ao.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
                    .map_err(e)?;
                ao.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC).map_err(e)?;
                ao.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2).map_err(e)?;
                ao.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 48_000)
                    .map_err(e)?;
                ao.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(e)?;
                ao.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000)
                    .map_err(e)?;
                let a = writer.AddStream(&ao).map_err(e)?;
                let ai = MFCreateMediaType().map_err(e)?;
                ai.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
                    .map_err(e)?;
                ai.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).map_err(e)?;
                ai.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2).map_err(e)?;
                ai.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 48_000)
                    .map_err(e)?;
                ai.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(e)?;
                ai.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4).map_err(e)?;
                ai.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 48_000 * 4)
                    .map_err(e)?;
                writer.SetInputMediaType(a, &ai, None).map_err(e)?;
                Some(a)
            } else {
                None
            };
            writer.BeginWriting().map_err(e)?;
            Ok(Self {
                file,
                writer,
                video,
                audio,
                width,
                height,
                fps,
                frames: 0,
                audio_frames: 0,
                pending: Default::default(),
            })
        }
    }

    fn write(&self, stream: u32, data: &[u8], time: i64, dur: i64) -> Result<(), String> {
        // SAFETY: buffer is locked/unlocked in pairs and sized to `data`.
        unsafe {
            let buf = MFCreateMemoryBuffer(data.len() as u32).map_err(e)?;
            let mut ptr = std::ptr::null_mut();
            buf.Lock(&mut ptr, None, None).map_err(e)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
            buf.Unlock().map_err(e)?;
            buf.SetCurrentLength(data.len() as u32).map_err(e)?;
            let s = MFCreateSample().map_err(e)?;
            s.AddBuffer(&buf).map_err(e)?;
            s.SetSampleTime(time).map_err(e)?;
            s.SetSampleDuration(dur).map_err(e)?;
            self.writer.WriteSample(stream, &s).map_err(e)
        }
    }

    /// One BGRA frame (top-down, width×height×4) at the next frame slot.
    pub fn frame(&mut self, bgra: &[u8]) -> Result<(), String> {
        if bgra.len() != (self.width * self.height * 4) as usize {
            return Err("frame size mismatch".into());
        }
        let dur = 10_000_000 / self.fps as i64;
        self.write(self.video, bgra, self.frames as i64 * dur, dur)?;
        self.frames += 1;
        // keep audio within one frame of the video
        let due = (self.frames * 48_000 / self.fps as u64) as usize * 2;
        let have = (self.audio_frames as usize) * 2;
        if self.audio.is_some() && due > have {
            let n = (due - have).min(self.pending.len()) / 2 * 2;
            if n > 0 {
                let chunk: Vec<i16> = self.pending.drain(..n).collect();
                self.write_audio(&chunk)?;
            }
        }
        Ok(())
    }

    /// Interleaved 48 kHz stereo i16 samples, appended after the previous ones.
    pub fn audio(&mut self, pcm: &[i16]) -> Result<(), String> {
        if self.audio.is_some() {
            self.pending.extend(pcm.iter().copied());
        }
        Ok(())
    }

    fn write_audio(&mut self, pcm: &[i16]) -> Result<(), String> {
        let Some(a) = self.audio else { return Ok(()) };
        if pcm.is_empty() {
            return Ok(());
        }
        let frames = (pcm.len() / 2) as u64;
        let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
        let t = (self.audio_frames as i64) * 10_000_000 / 48_000;
        let d = (frames as i64) * 10_000_000 / 48_000;
        self.write(a, &bytes, t, d)?;
        self.audio_frames += frames;
        Ok(())
    }

    pub fn frames_written(&self) -> u64 {
        self.frames
    }

    pub fn finish(mut self) -> Result<(), String> {
        while !self.pending.is_empty() {
            let n = self.pending.len().min(9600);
            let chunk: Vec<i16> = self.pending.drain(..n).collect();
            self.write_audio(&chunk)?;
        }
        // SAFETY: finalises the file; the writer is released before the file is moved into place.
        unsafe { self.writer.Finalize().map_err(e)? };
        let Self { file, writer, .. } = self;
        drop(writer);
        file.commit()
    }
}
