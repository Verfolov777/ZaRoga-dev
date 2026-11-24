//! Background library persistence (orchestrator integration layer).
//!
//! Finished backgrounds live under `backgrounds_dir/<id>/`, each holding the
//! built `pak01_dir.vpk`, an optional `preview.<ext>`, and a `meta.json` that
//! serializes a [`BackgroundItem`].

use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};
use crate::ipc_contracts::*;

const META_FILE: &str = "meta.json";

/// Enumerate every saved background, flagging the currently installed one.
pub fn list_backgrounds() -> AppResult<Vec<BackgroundItem>> {
    let paths = crate::paths::get_app_paths()?;
    let root = PathBuf::from(&paths.backgrounds_dir);
    if !root.is_dir() {
        return Ok(Vec::new());
    }

    let installed_vpk = crate::steam_dota::installed_vpk_path();

    let mut items = Vec::new();
    for entry in std::fs::read_dir(&root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let meta_path = entry.path().join(META_FILE);
        if !meta_path.is_file() {
            continue;
        }
        let raw = match std::fs::read_to_string(&meta_path) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let mut item: BackgroundItem = match serde_json::from_str(&raw) {
            Ok(it) => it,
            Err(_) => continue, // skip corrupt/incomplete records
        };
        item.installed = installed_vpk
            .as_deref()
            .map(|p| paths_equal(p, &item.vpk_path))
            .unwrap_or(false);
        items.push(item);
    }

    // Newest first: numeric ids descending, then name.
    items.sort_by(|a, b| {
        numeric_id(&b.id)
            .cmp(&numeric_id(&a.id))
            .then_with(|| a.name.cmp(&b.name))
    });

    Ok(items)
}

/// Persist a finished background into `backgrounds_dir/<id>/`, copying the vpk
/// and preview into place, and return the finalized record.
pub fn save_background(req: SaveBackgroundRequest) -> AppResult<BackgroundItem> {
    let paths = crate::paths::get_app_paths()?;
    let dir = PathBuf::from(&paths.backgrounds_dir).join(&req.id);
    std::fs::create_dir_all(&dir)?;

    // VPK: prefer the one already placed by `build_vpk`, else copy it in.
    let vpk_path = dir.join("pak01_dir.vpk");
    let req_vpk = PathBuf::from(&req.vpk_path);
    if !vpk_path.is_file() {
        if req_vpk.is_file() {
            std::fs::copy(&req_vpk, &vpk_path)?;
        } else {
            return Err(AppError::Invalid(format!(
                "built VPK not found at {}",
                req.vpk_path
            )));
        }
    }

    // Preview: copy the source media into the folder as `preview.<ext>`.
    let preview_path = match req.preview_path.as_deref() {
        Some(src) if Path::new(src).is_file() => {
            let ext = Path::new(src)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("webm");
            let dest = dir.join(format!("preview.{ext}"));
            if !same_file(Path::new(src), &dest) {
                std::fs::copy(src, &dest)?;
            }
            Some(dest.to_string_lossy().into_owned())
        }
        _ => None,
    };

    let item = BackgroundItem {
        id: req.id,
        name: req.name,
        vpk_path: vpk_path.to_string_lossy().into_owned(),
        preview_path,
        aspect: req.aspect,
        quality: req.quality,
        installed: false,
        recipe: req.recipe,
    };

    std::fs::write(&dir.join(META_FILE), serde_json::to_string_pretty(&item)?)?;
    Ok(item)
}

/// Delete a saved background folder. Does not touch the Dota 2 install — call
/// [`crate::steam_dota::uninstall_background`] first if it is installed.
pub fn delete_background(id: &str) -> AppResult<()> {
    let paths = crate::paths::get_app_paths()?;
    let dir = PathBuf::from(&paths.backgrounds_dir).join(id);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(())
}

fn numeric_id(id: &str) -> u64 {
    id.parse::<u64>().unwrap_or(0)
}

fn paths_equal(a: &str, b: &str) -> bool {
    let pa = Path::new(a);
    let pb = Path::new(b);
    if pa == pb {
        return true;
    }
    match (pa.canonicalize(), pb.canonicalize()) {
        (Ok(pa), Ok(pb)) => pa == pb,
        _ => false,
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}
