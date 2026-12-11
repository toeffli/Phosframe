//! Screen recording: Windows.Graphics.Capture frames → (crop, cursor effects) → Media Foundation
//! encoder (hardware H.264/HEVC when available) + WASAPI system audio and microphone mixed to AAC.

pub mod audio;
pub mod decode;
pub mod denoise;
pub mod edit;
pub mod effects;
pub mod encode;
pub mod keys;
pub mod mp4;
pub mod remux;
pub mod webcam;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::encoder::{
    AudioSettingsBuilder, ContainerSettingsBuilder, VideoEncoder, VideoSettingsBuilder,
    VideoSettingsSubType,
};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    H264,
    Hevc,
}

#[derive(Clone, Debug)]
pub struct RecordOptions {
    /// HMONITOR of the monitor to record.
    pub monitor: isize,
    /// Monitor origin in virtual-desktop pixels (for mapping the pointer).
    pub monitor_origin: (i32, i32),
    /// Region inside the monitor (x, y, w, h); `None` = whole monitor.
    pub crop: Option<(u32, u32, u32, u32)>,
    pub fps: u32,
    pub bitrate: u32,
    pub codec: Codec,
    pub system_audio: bool,
    pub microphone: bool,
    pub show_cursor: bool,
    pub highlight_cursor: bool,
    pub click_rings: bool,
    /// Webcam picture-in-picture: (device index, corner, shape, width fraction).
    pub webcam: Option<(usize, webcam::Corner, webcam::Shape, f32)>,
    /// Remove a green screen behind the webcam picture.
    pub chroma_key: bool,
    pub output: PathBuf,
    /// Crash-safe: short MP4 parts while recording (a crash loses at most one), joined at the end.
    pub crash_safe: bool,
    /// Show shortcuts and special keys (Ctrl+C, Enter …) at the bottom of the video.
    pub keystrokes: bool,
}

/// Recording clock: elapsed active (non-paused) time.
pub struct Clock {
    start: Instant,
    paused_total: Mutex<Duration>,
    paused_at: Mutex<Option<Instant>>,
}

impl Clock {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            paused_total: Mutex::new(Duration::ZERO),
            paused_at: Mutex::new(None),
        }
    }
    pub fn active(&self) -> Duration {
        let paused = *self.paused_total.lock().unwrap_or_else(|e| e.into_inner());
        let current = self
            .paused_at
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map(|t| t.elapsed())
            .unwrap_or_default();
        self.start.elapsed().saturating_sub(paused + current)
    }
    pub fn is_paused(&self) -> bool {
        self.paused_at.lock().map(|p| p.is_some()).unwrap_or(false)
    }
    fn set_paused(&self, on: bool) {
        let mut at = self.paused_at.lock().unwrap_or_else(|e| e.into_inner());
        match (on, *at) {
            (true, None) => *at = Some(Instant::now()),
            (false, Some(t)) => {
                *self.paused_total.lock().unwrap_or_else(|e| e.into_inner()) += t.elapsed();
                *at = None;
            }
            _ => {}
        }
    }
}

pub struct Shared {
    pub encoder: Mutex<Option<VideoEncoder>>,
    pub clock: Clock,
    pub stop: AtomicBool,
    pub frames: AtomicU64,
    pub error: Mutex<Option<String>>,
    opts: RecordOptions,
    effects: Mutex<effects::CursorFx>,
    size: (u32, u32),
    cam: Option<webcam::Latest>,
    /// Shapes drawn on screen during the recording (screen annotation), in frame pixels.
    pub ink: Mutex<Vec<effects::Stroke>>,
    /// Left clicks: (seconds, x, y) normalised to the recorded area — used for automatic zoom.
    pub clicks: Mutex<Vec<(f64, f32, f32)>>,
    /// Microphone muted during the recording (the recording gets silence instead).
    pub mic_muted: AtomicBool,
    /// Loudest microphone sample of the last ~10 ms, 0..=1000 (for a level meter).
    pub mic_level: AtomicU32,
    /// Crash-safe mode: the recording is split into finished MP4 parts.
    seg: Mutex<Seg>,
    keys: Option<keys::Shown>,
    factory: EncoderFactory,
}

/// Opens the encoder of a new crash-safe part.
type EncoderFactory = Box<dyn Fn(&std::path::Path) -> Result<VideoEncoder, String> + Send + Sync>;

#[derive(Default)]
struct Seg {
    /// Clock ticks (100 ns) where the current part started.
    start: i64,
    parts: Vec<PathBuf>,
    finishing: Vec<std::thread::JoinHandle<Result<(), String>>>,
}

/// Length of one part in crash-safe mode (a crash loses at most the part being written).
fn segment_ticks() -> i64 {
    let secs: i64 = std::env::var("PHOSFRAME_SEGMENT_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    secs.max(1) * 10_000_000
}

struct Handler {
    shared: Arc<Shared>,
    buf: Vec<u8>,
}

impl GraphicsCaptureApiHandler for Handler {
    type Flags = Arc<Shared>;
    type Error = String;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Self {
            shared: ctx.flags,
            buf: vec![],
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        let s = self.shared.clone();
        if s.stop.load(Ordering::Relaxed) {
            control.stop();
            return Ok(());
        }
        if s.clock.is_paused() {
            return Ok(());
        }
        let (w, h) = s.size;
        let (x, y) = s.opts.crop.map(|c| (c.0, c.1)).unwrap_or((0, 0));
        let fb = if s.opts.crop.is_some() || frame.width() != w || frame.height() != h {
            let ex = (x + w).min(frame.width());
            let ey = (y + h).min(frame.height());
            frame.buffer_crop(x, y, ex, ey)
        } else {
            frame.buffer()
        };
        let fb = fb.map_err(|e| e.to_string())?;
        let (fw, fh) = (fb.width(), fb.height());
        let mut scratch = vec![];
        let data = fb.as_nopadding_buffer(&mut scratch);
        // the encoder needs exactly w×h; pad with black if the window/monitor shrank
        self.buf.clear();
        if fw == w && fh == h {
            self.buf.extend_from_slice(data);
        } else {
            self.buf.resize((w * h * 4) as usize, 0);
            for row in 0..fh.min(h) {
                let n = (fw.min(w) * 4) as usize;
                let src = (row * fw * 4) as usize;
                let dst = (row * w * 4) as usize;
                self.buf[dst..dst + n].copy_from_slice(&data[src..src + n]);
            }
        }
        if let (Some(cam), Some((_, corner, shape, size))) = (&s.cam, s.opts.webcam)
            && let Ok(latest) = cam.lock()
            && let Some((cw, ch, px)) = latest.as_ref()
        {
            webcam::composite(
                &mut self.buf,
                w,
                h,
                px,
                *cw,
                *ch,
                corner,
                shape,
                size,
                s.opts.chroma_key,
            );
        }
        if let Ok(ink) = s.ink.lock() {
            for st in ink.iter() {
                effects::draw_stroke(&mut self.buf, w, h, st);
            }
        }
        {
            // click tracking always runs (automatic zoom needs it); drawing only when enabled
            let origin = (
                s.opts.monitor_origin.0 + x as i32,
                s.opts.monitor_origin.1 + y as i32,
            );
            if let Ok(mut fx) = s.effects.lock() {
                let mut scratch = Vec::new();
                let target = if s.opts.highlight_cursor || s.opts.click_rings {
                    &mut self.buf
                } else {
                    &mut scratch
                };
                fx.draw(target, w, h, origin, s.opts.highlight_cursor, true);
                let t = s.clock.active().as_secs_f64();
                if let Ok(mut cl) = s.clicks.lock() {
                    for (cx, cy) in fx.new_clicks.drain(..) {
                        let (nx, ny) = (
                            (cx - origin.0) as f32 / w as f32,
                            (cy - origin.1) as f32 / h as f32,
                        );
                        if (0.0..=1.0).contains(&nx) && (0.0..=1.0).contains(&ny) {
                            cl.push((t, nx, ny));
                        }
                    }
                }
            }
        }
        if let Some(k) = &s.keys
            && let Some(text) = keys::KeyHook::current(k)
        {
            edit::burn_label(&mut self.buf, w, h, &text);
        }
        // Media Foundation reads uncompressed RGB32 bottom-up: flip the rows so the video is upright
        let row = (w * 4) as usize;
        for y in 0..(h as usize / 2) {
            let (top, bottom) = self.buf.split_at_mut((h as usize - 1 - y) * row);
            top[y * row..(y + 1) * row].swap_with_slice(&mut bottom[..row]);
        }
        let ticks = (s.clock.active().as_nanos() / 100) as i64;
        let mut base = 0;
        if s.opts.crash_safe
            && let Ok(mut seg) = s.seg.lock()
        {
            if ticks - seg.start >= segment_ticks() {
                // next part: a new encoder takes over, the finished part is closed in the background
                let path = remux::segment_path(&s.opts.output, seg.parts.len() + 1);
                match (s.factory)(&path) {
                    Ok(new) => {
                        let old = s.encoder.lock().ok().and_then(|mut e| e.replace(new));
                        if let Some(old) = old {
                            seg.finishing.push(std::thread::spawn(move || {
                                old.finish().map_err(|e| {
                                    tracing::warn!("finishing a part: {e}");
                                    e.to_string()
                                })
                            }));
                        }
                        seg.parts.push(path);
                        seg.start = ticks;
                    }
                    Err(e) => tracing::warn!("next part: {e}"),
                }
            }
            base = seg.start;
        }
        if let Ok(mut enc) = s.encoder.lock()
            && let Some(e) = enc.as_mut()
            && let Err(err) = e.send_frame_buffer(&self.buf, ticks - base)
        {
            *s.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(err.to_string());
            s.stop.store(true, Ordering::Relaxed);
        }
        s.frames.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

pub struct Recording {
    pub shared: Arc<Shared>,
    _keys: Option<keys::KeyHook>,
    capture: Option<windows_capture::capture::CaptureControl<Handler, String>>,
    audio: Option<audio::Mixer>,
    _camera: Option<webcam::Camera>,
}

impl Recording {
    pub fn start(opts: RecordOptions) -> Result<Self, String> {
        let monitor = Monitor::from_raw_hmonitor(opts.monitor as *mut std::ffi::c_void);
        let (mw, mh) = (
            monitor.width().map_err(|e| e.to_string())?,
            monitor.height().map_err(|e| e.to_string())?,
        );
        // H.264/HEVC need even dimensions
        let (w, h) = match opts.crop {
            Some((_, _, w, h)) => (w & !1, h & !1),
            None => (mw & !1, mh & !1),
        };
        if w < 16 || h < 16 {
            return Err("recording area too small".into());
        }
        let with_audio = opts.system_audio || opts.microphone;
        if let Some(d) = opts.output.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let (codec, fps, bitrate) = (opts.codec, opts.fps, opts.bitrate);
        let factory = move |path: &std::path::Path| -> Result<VideoEncoder, String> {
            let video = VideoSettingsBuilder::new(w, h)
                .sub_type(match codec {
                    Codec::H264 => VideoSettingsSubType::H264,
                    Codec::Hevc => VideoSettingsSubType::HEVC,
                })
                .frame_rate(fps)
                .bitrate(bitrate);
            let audio = AudioSettingsBuilder::new()
                .sample_rate(audio::RATE)
                .channel_count(2)
                .bit_per_sample(16)
                .disabled(!with_audio);
            VideoEncoder::new(video, audio, ContainerSettingsBuilder::default(), path)
                .map_err(|e| e.to_string())
        };
        let mut seg = Seg::default();
        let first = if opts.crash_safe {
            let p = remux::segment_path(&opts.output, 1);
            seg.parts.push(p.clone());
            p
        } else {
            opts.output.clone()
        };
        let encoder = factory(&first)?;
        let camera = match opts.webcam {
            Some((i, ..)) => match webcam::Camera::start(i) {
                Ok(c) => Some(c),
                Err(e) => {
                    tracing::warn!("webcam: {e}");
                    None
                }
            },
            None => None,
        };
        let key_hook = if opts.keystrokes {
            keys::KeyHook::start()
                .map_err(|e| tracing::warn!("keystroke overlay: {e}"))
                .ok()
        } else {
            None
        };
        let shared = Arc::new(Shared {
            encoder: Mutex::new(Some(encoder)),
            clock: Clock::new(),
            stop: AtomicBool::new(false),
            frames: AtomicU64::new(0),
            error: Mutex::new(None),
            effects: Mutex::new(effects::CursorFx::default()),
            size: (w, h),
            cam: camera.as_ref().map(|c| c.latest.clone()),
            ink: Mutex::new(vec![]),
            clicks: Mutex::new(vec![]),
            mic_muted: AtomicBool::new(false),
            mic_level: AtomicU32::new(0),
            opts: opts.clone(),
            seg: Mutex::new(seg),
            keys: key_hook.as_ref().map(|k| k.shown.clone()),
            factory: Box::new(factory),
        });
        let settings = Settings::new(
            monitor,
            if opts.show_cursor {
                CursorCaptureSettings::WithCursor
            } else {
                CursorCaptureSettings::WithoutCursor
            },
            DrawBorderSettings::WithoutBorder,
            SecondaryWindowSettings::Default,
            MinimumUpdateIntervalSettings::Custom(Duration::from_micros(
                1_000_000 / opts.fps.max(1) as u64,
            )),
            DirtyRegionSettings::Default,
            ColorFormat::Bgra8,
            shared.clone(),
        );
        let capture = Handler::start_free_threaded(settings).map_err(|e| e.to_string())?;
        let audio = if with_audio {
            let s2 = shared.clone();
            let started = audio::Mixer::start(
                opts.system_audio,
                opts.microphone,
                shared.clone(),
                move |pcm| {
                    if let Ok(mut enc) = s2.encoder.lock()
                        && let Some(e) = enc.as_mut()
                    {
                        let _ = e.send_audio_buffer(pcm, 0);
                    }
                },
            );
            match started {
                Ok(m) => Some(m),
                Err(err) => {
                    // The screen capture already runs: stop it (dropping its control does not),
                    // close the writer and remove the file it began (nothing is recorded yet).
                    shared.stop.store(true, Ordering::Relaxed);
                    let _ = capture.stop();
                    let enc = shared.encoder.lock().ok().and_then(|mut e| e.take());
                    if let Some(e) = enc {
                        let _ = e.finish();
                    }
                    let _ = std::fs::remove_file(&first);
                    return Err(err);
                }
            }
        } else {
            None
        };
        tracing::info!(
            "recording {w}x{h} @{} fps, audio sys={} mic={} → {}",
            opts.fps,
            opts.system_audio,
            opts.microphone,
            opts.output.display()
        );
        Ok(Self {
            shared,
            capture: Some(capture),
            audio,
            _camera: camera,
            _keys: key_hook,
        })
    }

    pub fn set_paused(&self, on: bool) {
        self.shared.clock.set_paused(on);
    }

    pub fn elapsed(&self) -> Duration {
        self.shared.clock.active()
    }

    pub fn frames(&self) -> u64 {
        self.shared.frames.load(Ordering::Relaxed)
    }

    /// Fails if the encoder reported an error while recording.
    pub fn failed(&self) -> Option<String> {
        self.shared.error.lock().ok().and_then(|e| e.clone())
    }

    /// Stops capture and audio, finalises the MP4 and returns its path.
    pub fn stop(mut self) -> Result<PathBuf, String> {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(a) = self.audio.take() {
            a.stop();
        }
        if let Some(c) = self.capture.take() {
            let _ = c.stop();
        }
        let enc = self
            .shared
            .encoder
            .lock()
            .map_err(|e| e.to_string())?
            .take();
        if let Some(e) = enc {
            e.finish().map_err(|e| e.to_string())?;
        }
        if let Some(err) = self.failed() {
            return Err(err);
        }
        let mut out = self.shared.opts.output.clone();
        let mut kept = vec![];
        let mut unfinished = 0;
        if self.shared.opts.crash_safe {
            let (parts, finishing) = {
                let mut seg = self.shared.seg.lock().map_err(|e| e.to_string())?;
                (seg.parts.clone(), std::mem::take(&mut seg.finishing))
            };
            // a part that could not be closed, or is missing, must not end as a plain success
            for h in finishing {
                if !matches!(h.join(), Ok(Ok(()))) {
                    unfinished += 1;
                }
            }
            unfinished += parts.iter().filter(|p| !p.exists()).count();
            let o = &self.shared.opts;
            let f = remux::finish_parts(&parts, &out, o.fps, o.bitrate)?;
            out = f.path;
            kept = f.kept;
        }
        if let Ok(cl) = self.shared.clicks.lock()
            && !cl.is_empty()
        {
            let lines: Vec<String> = cl
                .iter()
                .map(|(t, x, y)| format!("{t:.3} {x:.4} {y:.4}"))
                .collect();
            let _ = std::fs::write(clicks_path(&out), lines.join("\n"));
        }
        if !kept.is_empty() {
            // the video is there, but not everything recorded is in it: say so instead of success
            return Err(format!(
                "{}: {} part(s) could not be joined completely; the originals were kept next to it (*.kept.mp4)",
                out.display(),
                kept.len()
            ));
        }
        if unfinished > 0 {
            return Err(format!(
                "{}: {unfinished} part(s) of the recording could not be closed or were missing; the video may be shorter than recorded",
                out.display()
            ));
        }
        Ok(out)
    }
}

/// Side file with the click log of a recording (`<video>.clicks.txt`: "seconds x y" per line).
pub fn clicks_path(video: &std::path::Path) -> PathBuf {
    video.with_extension("clicks.txt")
}

pub fn read_clicks(video: &std::path::Path) -> Vec<(f64, f32, f32)> {
    std::fs::read_to_string(clicks_path(video))
        .map(|s| {
            s.lines()
                .filter_map(|l| {
                    let v: Vec<f64> = l
                        .split_whitespace()
                        .filter_map(|x| x.parse().ok())
                        .collect();
                    (v.len() == 3).then(|| (v[0], v[1] as f32, v[2] as f32))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// HMONITOR of the monitor that contains a virtual-desktop point.
pub fn monitor_at(x: i32, y: i32) -> isize {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
    // SAFETY: plain Win32 call.
    unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST).0 as isize }
}
