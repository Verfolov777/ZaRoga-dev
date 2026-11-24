//! Automatic seamless-loop detection.
//!
//! Low-res RGB24 frames are extracted via ffmpeg and scored: for each candidate
//! loop duration in `[min_loop_len, max_loop_len]`, the mean squared error
//! between frame `i` (start) and frame `i + duration*fps` (end) is turned into a
//! `0..1` similarity score, plus a motion-smoothness proxy at the seam. The best
//! (score, longer-loop, smoother) candidate wins.

use std::io::{BufReader, Read};
use std::process::Stdio;
use std::time::{Duration, Instant};

use crate::error::{AppError, AppResult};
use crate::ipc_contracts::{FindLoopRequest, LoopResult};

use super::emit_progress;
use super::ffmpeg::{probe_video, resolve_ffmpeg, wait_with_timeout};
use super::hidden_command;

pub fn find_best_loop(req: FindLoopRequest, app: &tauri::AppHandle) -> AppResult<LoopResult> {
    let ffmpeg = resolve_ffmpeg()?;

    if req.min_loop_len < 0.0 || req.max_loop_len <= req.min_loop_len {
        return Err(AppError::Invalid("invalid loop length range".into()));
    }

    let probe = probe_video(&req.video_path)?;
    let video_w = probe.width.max(1) as f64;
    let video_h = probe.height.max(1) as f64;

    // Sample height derived from the source aspect ratio (forced even).
    let sample_w = req.sample_width.max(2) as f64;
    let mut sample_h = (sample_w * video_h / video_w).round() as u32;
    if sample_h < 2 {
        sample_h = 2;
    }
    if sample_h % 2 != 0 {
        sample_h += 1;
    }

    let fps = req.fps.max(1) as f64;
    let min_frames = (req.min_loop_len * fps).floor().max(1.0) as usize;
    let max_frames = (req.max_loop_len * fps).ceil().max(min_frames as f64) as usize;

    let frame_size = sample_w as usize * sample_h as usize * 3;

    // Extract low-res RGB24 frames (a couple extra for the seam-smoothness probe).
    let filter = format!("fps={},scale={}:{}", req.fps, sample_w as u32, sample_h);
    emit_progress(app, "loop_search", "loop_search", 5.0, "Extracting frames");

    let mut child = hidden_command(&ffmpeg)
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-i")
        .arg(&req.video_path)
        .arg("-frames:v")
        .arg(max_frames.saturating_add(2).to_string())
        .arg("-vf")
        .arg(&filter)
        .arg("-f")
        .arg("rawvideo")
        .arg("-pix_fmt")
        .arg("rgb24")
        .arg("-")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::FfmpegNotFound
            } else {
                AppError::Io(e)
            }
        })?;

    let mut stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    let stderr_reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = BufReader::new(stderr).read_to_string(&mut s);
        s
    });

    let mut buf = Vec::new();
    stdout.read_to_end(&mut buf)?;
    let stderr_text = stderr_reader.join().unwrap_or_default();

    match wait_with_timeout(&mut child, Duration::from_secs(30 * 60))? {
        Some(status) if status.success() => {}
        Some(_) => return Err(AppError::FfmpegFailed(stderr_text)),
        None => return Err(AppError::FfmpegFailed("loop search timed out".into())),
    }

    let total = buf.len() / frame_size;
    if total < min_frames + 1 {
        return Err(AppError::Invalid(
            "video is too short to find a loop in the requested range".into(),
        ));
    }

    emit_progress(app, "loop_search", "loop_search", 20.0, "Scoring loop candidates");

    // Candidate loop durations: min..=max frames, in ~0.5s steps.
    let step = (0.5 * fps).round().max(1.0) as usize;
    let mut candidates: Vec<usize> = Vec::new();
    let mut d = min_frames;
    while d <= max_frames {
        candidates.push(d);
        if d == max_frames {
            break;
        }
        d = d.saturating_add(step).min(max_frames);
    }

    let mut best_score = -1.0f64;
    let mut best_offset = 0usize;
    let mut best_start = 0usize;
    let mut best_smooth = f64::INFINITY;

    let mut last_emit = Instant::now();
    let total_candidates = candidates.len().max(1);

    for (ci, &d) in candidates.iter().enumerate() {
        if d >= total {
            continue;
        }
        for i in 0..(total - d) {
            let j = i + d;
            let score = frame_score(&buf, frame_size, i, j);

            // Fast-reject: only pay for the smoothness proxy when the pair can win.
            if score + 1e-4 < best_score {
                continue;
            }

            let smooth = if i >= 1 && j + 1 < total {
                frame_smoothness(&buf, frame_size, i, j)
            } else {
                f64::INFINITY
            };

            let dur = d as f64 / fps;
            let better = if score > best_score + 1e-6 {
                true
            } else if score < best_score - 1e-6 {
                false
            } else if dur > best_offset as f64 / fps + 1e-3 {
                true
            } else if dur < best_offset as f64 / fps - 1e-3 {
                false
            } else {
                smooth < best_smooth
            };

            if better {
                best_score = score;
                best_offset = d;
                best_start = i;
                best_smooth = smooth;
            }
        }

        if last_emit.elapsed() >= Duration::from_millis(100) {
            let pct = 20.0 + (ci + 1) as f64 / total_candidates as f64 * 75.0;
            emit_progress(app, "loop_search", "loop_search", pct, "Scoring loop candidates");
            last_emit = Instant::now();
        }
    }

    if best_offset == 0 {
        return Err(AppError::Invalid("no loop candidate found".into()));
    }

    let start = best_start as f64 / fps;
    let end = (best_start + best_offset) as f64 / fps;
    let score = best_score.clamp(0.0, 1.0);
    let seamless = score > 0.98;
    let crossfade_secs = if score < 0.9 { 0.3 } else { 0.0 };

    emit_progress(app, "loop_search", "loop_search", 100.0, "Loop found");

    Ok(LoopResult {
        start,
        end,
        score,
        seamless,
        crossfade_secs,
    })
}

/// Similarity (0..1) between two frames: `1 - mse/(255^2)`.
fn frame_score(buf: &[u8], fs: usize, i: usize, j: usize) -> f64 {
    let a = &buf[i * fs..(i + 1) * fs];
    let b = &buf[j * fs..(j + 1) * fs];
    let mut sum = 0u64;
    for k in 0..fs {
        let d = a[k] as i32 - b[k] as i32;
        sum += (d * d) as u64;
    }
    let mse = sum as f64 / fs as f64;
    1.0 - mse / (255.0 * 255.0)
}

/// Motion-smoothness proxy at the seam (lower is smoother). Compares the
/// per-pixel delta just before the cut with the delta just after the cut.
/// Requires `i >= 1` and `j + 1 < total`.
fn frame_smoothness(buf: &[u8], fs: usize, i: usize, j: usize) -> f64 {
    let mut sad = 0u64;
    for k in 0..fs {
        let before = (buf[i * fs + k] as i32 - buf[(i - 1) * fs + k] as i32).abs();
        let after = (buf[(j + 1) * fs + k] as i32 - buf[j * fs + k] as i32).abs();
        sad += (before - after).abs() as u64;
    }
    sad as f64
}
