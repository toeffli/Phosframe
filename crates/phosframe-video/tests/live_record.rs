//! Live recording on the real desktop (run with `cargo test -p phosframe-video -- --ignored`).

use phosframe_video::{Codec, RecordOptions, Recording, monitor_at, mp4};
use std::time::Duration;

fn record(secs: u64, audio: bool, pause: bool, name: &str) -> (mp4::Info, u64) {
    record_with(secs, audio, pause, name, false)
}

fn record_with(
    secs: u64,
    audio: bool,
    pause: bool,
    name: &str,
    crash_safe: bool,
) -> (mp4::Info, u64) {
    let out = std::env::temp_dir().join(format!("phosframe-{name}-{}.mp4", std::process::id()));
    let opts = RecordOptions {
        monitor: monitor_at(10, 10),
        monitor_origin: (0, 0),
        crop: Some((100, 100, 640, 360)),
        fps: 30,
        bitrate: 6_000_000,
        codec: Codec::H264,
        system_audio: audio,
        microphone: false,
        show_cursor: true,
        highlight_cursor: true,
        click_rings: true,
        webcam: None,
        chroma_key: false,
        output: out.clone(),
        crash_safe,
        keystrokes: true,
    };
    let rec = Recording::start(opts).expect("start");
    if pause {
        std::thread::sleep(Duration::from_secs(1));
        rec.set_paused(true);
        std::thread::sleep(Duration::from_secs(2));
        rec.set_paused(false);
        std::thread::sleep(Duration::from_secs(secs - 1));
    } else {
        std::thread::sleep(Duration::from_secs(secs));
    }
    let frames = rec.frames();
    let path = rec.stop().expect("stop");
    let data = std::fs::read(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    let info = mp4::inspect(&data).expect("valid mp4");
    eprintln!(
        "{name}: {info:?}, {frames} frames, {} KB",
        data.len() / 1024
    );
    (info, frames)
}

#[test]
#[ignore]
fn records_video_with_system_audio() {
    let (info, frames) = record(3, true, false, "av");
    assert!(
        info.tracks.contains(&"vide".to_string()) && info.tracks.contains(&"soun".to_string()),
        "{:?}",
        info.tracks
    );
    assert!(
        (info.duration_s - 3.0).abs() < 0.6,
        "duration {}",
        info.duration_s
    );
    assert!(frames > 0);
}

#[test]
#[ignore]
fn pause_is_cut_out() {
    let (info, _) = record(2, false, true, "pause");
    // 1 s + 1 s active, 2 s paused
    assert!(
        (info.duration_s - 2.0).abs() < 0.6,
        "duration {}",
        info.duration_s
    );
}

/// Crash-safe mode: 1-second parts (PHOSFRAME_SEGMENT_SECS) joined into one MP4 by stream copy, no parts left.
#[test]
#[ignore]
fn crash_safe_recording_becomes_mp4() {
    // SAFETY: test-only environment change before the recorder reads it.
    unsafe { std::env::set_var("PHOSFRAME_SEGMENT_SECS", "1") };
    let (info, frames) = record_with(4, true, false, "safe", true);
    assert!(
        info.tracks.contains(&"vide".to_string()) && info.tracks.contains(&"soun".to_string()),
        "{:?}",
        info.tracks
    );
    assert!(
        (info.duration_s - 4.0).abs() < 0.8,
        "duration {}",
        info.duration_s
    );
    assert!(frames > 0);
    let left: Vec<_> = phosframe_video::remux::leftovers(&std::env::temp_dir())
        .into_iter()
        .filter(|(p, _)| p.to_string_lossy().contains("phosframe-safe"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}
