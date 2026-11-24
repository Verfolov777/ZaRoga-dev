//! Media & FFmpeg engine: discovery/install, probing, seamless-loop detection,
//! WebM encoding, audio mixing, and the live-scene rawvideo frame pipe.
//!
//! Split across [`ffmpeg`] (discovery, encode, mix, frame pipe) and
//! [`loop_finder`] (loop detection). This module re-exports the public surface
//! that [`crate::lib`] wires into Tauri commands.

mod ffmpeg;
mod loop_finder;

use crate::ipc_contracts::*;

pub use ffmpeg::{
    check_ffmpeg, encode_background, finish_frame_pipe, install_ffmpeg, mix_audio_events,
    probe_video, start_frame_pipe, write_frames,
};
pub use loop_finder::find_best_loop;

/// Build a `Command` that runs **without** opening a console window.
///
/// This is a GUI app (`windows_subsystem = "windows"`), so spawning a
/// console child (ffmpeg/ffprobe/winget/resourcecompiler) would otherwise flash
/// a terminal window on every call. `CREATE_NO_WINDOW` suppresses it.
pub(crate) fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}


/// Emit a progress event to the frontend. Best-effort: never fails the task.
pub(crate) fn emit_progress(
    app: &tauri::AppHandle,
    task_id: &str,
    stage: &str,
    percent: f64,
    message: &str,
) {
    use tauri::Emitter;
    let _ = app.emit(
        EVT_PROGRESS,
        ProgressEvent {
            task_id: task_id.to_string(),
            stage: stage.to_string(),
            percent: percent.clamp(0.0, 100.0),
            message: message.to_string(),
        },
    );
}
