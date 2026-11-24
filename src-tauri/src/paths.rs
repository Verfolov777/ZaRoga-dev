//! Filesystem layout with Portable-mode detection (spec section 3.3).
//!
//! * Portable mode: a `ZaRoga-data` folder next to the executable.
//! * Standard mode: Documents / %APPDATA% / %LOCALAPPDATA%.

use std::path::PathBuf;

use crate::error::AppResult;
use crate::ipc_contracts::AppPaths;

const APP_DIR: &str = "ZaRoga";
const LOCAL_DIR: &str = "ZaRogaData";
const PORTABLE_DIR: &str = "ZaRoga-data";

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Detect which layout is active and return the concrete directories.
pub fn get_app_paths() -> AppResult<AppPaths> {
    let exe = exe_dir();
    let portable = exe.join(PORTABLE_DIR);

    if portable.is_dir() {
        return Ok(AppPaths {
            portable: true,
            backgrounds_dir: portable.join("backgrounds").to_string_lossy().into_owned(),
            settings_dir: portable.join("settings").to_string_lossy().into_owned(),
            logs_dir: portable.join("logs").to_string_lossy().into_owned(),
            temp_dir: portable.join("temp").to_string_lossy().into_owned(),
            projects_dir: portable.join("backgrounds").to_string_lossy().into_owned(),
        });
    }

    let docs = dirs::document_dir().unwrap_or_else(|| exe.clone());
    let cfg = dirs::config_dir().unwrap_or_else(|| exe.clone());
    let local = dirs::data_local_dir().unwrap_or_else(|| exe.clone());

    Ok(AppPaths {
        portable: false,
        backgrounds_dir: docs.join(APP_DIR).to_string_lossy().into_owned(),
        settings_dir: cfg.join(APP_DIR).to_string_lossy().into_owned(),
        logs_dir: local.join(LOCAL_DIR).to_string_lossy().into_owned(),
        temp_dir: local
            .join(LOCAL_DIR)
            .join("temp")
            .to_string_lossy()
            .into_owned(),
        projects_dir: docs.join(APP_DIR).to_string_lossy().into_owned(),
    })
}

/// Ensure all directories exist and return the resolved paths.
pub fn ensure_dirs() -> AppResult<AppPaths> {
    let p = get_app_paths()?;
    for d in [
        &p.backgrounds_dir,
        &p.settings_dir,
        &p.logs_dir,
        &p.temp_dir,
        &p.projects_dir,
    ] {
        std::fs::create_dir_all(d)?;
    }
    Ok(p)
}
