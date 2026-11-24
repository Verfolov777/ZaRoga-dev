//! FFmpeg discovery, installation, probing, WebM encoding, audio mixing, and
//! the live-scene rawvideo frame pipe. All subprocesses are driven with
//! `std::process::Command`; no third-party crates are used for the media work.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::error::{AppError, AppResult};
use crate::ipc_contracts::*;

use super::{emit_progress, hidden_command};

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

/// Cached result of [`discover_ffmpeg_inner`] (the scan is slow — it walks the
/// WinGet package tree — so it must run at most once per install).
static DISCOVERY_CACHE: OnceLock<Mutex<Option<(Option<String>, Option<String>)>>> = OnceLock::new();

/// Returns `(ffmpeg_path, ffprobe_path)` as absolute paths, when found.
fn discover_ffmpeg() -> (Option<String>, Option<String>) {
    let cache = DISCOVERY_CACHE.get_or_init(|| Mutex::new(None));
    {
        let guard = cache.lock().unwrap();
        if let Some(paths) = guard.as_ref() {
            return paths.clone();
        }
    }
    let paths = discover_ffmpeg_inner();
    *cache.lock().unwrap() = Some(paths.clone());
    paths
}

/// Clear cached discovery + status (call after installing FFmpeg).
pub(crate) fn invalidate_discovery() {
    if let Some(cache) = DISCOVERY_CACHE.get() {
        *cache.lock().unwrap() = None;
    }
    if let Some(cache) = STATUS_CACHE.get() {
        *cache.lock().unwrap() = None;
    }
}

fn discover_ffmpeg_inner() -> (Option<String>, Option<String>) {
    let mut ffmpeg: Option<PathBuf> = None;
    let mut ffprobe: Option<PathBuf> = None;

    // 1) PATH (current process environment).
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            scan_for_binaries(&dir, 1, &mut ffmpeg, &mut ffprobe);
            if ffmpeg.is_some() && ffprobe.is_some() {
                break;
            }
        }
    }

    // 2) Common install locations.
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        let dirs = [
            local.join("Microsoft").join("WinGet").join("Links"),
            local.join("Programs"),
        ];
        for d in &dirs {
            scan_for_binaries(d, 2, &mut ffmpeg, &mut ffprobe);
        }
    }
    scan_for_binaries(Path::new(r"C:\ffmpeg\bin"), 1, &mut ffmpeg, &mut ffprobe);

    // 3) WinGet package directories (Gyan.FFmpeg* wildcard).
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let packages = PathBuf::from(local)
            .join("Microsoft")
            .join("WinGet")
            .join("Packages");
        if let Ok(entries) = std::fs::read_dir(&packages) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name.starts_with("gyan.ffmpeg") {
                    scan_for_binaries(&entry.path(), 5, &mut ffmpeg, &mut ffprobe);
                }
            }
        }
    }

    (
        ffmpeg.map(|p| p.to_string_lossy().into_owned()),
        ffprobe.map(|p| p.to_string_lossy().into_owned()),
    )
}

/// Depth-limited search for `ffmpeg.exe` / `ffprobe.exe` under `dir`.
fn scan_for_binaries(
    dir: &Path,
    depth: u32,
    ffmpeg: &mut Option<PathBuf>,
    ffprobe: &mut Option<PathBuf>,
) {
    if depth == 0 {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 1 {
                scan_for_binaries(&path, depth - 1, ffmpeg, ffprobe);
            }
        } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            match name.to_lowercase().as_str() {
                "ffmpeg.exe" if ffmpeg.is_none() => *ffmpeg = Some(path.clone()),
                "ffprobe.exe" if ffprobe.is_none() => *ffprobe = Some(path.clone()),
                _ => {}
            }
        }
        if ffmpeg.is_some() && ffprobe.is_some() {
            return;
        }
    }
}

pub(crate) fn resolve_ffmpeg() -> AppResult<String> {
    discover_ffmpeg().0.ok_or(AppError::FfmpegNotFound)
}

fn resolve_ffprobe() -> AppResult<String> {
    discover_ffmpeg().1.ok_or(AppError::FfprobeNotFound)
}

fn command_exists(name: &str) -> bool {
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let exe = dir.join(format!("{name}.exe"));
            if exe.is_file() {
                return true;
            }
        }
    }
    false
}

/// Poll `try_wait` until the child exits or the timeout elapses (then kill it).
/// Returns `Ok(None)` on timeout, `Ok(Some(status))` on exit.
pub(crate) fn wait_with_timeout(
    child: &mut Child,
    timeout: Duration,
) -> AppResult<Option<ExitStatus>> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(Some(status)),
            Ok(None) => {}
            Err(e) => return Err(AppError::Io(e)),
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

// ---------------------------------------------------------------------------
// check / install
// ---------------------------------------------------------------------------

/// Cached FFmpeg status (avoids re-scanning + re-spawning `ffmpeg -version` on
/// every UI status poll).
static STATUS_CACHE: OnceLock<Mutex<Option<FfmpegStatus>>> = OnceLock::new();

pub fn check_ffmpeg() -> FfmpegStatus {
    let cache = STATUS_CACHE.get_or_init(|| Mutex::new(None));
    {
        let guard = cache.lock().unwrap();
        if let Some(status) = guard.as_ref() {
            return status.clone();
        }
    }
    let status = check_ffmpeg_uncached();
    *cache.lock().unwrap() = Some(status.clone());
    status
}

fn check_ffmpeg_uncached() -> FfmpegStatus {
    let (ffmpeg, ffprobe) = discover_ffmpeg();
    let version = ffmpeg.as_deref().and_then(query_ffmpeg_version);
    FfmpegStatus {
        available: ffmpeg.is_some() && ffprobe.is_some(),
        ffmpeg_path: ffmpeg,
        ffprobe_path: ffprobe,
        version,
    }
}

fn query_ffmpeg_version(ffmpeg: &str) -> Option<String> {
    let out = hidden_command(ffmpeg).arg("-version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines().next().map(|l| l.to_string())
}

pub fn install_ffmpeg(app: &tauri::AppHandle) -> AppResult<()> {
    if check_ffmpeg().available {
        return Ok(());
    }

    if !command_exists("winget") {
        return Err(AppError::FfmpegNotFound);
    }

    emit_progress(app, "ffmpeg_install", "ffmpeg_install", 5.0, "Starting FFmpeg install");

    let mut child = hidden_command("winget")
        .args([
            "install",
            "--id",
            "Gyan.FFmpeg",
            "--accept-source-agreements",
            "--accept-package-agreements",
            "--silent",
        ])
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

    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    let (tx, rx) = std::sync::mpsc::channel::<String>();
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().filter_map(Result::ok) {
                let _ = tx.send(line);
            }
        });
    }
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().filter_map(Result::ok) {
            let _ = tx.send(line);
        }
    });

    // Throttle progress to ~10 emits/sec while streaming install output.
    let mut percent: f64 = 10.0;
    let mut last = Instant::now();
    while let Ok(line) = rx.recv() {
        if last.elapsed() >= Duration::from_millis(100) {
            percent = (percent + 1.0).min(90.0);
            emit_progress(app, "ffmpeg_install", "ffmpeg_install", percent, &line);
            last = Instant::now();
        }
    }

    match wait_with_timeout(&mut child, Duration::from_secs(30 * 60))? {
        Some(status) if status.success() => {}
        Some(_) => return Err(AppError::FfmpegFailed("winget install exited with an error".into())),
        None => return Err(AppError::FfmpegFailed("FFmpeg install timed out".into())),
    }

    // Refresh the cached discovery so the newly installed binaries are found.
    invalidate_discovery();
    emit_progress(app, "ffmpeg_install", "ffmpeg_install", 95.0, "Re-checking FFmpeg");

    if !check_ffmpeg().available {
        return Err(AppError::FfmpegNotFound);
    }

    emit_progress(app, "ffmpeg_install", "ffmpeg_install", 100.0, "FFmpeg installed");
    Ok(())
}

// ---------------------------------------------------------------------------
// Probe
// ---------------------------------------------------------------------------

pub fn probe_video(path: &str) -> AppResult<VideoProbe> {
    let ffprobe = resolve_ffprobe()?;

    let mut child = hidden_command(&ffprobe)
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            path,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::FfprobeNotFound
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

    let mut stdout_buf = Vec::new();
    stdout.read_to_end(&mut stdout_buf)?;
    let stderr_text = stderr_reader.join().unwrap_or_default();

    match wait_with_timeout(&mut child, Duration::from_secs(60))? {
        Some(status) if status.success() => {}
        Some(_) => return Err(AppError::FfmpegFailed(stderr_text.trim().to_string())),
        None => return Err(AppError::FfmpegFailed("ffprobe timed out".into())),
    }

    let v: serde_json::Value = serde_json::from_slice(&stdout_buf)?;

    let mut width = 0u32;
    let mut height = 0u32;
    let mut fps = 0.0f64;
    let mut codec = String::new();
    let mut has_audio = false;

    if let Some(streams) = v.get("streams").and_then(|s| s.as_array()) {
        for s in streams {
            match s.get("codec_type").and_then(|c| c.as_str()) {
                Some("video") => {
                    width = s.get("width").and_then(|w| w.as_u64()).unwrap_or(0) as u32;
                    height = s.get("height").and_then(|h| h.as_u64()).unwrap_or(0) as u32;
                    codec = s
                        .get("codec_name")
                        .and_then(|c| c.as_str())
                        .unwrap_or("")
                        .to_string();
                    let mut f = s
                        .get("avg_frame_rate")
                        .and_then(|x| x.as_str())
                        .map(parse_rational)
                        .unwrap_or(0.0);
                    if f <= 0.0 {
                        f = s
                            .get("r_frame_rate")
                            .and_then(|x| x.as_str())
                            .map(parse_rational)
                            .unwrap_or(0.0);
                    }
                    fps = f;
                }
                Some("audio") => has_audio = true,
                _ => {}
            }
        }
    }

    let duration_secs = v
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|d| d.as_f64())
        .unwrap_or(0.0);

    Ok(VideoProbe {
        width,
        height,
        duration_secs,
        fps,
        has_audio,
        codec,
    })
}

fn parse_rational(s: &str) -> f64 {
    let s = s.trim();
    if let Some((a, b)) = s.split_once('/') {
        let a: f64 = a.trim().parse().unwrap_or(0.0);
        let b: f64 = b.trim().parse().unwrap_or(0.0);
        if b != 0.0 {
            a / b
        } else {
            0.0
        }
    } else {
        s.parse().unwrap_or(0.0)
    }
}

// ---------------------------------------------------------------------------
// Encode (WebM VP9)
// ---------------------------------------------------------------------------

pub fn encode_background(req: EncodeRequest, app: &tauri::AppHandle) -> AppResult<()> {
    let ffmpeg = resolve_ffmpeg()?;

    let dur = req.end - req.start;
    if dur <= 0.0 {
        return Err(AppError::Invalid("loop end must be after loop start".into()));
    }

    let (tw, th) = {
        let settings = req.settings.clone().unwrap_or_default();
        settings.target_resolution(req.aspect, req.quality)
    };
    // Center-crop (cover) to the exact target aspect ratio.
    let crop_filter =
        format!("scale={tw}:{th}:force_original_aspect_ratio=increase,crop={tw}:{th}");

    if let Some(parent) = Path::new(&req.output_path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let mut args: Vec<String> = Vec::new();
    args.push("-y".into());
    args.push("-hide_banner".into());

    if req.crossfade_secs > 0.0 {
        // Crossfade the loop seam: the tail fades back into the head.
        let cf = req.crossfade_secs;
        let offset = (dur - cf).max(0.0);
        let xfade = format!(
            "[0:v][1:v]xfade=transition=fade:duration={cf}:offset={offset},{crop_filter}[v]"
        );

        args.push("-ss".into());
        args.push(format!("{:.3}", req.start));
        args.push("-t".into());
        args.push(format!("{:.3}", dur));
        args.push("-i".into());
        args.push(req.input_path.clone());

        args.push("-ss".into());
        args.push(format!("{:.3}", req.start));
        args.push("-t".into());
        args.push(format!("{:.3}", cf));
        args.push("-i".into());
        args.push(req.input_path.clone());

        args.push("-filter_complex".into());
        args.push(xfade);
        args.push("-map".into());
        args.push("[v]".into());
        // xfade is video-only; drop audio in this path.
        args.push("-an".into());
    } else {
        args.push("-i".into());
        args.push(req.input_path.clone());
        args.push("-ss".into());
        args.push(format!("{:.3}", req.start));
        args.push("-t".into());
        args.push(format!("{:.3}", dur));
        args.push("-vf".into());
        args.push(crop_filter);
        if req.strip_audio {
            args.push("-an".into());
        }
    }

    // VP9 constant-quality encode by default. The earlier "playback error" was
    // caused by putting the video INSIDE the language VPK (Dota only reads
    // loose-file videos), not by the codec. VP8 is available as a fallback.
    let settings = req.settings.clone().unwrap_or_default();
    let crf = settings.effective_crf().to_string();
    if let Some(fps) = settings.effective_fps() {
        args.push("-r".into());
        args.push(fps.to_string());
    }
    match settings.codec {
        EncodeCodec::Vp8 => {
            args.push("-c:v".into());
            args.push("libvpx".into());
            args.push("-pix_fmt".into());
            args.push("yuv420p".into());
            args.push("-deadline".into());
            args.push("good".into());
            args.push("-cpu-used".into());
            args.push("4".into());
            args.push("-crf".into());
            args.push(crf);
            // VP8 CQ mode needs a ceiling bitrate; 6 Mbps matches the stock
            // Dota background video and plays reliably.
            args.push("-b:v".into());
            args.push("6M".into());
        }
        EncodeCodec::Vp9 => {
            args.push("-c:v".into());
            args.push("libvpx-vp9".into());
            args.push("-pix_fmt".into());
            args.push("yuv420p".into());
            args.push("-deadline".into());
            args.push("good".into());
            args.push("-cpu-used".into());
            args.push("4".into());
            args.push("-crf".into());
            args.push(crf);
            args.push("-b:v".into());
            args.push("0".into());
            args.push("-row-mt".into());
            args.push("1".into());
        }
    }
    args.push(req.output_path.clone());

    emit_progress(app, "encode", "encode", 0.0, "Encoding background");

    let mut child = hidden_command(&ffmpeg)
        .args(&args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::FfmpegNotFound
            } else {
                AppError::Io(e)
            }
        })?;

    let stderr = child.stderr.take().unwrap();
    let reader = BufReader::new(stderr);
    let mut tail: Vec<String> = Vec::new();
    let mut last = Instant::now();

    for line in reader.lines().filter_map(Result::ok) {
        if let Some(t) = parse_ffmpeg_time(&line) {
            let pct = ((t - req.start) / dur * 100.0).clamp(0.0, 100.0);
            if last.elapsed() >= Duration::from_millis(100) {
                emit_progress(app, "encode", "encode", pct, "Encoding background");
                last = Instant::now();
            }
        }
        tail.push(line);
        if tail.len() > 40 {
            tail.remove(0);
        }
    }

    match wait_with_timeout(&mut child, Duration::from_secs(30 * 60))? {
        Some(status) if status.success() => {}
        Some(_) => return Err(AppError::FfmpegFailed(tail.join("\n"))),
        None => return Err(AppError::FfmpegFailed("encode timed out".into())),
    }

    emit_progress(app, "encode", "encode", 100.0, "Encoding complete");
    Ok(())
}

/// Extract the current output timestamp from an ffmpeg `time=...` stderr line.
fn parse_ffmpeg_time(line: &str) -> Option<f64> {
    let idx = line.find("time=")?;
    let rest = &line[idx + 5..];
    let token = rest.split_whitespace().next()?;
    if token.contains(':') {
        let parts: Vec<&str> = token.split(':').collect();
        if parts.len() == 3 {
            let h: f64 = parts[0].parse().ok()?;
            let m: f64 = parts[1].parse().ok()?;
            let s: f64 = parts[2].parse().ok()?;
            Some(h * 3600.0 + m * 60.0 + s)
        } else {
            None
        }
    } else {
        token.parse().ok()
    }
}

// ---------------------------------------------------------------------------
// Audio mixing (helper for the wizard, before build_vpk)
// ---------------------------------------------------------------------------

pub fn mix_audio_events(
    spec: &AudioMixSpec,
    out_dir: &str,
    app: &tauri::AppHandle,
) -> AppResult<Vec<AudioEventFile>> {
    let ffmpeg = resolve_ffmpeg()?;
    std::fs::create_dir_all(out_dir)?;

    let total = spec.events.len().max(1);
    let mut out = Vec::with_capacity(spec.events.len());

    for (idx, ev) in spec.events.iter().enumerate() {
        let name = event_name(&ev.event);
        let out_path = Path::new(out_dir).join(format!("{name}.wav"));
        let target = target_len(&ev.event);

        mix_one(&ffmpeg, ev, spec.normalize, target, &out_path)?;

        emit_progress(
            app,
            "audio_mix",
            "audio_mix",
            (idx + 1) as f64 / total as f64 * 100.0,
            &format!("Mixed {name}"),
        );

        out.push(AudioEventFile {
            event: ev.event,
            file: out_path.to_string_lossy().into_owned(),
        });
    }

    Ok(out)
}

fn event_name(ev: &GameAudioEvent) -> &'static str {
    match ev {
        GameAudioEvent::Menu => "menu",
        GameAudioEvent::GameStart => "game_start",
        GameAudioEvent::HeroSelect => "hero_select",
        GameAudioEvent::Victory => "victory",
        GameAudioEvent::Defeat => "defeat",
    }
}

fn target_len(ev: &GameAudioEvent) -> f64 {
    match ev {
        GameAudioEvent::Menu => 60.0,
        _ => 15.0,
    }
}

/// Deterministic pick for `Random` mixes, seeded by the event name.
fn seeded_index(name: &str, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    name.hash(&mut h);
    (h.finish() % len as u64) as usize
}

fn mix_one(
    ffmpeg: &str,
    ev: &AudioEventMix,
    normalize: bool,
    target: f64,
    out_path: &Path,
) -> AppResult<()> {
    // Shared post-processing chain (loudnorm -> volume -> fades).
    let mut chain: Vec<String> = Vec::new();
    if normalize {
        chain.push("loudnorm=I=-16:TP=-1.5:LRA=11".into());
    }
    if (ev.volume - 1.0).abs() > 1e-9 {
        chain.push(format!("volume={:.4}", ev.volume));
    }
    if ev.fade_in > 0.0 {
        chain.push(format!("afade=t=in:st=0:d={:.3}", ev.fade_in));
    }
    if ev.fade_out > 0.0 {
        let st = (target - ev.fade_out).max(0.0);
        chain.push(format!("afade=t=out:st={st:.3}:d={:.3}", ev.fade_out));
    }
    let chain_str = chain.join(",");

    match &ev.mode {
        AudioMixMode::Single { track } => encode_single(ffmpeg, track, target, &chain_str, out_path),
        AudioMixMode::Random { tracks } => {
            if tracks.is_empty() {
                return Err(AppError::Invalid("random audio mix has no tracks".into()));
            }
            let idx = seeded_index(event_name(&ev.event), tracks.len());
            encode_single(ffmpeg, &tracks[idx], target, &chain_str, out_path)
        }
        AudioMixMode::Playlist { tracks, crossfade } => {
            if tracks.is_empty() {
                return Err(AppError::Invalid("playlist audio mix has no tracks".into()));
            }
            encode_playlist(ffmpeg, tracks, *crossfade, target, &chain_str, out_path)
        }
    }
}

fn encode_single(
    ffmpeg: &str,
    track: &str,
    target: f64,
    chain: &str,
    out_path: &Path,
) -> AppResult<()> {
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-i".into(),
        track.into(),
        "-t".into(),
        format!("{target:.3}"),
        "-ar".into(),
        "44100".into(),
        "-ac".into(),
        "2".into(),
        "-c:a".into(),
        "pcm_s16le".into(),
    ];
    if !chain.is_empty() {
        args.push("-af".into());
        args.push(chain.into());
    }
    args.push(out_path.to_string_lossy().into_owned());
    run_ffmpeg_checked(ffmpeg, &args)
}

fn encode_playlist(
    ffmpeg: &str,
    tracks: &[String],
    crossfade: f64,
    target: f64,
    chain: &str,
    out_path: &Path,
) -> AppResult<()> {
    // A single-track playlist just loops that track to the target length.
    if tracks.len() == 1 {
        let mut args: Vec<String> = vec![
            "-y".into(),
            "-stream_loop".into(),
            "-1".into(),
            "-i".into(),
            tracks[0].clone(),
            "-t".into(),
            format!("{target:.3}"),
            "-ar".into(),
            "44100".into(),
            "-ac".into(),
            "2".into(),
            "-c:a".into(),
            "pcm_s16le".into(),
        ];
        if !chain.is_empty() {
            args.push("-af".into());
            args.push(chain.into());
        }
        args.push(out_path.to_string_lossy().into_owned());
        return run_ffmpeg_checked(ffmpeg, &args);
    }

    // Step 1: concatenate (with optional acrossfade) into a temp file.
    let tmp = out_path.with_extension(format!("tmp{}.wav", std::process::id()));

    let mut args: Vec<String> = vec!["-y".into()];
    for t in tracks {
        args.push("-i".into());
        args.push(t.clone());
    }

    let (filter, map_label) = if crossfade > 0.0 {
        let mut parts: Vec<String> = Vec::new();
        let mut prev = "0:a".to_string();
        for i in 1..tracks.len() {
            let label = format!("a{}", i - 1);
            parts.push(format!("[{prev}][{i}:a]acrossfade=d={:.3}[{label}]", crossfade));
            prev = label;
        }
        (parts.join(";"), format!("a{}", tracks.len() - 2))
    } else {
        let inputs: Vec<String> = (0..tracks.len()).map(|i| format!("[{i}:a]")).collect();
        (
            format!("{}concat=n={}:v=0:a=1[a]", inputs.join(""), tracks.len()),
            "a".to_string(),
        )
    };

    args.push("-filter_complex".into());
    args.push(filter);
    args.push("-map".into());
    args.push(format!("[{map_label}]"));
    args.push("-ar".into());
    args.push("44100".into());
    args.push("-ac".into());
    args.push("2".into());
    args.push("-c:a".into());
    args.push("pcm_s16le".into());
    args.push(tmp.to_string_lossy().into_owned());

    run_ffmpeg_checked(ffmpeg, &args)?;

    // Step 2: loop + trim to target length + fades.
    let mut args2: Vec<String> = vec![
        "-y".into(),
        "-stream_loop".into(),
        "-1".into(),
        "-i".into(),
        tmp.to_string_lossy().into_owned(),
        "-t".into(),
        format!("{target:.3}"),
        "-ar".into(),
        "44100".into(),
        "-ac".into(),
        "2".into(),
        "-c:a".into(),
        "pcm_s16le".into(),
    ];
    if !chain.is_empty() {
        args2.push("-af".into());
        args2.push(chain.into());
    }
    args2.push(out_path.to_string_lossy().into_owned());

    let result = run_ffmpeg_checked(ffmpeg, &args2);
    let _ = std::fs::remove_file(&tmp);
    result
}

fn run_ffmpeg_checked(ffmpeg: &str, args: &[String]) -> AppResult<()> {
    let output = hidden_command(ffmpeg)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::FfmpegNotFound
            } else {
                AppError::Io(e)
            }
        })?;
    if !output.status.success() {
        let tail = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::FfmpegFailed(tail.trim().to_string()));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Live-scene frame pipe (rawvideo -> ffmpeg)
// ---------------------------------------------------------------------------

struct PipeHandle {
    app: tauri::AppHandle,
    stdin: Option<ChildStdin>,
    child: Child,
    output_path: String,
    stderr_reader: Option<std::thread::JoinHandle<String>>,
}

static PIPES: OnceLock<Mutex<HashMap<String, PipeHandle>>> = OnceLock::new();
static PIPE_COUNTER: AtomicU64 = AtomicU64::new(0);

fn pipes() -> &'static Mutex<HashMap<String, PipeHandle>> {
    PIPES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Lock the pipe registry, recovering from a poisoned mutex instead of panicking.
fn lock_pipes() -> std::sync::MutexGuard<'static, HashMap<String, PipeHandle>> {
    pipes().lock().unwrap_or_else(|p| p.into_inner())
}

fn new_pipe_id() -> String {
    let n = PIPE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("pipe_{n}_{nanos:x}")
}

pub fn start_frame_pipe(req: SceneRenderRequest, app: &tauri::AppHandle) -> AppResult<String> {
    let ffmpeg = resolve_ffmpeg()?;

    if req.width == 0 || req.height == 0 || req.fps == 0 {
        return Err(AppError::Invalid("invalid frame pipe dimensions or fps".into()));
    }

    if let Some(parent) = Path::new(&req.output_path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let args: Vec<String> = vec![
        "-y".into(),
        "-f".into(),
        "rawvideo".into(),
        "-pix_fmt".into(),
        "rgba".into(),
        "-s".into(),
        format!("{}x{}", req.width, req.height),
        "-r".into(),
        req.fps.to_string(),
        "-i".into(),
        "-".into(),
        "-c:v".into(),
        "libvpx-vp9".into(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-deadline".into(),
        "good".into(),
        "-cpu-used".into(),
        "4".into(),
        "-crf".into(),
        "24".into(),
        "-b:v".into(),
        "0".into(),
        "-row-mt".into(),
        "1".into(),
        "-an".into(),
        req.output_path.clone(),
    ];

    let mut child = hidden_command(&ffmpeg)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::FfmpegNotFound
            } else {
                AppError::Io(e)
            }
        })?;

    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| AppError::FfmpegFailed("failed to capture ffmpeg stdin".into()))?;
    let stderr = child.stderr.take().unwrap();

    // Drain stderr on a background thread so ffmpeg never blocks on it.
    let stderr_reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = BufReader::new(stderr).read_to_string(&mut s);
        s
    });

    let id = new_pipe_id();
    let handle = PipeHandle {
        app: app.clone(),
        stdin: Some(stdin),
        child,
        output_path: req.output_path.clone(),
        stderr_reader: Some(stderr_reader),
    };

    lock_pipes().insert(id.clone(), handle);

    emit_progress(app, "scene_render", "scene_render", 0.0, "Frame pipe started");
    Ok(id)
}

/// Write raw RGBA frame bytes to the pipe. Called ~60x/sec from the frontend.
pub fn write_frames(pipe_id: &str, data: Vec<u8>) -> AppResult<()> {
    if data.is_empty() {
        return Ok(());
    }

    let mut map = lock_pipes();
    let handle = map
        .get_mut(pipe_id)
        .ok_or_else(|| AppError::Invalid(format!("unknown frame pipe: {pipe_id}")))?;

    match handle.stdin {
        Some(ref mut stdin) => match stdin.write_all(&data) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Err(AppError::Invalid(
                "frame pipe was closed before writing finished".into(),
            )),
            Err(e) => Err(AppError::Io(e)),
        },
        None => Err(AppError::Invalid("frame pipe is already closed".into())),
    }
}

pub fn finish_frame_pipe(pipe_id: &str) -> AppResult<String> {
    let mut handle = {
        let mut map = lock_pipes();
        map.remove(pipe_id)
            .ok_or_else(|| AppError::Invalid(format!("unknown frame pipe: {pipe_id}")))?
    };

    // Close stdin (sends EOF to ffmpeg).
    handle.stdin.take();

    let stderr_text = match handle.stderr_reader.take() {
        Some(t) => t.join().unwrap_or_default(),
        None => String::new(),
    };

    match wait_with_timeout(&mut handle.child, Duration::from_secs(30 * 60))? {
        Some(status) if status.success() => {}
        Some(_) => return Err(AppError::FfmpegFailed(tail_of(&stderr_text))),
        None => return Err(AppError::FfmpegFailed("frame pipe timed out".into())),
    }

    emit_progress(&handle.app, "scene_render", "scene_render", 100.0, "Frame pipe finished");
    Ok(handle.output_path)
}

fn tail_of(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(20);
    lines[start..].join("\n")
}
