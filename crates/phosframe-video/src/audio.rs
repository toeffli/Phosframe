//! WASAPI capture of system audio (loopback of the default output) and the default microphone,
//! mixed to 48 kHz stereo 16-bit PCM. Output is paced by the recording clock: missing input
//! (silence on loopback, device hiccups) is filled with zeros so audio never drifts from video.

use crate::Shared;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use wasapi::{
    AudioCaptureClient, AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode,
    WaveFormat,
};

pub const RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BYTES_PER_FRAME_F32: usize = 4 * CHANNELS;

struct Source {
    _client: AudioClient,
    capture: AudioCaptureClient,
    queue: VecDeque<u8>,
}

fn open(loopback: bool) -> Result<Source, String> {
    let en = DeviceEnumerator::new().map_err(|x| x.to_string())?;
    let device = en
        .get_default_device(if loopback {
            Direction::Render
        } else {
            Direction::Capture
        })
        .map_err(|x| x.to_string())?;
    let mut client = device.get_iaudioclient().map_err(|x| x.to_string())?;
    let fmt = WaveFormat::new(32, 32, SampleType::Float, RATE as usize, CHANNELS, None);
    let (def, _) = client.get_device_period().map_err(|x| x.to_string())?;
    let mode = StreamMode::PollingShared {
        autoconvert: true,
        buffer_duration_hns: def * 4,
    };
    // capture direction on a render device = loopback
    client
        .initialize_client(&fmt, Direction::Capture, mode, None)
        .map_err(|x| x.to_string())?;
    let capture = client.get_audiocaptureclient().map_err(|x| x.to_string())?;
    client.start_stream().map_err(|x| x.to_string())?;
    Ok(Source {
        _client: client,
        capture,
        queue: VecDeque::new(),
    })
}

pub struct Mixer {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// Mixes two f32 stereo streams into interleaved i16 (soft clip).
pub fn mix_to_i16(a: &[f32], b: &[f32], out: &mut Vec<u8>) {
    let n = a.len().max(b.len());
    out.clear();
    out.reserve(n * 2);
    for i in 0..n {
        let s = a.get(i).copied().unwrap_or(0.0) + b.get(i).copied().unwrap_or(0.0);
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
}

fn take_f32(q: &mut VecDeque<u8>, frames: usize) -> Vec<f32> {
    let want = frames * BYTES_PER_FRAME_F32;
    let have = q.len().min(want) / 4 * 4;
    let bytes: Vec<u8> = q.drain(..have).collect();
    let mut v: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    v.resize(frames * CHANNELS, 0.0);
    v
}

impl Mixer {
    pub fn start(
        want_system: bool,
        want_mic: bool,
        shared: Arc<Shared>,
        sink: impl Fn(&[u8]) + Send + 'static,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("audio-mixer".into())
            .spawn(move || {
                let _ = wasapi::initialize_mta();
                let mut sys = if want_system {
                    open(true)
                        .map_err(|e| tracing::error!("system audio: {e}"))
                        .ok()
                } else {
                    None
                };
                let mut mic = if want_mic {
                    open(false)
                        .map_err(|e| tracing::error!("microphone: {e}"))
                        .ok()
                } else {
                    None
                };
                let _ =
                    ready_tx.send(sys.is_some() || mic.is_some() || (!want_system && !want_mic));
                let mut sent_frames: u64 = 0;
                let mut pcm = vec![];
                let mut was_paused = false;
                while !stop2.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(10));
                    for s in [&mut sys, &mut mic].into_iter().flatten() {
                        let _ = s.capture.read_from_device_to_deque(&mut s.queue);
                    }
                    if shared.clock.is_paused() {
                        // drop what arrives while paused
                        for s in [&mut sys, &mut mic].into_iter().flatten() {
                            s.queue.clear();
                        }
                        was_paused = true;
                        continue;
                    }
                    if was_paused {
                        was_paused = false;
                    }
                    let due = (shared.clock.active().as_secs_f64() * RATE as f64) as u64;
                    if due <= sent_frames {
                        continue;
                    }
                    let frames = (due - sent_frames) as usize;
                    let a = sys
                        .as_mut()
                        .map(|s| take_f32(&mut s.queue, frames))
                        .unwrap_or_default();
                    let mut b = mic
                        .as_mut()
                        .map(|s| take_f32(&mut s.queue, frames))
                        .unwrap_or_default();
                    // level meter and mute (from the recording bar)
                    if shared.mic_muted.load(Ordering::Relaxed) {
                        b.iter_mut().for_each(|v| *v = 0.0);
                    }
                    let peak = b.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                    shared
                        .mic_level
                        .store((peak.min(1.0) * 1000.0) as u32, Ordering::Relaxed);
                    let silence = vec![0.0f32; frames * CHANNELS];
                    mix_to_i16(if a.is_empty() { &silence } else { &a }, &b, &mut pcm);
                    sink(&pcm);
                    sent_frames = due;
                    // keep queues from growing if a device delivers faster than the clock
                    for s in [&mut sys, &mut mic].into_iter().flatten() {
                        let max = RATE as usize / 2 * BYTES_PER_FRAME_F32;
                        if s.queue.len() > max {
                            let extra = s.queue.len() - max;
                            s.queue
                                .drain(..extra / BYTES_PER_FRAME_F32 * BYTES_PER_FRAME_F32);
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(true) => Ok(Self {
                stop,
                thread: Some(thread),
            }),
            Ok(false) => {
                stop.store(true, Ordering::Relaxed);
                Err("no audio device could be opened".into())
            }
            Err(_) => Ok(Self {
                stop,
                thread: Some(thread),
            }),
        }
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Records the default microphone (e.g. narration) until stopped; returns 48 kHz stereo i16.
pub struct MicRecorder {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<Vec<i16>>>,
    pub level: Arc<std::sync::atomic::AtomicU32>,
}

impl MicRecorder {
    pub fn start() -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let level = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let (s2, l2) = (stop.clone(), level.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let _ = wasapi::initialize_mta();
            let mut src = match open(false) {
                // nobody waits any more (the start timed out): let the microphone go
                Ok(s) if tx.send(Ok(())).is_ok() && !s2.load(Ordering::Relaxed) => s,
                Ok(_) => return vec![],
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return vec![];
                }
            };
            let mut out: Vec<i16> = vec![];
            while !s2.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(20));
                let _ = src.capture.read_from_device_to_deque(&mut src.queue);
                let n = src.queue.len() / BYTES_PER_FRAME_F32;
                if n == 0 {
                    continue;
                }
                let f = take_f32(&mut src.queue, n);
                let peak = f.iter().fold(0f32, |m, s| m.max(s.abs()));
                l2.store((peak * 1000.0) as u32, Ordering::Relaxed);
                let mut pcm = vec![];
                mix_to_i16(&f, &[], &mut pcm);
                out.extend(
                    pcm.as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| i16::from_le_bytes([c[0], c[1]])),
                );
            }
            out
        });
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(Self {
                stop,
                thread: Some(thread),
                level,
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => {
                // the thread may still open the device later: it stops at once then
                stop.store(true, Ordering::Relaxed);
                drop(rx);
                Err("microphone did not start".into())
            }
        }
    }

    pub fn stop(mut self) -> Vec<i16> {
        self.stop.store(true, Ordering::Relaxed);
        self.thread
            .take()
            .and_then(|t| t.join().ok())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_clips_and_pads() {
        let mut out = vec![];
        mix_to_i16(&[0.5, 0.8], &[0.25], &mut out);
        let s: Vec<i16> = out
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(s, vec![24575, 26214]);
        mix_to_i16(&[0.9], &[0.9], &mut out);
        assert_eq!(i16::from_le_bytes([out[0], out[1]]), 32767, "clipped");
        let mut q: VecDeque<u8> = 1.0f32.to_le_bytes().iter().copied().collect();
        let v = take_f32(&mut q, 2);
        assert_eq!(
            v,
            vec![1.0, 0.0, 0.0, 0.0],
            "short input padded with silence"
        );
    }
}
