//! MP4 decoding with the Media Foundation Source Reader: BGRA video frames and 48 kHz 16-bit stereo PCM.

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Variant::{VT_I8, VT_UI8};
use windows::core::HSTRING;

pub const RATE: u32 = 48_000;

fn mf_init() -> Result<(), String> {
    // SAFETY: COM/MF initialisation for the calling thread; repeated calls are allowed.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(|e| e.to_string())
    }
}

fn e(x: windows::core::Error) -> String {
    x.to_string()
}

pub struct Decoder {
    reader: IMFSourceReader,
    pub width: u32,
    pub height: u32,
    pub duration: f64,
    pub has_audio: bool,
    stride: i32,
}

/// `MF_PD_DURATION` of the media source, in seconds.
fn presentation_duration(reader: &IMFSourceReader) -> Option<f64> {
    // SAFETY: the PROPVARIANT is read according to its type tag; VT_UI8 owns no memory.
    unsafe {
        let pv = reader
            .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
            .ok()?;
        let v = &pv.Anonymous.Anonymous;
        (v.vt == VT_UI8 && v.Anonymous.uhVal > 0).then(|| v.Anonymous.uhVal as f64 / 1e7)
    }
}

impl Decoder {
    pub fn open(path: &std::path::Path) -> Result<Self, String> {
        mf_init()?;
        // SAFETY: standard Source Reader setup; COM objects are reference counted.
        unsafe {
            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 1).map_err(e)?;
            let attrs = attrs.ok_or("attributes")?;
            attrs
                .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
                .map_err(e)?;
            let reader =
                MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attrs).map_err(e)?;
            // the length the media source already knows; the MP4 header only when it does not
            // tell (read without the media data)
            let duration = presentation_duration(&reader)
                .or_else(|| crate::mp4::inspect_file(path).map(|i| i.duration_s))
                .unwrap_or(0.0);
            let v = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let a = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
            let mt = MFCreateMediaType().map_err(e)?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(e)?;
            mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
                .map_err(e)?;
            reader.SetCurrentMediaType(v, None, &mt).map_err(e)?;
            let cur = reader.GetCurrentMediaType(v).map_err(e)?;
            let size = cur.GetUINT64(&MF_MT_FRAME_SIZE).map_err(e)?;
            let (width, height) = ((size >> 32) as u32, size as u32);
            // RGB32 without an explicit stride attribute is bottom-up (negative stride)
            let stride = cur
                .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                .map(|s| s as i32)
                .unwrap_or(-((width * 4) as i32));
            let at = MFCreateMediaType().map_err(e)?;
            at.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
                .map_err(e)?;
            at.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).map_err(e)?;
            at.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2).map_err(e)?;
            at.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)
                .map_err(e)?;
            at.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(e)?;
            let has_audio = reader.SetCurrentMediaType(a, None, &at).is_ok();
            Ok(Self {
                reader,
                width,
                height,
                duration,
                has_audio,
                stride,
            })
        }
    }

    pub fn seek(&mut self, secs: f64) -> Result<(), String> {
        let pv = PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_I8,
                    wReserved1: 0,
                    wReserved2: 0,
                    wReserved3: 0,
                    Anonymous: PROPVARIANT_0_0_0 {
                        hVal: (secs.max(0.0) * 10_000_000.0) as i64,
                    },
                }),
            },
        };
        // SAFETY: valid PROPVARIANT (VT_I8) for the duration of the call.
        unsafe {
            self.reader
                .SetCurrentPosition(&windows::core::GUID::zeroed(), &pv)
                .map_err(e)
        }
    }

    /// Next decoded frame of `stream`; `None` at the end.
    fn read(&mut self, stream: u32) -> Result<Option<(f64, Vec<u8>)>, String> {
        // SAFETY: buffers are locked/unlocked in pairs.
        unsafe {
            loop {
                let mut flags = 0u32;
                let mut ts = 0i64;
                let mut sample = None;
                self.reader
                    .ReadSample(
                        stream,
                        0,
                        None,
                        Some(&mut flags),
                        Some(&mut ts),
                        Some(&mut sample),
                    )
                    .map_err(e)?;
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return Ok(None);
                }
                let Some(sample) = sample else { continue };
                let buf = sample.ConvertToContiguousBuffer().map_err(e)?;
                let mut ptr = std::ptr::null_mut();
                let mut len = 0u32;
                buf.Lock(&mut ptr, None, Some(&mut len)).map_err(e)?;
                let data = std::slice::from_raw_parts(ptr, len as usize).to_vec();
                let _ = buf.Unlock();
                return Ok(Some((ts as f64 / 10_000_000.0, data)));
            }
        }
    }

    /// Next video frame as top-down BGRA (alpha forced to 255).
    pub fn next_frame(&mut self) -> Result<Option<(f64, Vec<u8>)>, String> {
        let Some((t, data)) = self.read(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)? else {
            return Ok(None);
        };
        let (w, h) = (self.width as usize, self.height as usize);
        let row = w * 4;
        let mut out = vec![0u8; row * h];
        let stride = self.stride.unsigned_abs() as usize;
        for y in 0..h {
            // negative stride = bottom-up rows
            let src_row = if self.stride < 0 { h - 1 - y } else { y };
            let s = src_row * stride;
            if s + row <= data.len() {
                out[y * row..(y + 1) * row].copy_from_slice(&data[s..s + row]);
            }
        }
        for p in out.as_chunks_mut::<4>().0 {
            p[3] = 255;
        }
        Ok(Some((t, out)))
    }

    /// Next audio chunk: interleaved i16 stereo at 48 kHz.
    pub fn next_audio(&mut self) -> Result<Option<(f64, Vec<i16>)>, String> {
        if !self.has_audio {
            return Ok(None);
        }
        let Some((t, data)) = self.read(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32)? else {
            return Ok(None);
        };
        Ok(Some((
            t,
            data.as_chunks::<2>()
                .0
                .iter()
                .map(|c| i16::from_le_bytes([c[0], c[1]]))
                .collect(),
        )))
    }

    /// The frame shown at `secs` (RGBA image).
    pub fn frame_at(&mut self, secs: f64) -> Result<image::RgbaImage, String> {
        self.seek(secs)?;
        let mut last = None;
        while let Some((t, f)) = self.next_frame()? {
            last = Some(f);
            if t + 0.001 >= secs {
                break;
            }
        }
        let mut px = last.ok_or("no frame")?;
        for p in px.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        image::RgbaImage::from_raw(self.width, self.height, px).ok_or_else(|| "frame size".into())
    }
}
