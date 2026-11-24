//! Source 2 binary-format layer: VPK v2 packing + compiled Panorama/audio
//! resource handling.

mod audio;
mod panorama;
mod vpk;

pub use panorama::LOOSE_VIDEO_REL_PATH;

use std::path::PathBuf;

use tauri::Emitter;

use crate::error::{AppError, AppResult};
use crate::ipc_contracts::*;

pub use vpk::VpkWriter;

/// Add the entries from a built ZaRoga VPK to an existing (language) VPK
/// while preserving that archive's original tree entries and external chunks.
/// Used so the background does not replace voice/localization files.
pub fn merge_background_vpk(original: &[u8], built: &[u8]) -> AppResult<Vec<u8>> {
    let files = vpk::inline_files(built)?;
    vpk::merge_vpk(original, &files)
}

fn emit_progress(app: &tauri::AppHandle, stage: &str, percent: f64, message: &str) {
    let _ = app.emit(
        EVT_PROGRESS,
        ProgressEvent {
            task_id: "vpk".to_string(),
            stage: stage.to_string(),
            percent,
            message: message.to_string(),
        },
    );
}

fn read_file(path: &str) -> AppResult<Vec<u8>> {
    std::fs::read(path)
        .map_err(|e| AppError::Message(format!("failed to read '{path}': {e}")))
}

/// Build `pak01_dir.vpk`.
///
/// Mirrors the known-good VPK: every dashboard background name uses the same
/// LastMatch layout + shared style, plus manager/home/monster hooks and the
/// video **inside** the VPK at `123/123.webm` (the layout references
/// `s2r://123/123.webm`). Optional UI colors and audio are added as before.
pub fn build_vpk(req: BuildVpkRequest, app: &tauri::AppHandle) -> AppResult<BuildVpkResult> {
    let mut writer = VpkWriter::new();

    // --- Video + background layouts/styles --------------------------------
    emit_progress(app, "vpk", 10.0, "Adding background video and layouts");
    let video = read_file(&req.video_file)?;
    writer.add_file(panorama::VIDEO_VPK_PATH, video)?;
    for asset in panorama::background_assets(req.menu_mode) {
        writer.add_file(
            &format!("panorama/layout/{}", asset.layout),
            asset.layout_data.to_vec(),
        )?;
        if let Some((style_name, style_data)) = asset.style {
            writer.add_file(
                &format!("panorama/styles/{style_name}"),
                style_data.to_vec(),
            )?;
        }
    }
    for (style_name, style_data) in panorama::extra_styles(req.menu_mode) {
        writer.add_file(
            &format!("panorama/styles/{style_name}"),
            style_data.to_vec(),
        )?;
    }

    // --- Optional UI theme (main dashboard stylesheet color overrides) -----
    if req.theme.enabled {
        emit_progress(app, "vpk", 35.0, "Patching UI theme colors");
        match panorama::load_main_dashboard_css().and_then(|css| panorama::patch_colors(&css, &req.theme)) {
            Ok(patched) => writer.add_file(panorama::VCSS_TARGET_PATH, patched)?,
            Err(e) => {
                // Color overrides are optional; don't fail the whole build.
                emit_progress(app, "vpk", 35.0, &format!("Skipped UI colors: {e}"));
            }
        }
    }

    // --- Audio overrides --------------------------------------------------
    let audio_total = req.audio_files.len();
    for (i, audio_file) in req.audio_files.iter().enumerate() {
        let span = 40.0;
        let frac = if audio_total == 0 { 0.0 } else { i as f64 / audio_total as f64 };
        emit_progress(app, "vpk", 50.0 + span * frac, "Wrapping audio into .vsnd_c");
        let input = read_file(&audio_file.file)?;
        let vsnd = audio::wrap_vsnd_c(&input, 44100)?;
        let primary = audio::event_to_vsnd_path(audio_file.event);
        writer.add_file(primary, vsnd.clone())?;
        for alias in audio::event_aliases(audio_file.event) {
            writer.add_file(alias, vsnd.clone())?;
        }
    }

    // --- Write the VPK ----------------------------------------------------
    emit_progress(app, "vpk", 90.0, "Writing pak01_dir.vpk");
    let out_dir = PathBuf::from(&req.output_dir);
    std::fs::create_dir_all(&out_dir)?;
    let vpk_path = out_dir.join("pak01_dir.vpk");
    {
        let mut file = std::fs::File::create(&vpk_path).map_err(|e| {
            AppError::Message(format!("failed to create '{}': {e}", vpk_path.display()))
        })?;
        writer.write_to(&mut file)?;
    }

    let entries = writer.entries();
    emit_progress(app, "vpk", 100.0, "VPK build complete");
    Ok(BuildVpkResult {
        vpk_path: vpk_path.to_string_lossy().into_owned(),
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_names_well_formed() {
        for name in panorama::dashboard_template_names() {
            assert!(name.ends_with(".vxml_c"));
        }
    }
}
