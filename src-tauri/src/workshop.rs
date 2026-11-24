//! Wallpaper Engine workshop scanner.
//!
//! Discovers Wallpaper Engine (Steam AppID 431960) workshop content across the
//! primary Steam install and any additional Steam library folders, reads each
//! item's `project.json`, and classifies it for the workshop browser.

use std::fs;
use std::path::{Path, PathBuf};

use tauri::Emitter;

use crate::error::{AppError, AppResult};
use crate::ipc_contracts::{ProgressEvent, WorkshopItem, EVT_PROGRESS};

const WE_APP_ID: &str = "431960";

// ---------------------------------------------------------------------------
// Public API (matches `lib.rs`)
// ---------------------------------------------------------------------------

pub fn scan_workshop(app: &tauri::AppHandle) -> AppResult<Vec<WorkshopItem>> {
    let dirs = workshop_content_dirs()?;
    if dirs.is_empty() {
        emit_progress(app, 100.0, "No Wallpaper Engine workshop folder found");
        return Ok(Vec::new());
    }

    // Collect items from every library folder, dedup by id.
    let mut seen = std::collections::HashSet::new();
    let mut items: Vec<WorkshopItem> = Vec::new();

    for dir in &dirs {
        let entries = match fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            if !seen.insert(id.clone()) {
                continue;
            }
            items.push(scan_folder(&path, &id));
        }
    }

    // Newest first (workshop ids are monotonically increasing).
    items.sort_by(|a, b| numeric_id(&b.id).cmp(&numeric_id(&a.id)));

    emit_progress(app, 100.0, "Workshop scan complete");
    Ok(items)
}

pub fn get_workshop_source(id: &str) -> AppResult<WorkshopItem> {
    let dirs = workshop_content_dirs()?;
    for dir in dirs {
        let folder = dir.join(id);
        if folder.is_dir() {
            return Ok(scan_folder(&folder, id));
        }
    }
    Err(AppError::Invalid(format!(
        "Wallpaper Engine workshop item {id} was not found"
    )))
}

// ---------------------------------------------------------------------------
// Locating the workshop content directories
// ---------------------------------------------------------------------------

/// Return every existing `<library>/steamapps/workshop/content/431960/` dir.
/// Never errors on a missing Steam install — an empty list means "not found".
fn workshop_content_dirs() -> AppResult<Vec<PathBuf>> {
    let info = match crate::steam_dota::detect_dota_install() {
        Ok(info) => info,
        Err(_) => return Ok(Vec::new()),
    };
    let Some(steam) = info.steam_path else {
        return Ok(Vec::new());
    };

    let steam_path = PathBuf::from(steam);
    let mut libraries = vec![steam_path.clone()];
    for extra in library_folders(&steam_path) {
        if !libraries.contains(&extra) {
            libraries.push(extra);
        }
    }

    let mut dirs = Vec::new();
    for lib in libraries {
        let dir = lib
            .join("steamapps")
            .join("workshop")
            .join("content")
            .join(WE_APP_ID);
        if dir.is_dir() {
            dirs.push(dir);
        }
    }
    Ok(dirs)
}

/// Parse additional library folders from `steamapps/libraryfolders.vdf`.
fn library_folders(steam_path: &Path) -> Vec<PathBuf> {
    let vdf = steam_path.join("steamapps").join("libraryfolders.vdf");
    let Ok(text) = fs::read_to_string(&vdf) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for line in text.lines() {
        let Some(pos) = line.find("\"path\"") else {
            continue;
        };
        let rest = &line[pos + 6..];
        let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ':');
        if let Some(val) = parse_quoted(rest) {
            // VDF escapes backslashes; restore them for the filesystem.
            let p = PathBuf::from(val.replace("\\\\", "\\"));
            if p.is_dir() && p != steam_path {
                out.push(p);
            }
        }
    }
    out
}

/// Return the first `"..."` quoted token in `s`, if any.
fn parse_quoted(s: &str) -> Option<&str> {
    let s = s.trim_start();
    let s = s.strip_prefix('"')?;
    s.split('"').next()
}

// ---------------------------------------------------------------------------
// Per-folder scanning
// ---------------------------------------------------------------------------

fn scan_folder(folder: &Path, id: &str) -> WorkshopItem {
    let project = fs::read_to_string(folder.join("project.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());

    let (workshop_type, title, file_field) = match &project {
        Some(p) => {
            let raw_type = p.get("type").and_then(|v| v.as_str()).unwrap_or("unknown");
            let workshop_type = classify_type(raw_type);
            let title = p
                .get("title")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| id.to_string());
            let file_field = p
                .get("file")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            (workshop_type, title, file_field)
        }
        None => ("unknown".to_string(), id.to_string(), None),
    };

    let preview_path = find_preview(folder);
    let (source_path, source_kind) = find_source(folder, &workshop_type, file_field.as_deref());

    WorkshopItem {
        id: id.to_string(),
        title,
        workshop_type,
        preview_path,
        source_path,
        source_kind,
    }
}

fn classify_type(raw: &str) -> String {
    let t = raw.to_ascii_lowercase();
    if t.contains("video") {
        "video".to_string()
    } else if t.contains("scene") {
        "scene".to_string()
    } else if t.contains("web") {
        "web".to_string()
    } else {
        "unknown".to_string()
    }
}

/// Prefer `preview.jpg`, then `.gif`, then `.png`.
fn find_preview(folder: &Path) -> Option<String> {
    for name in ["preview.jpg", "preview.jpeg", "preview.gif", "preview.png", "preview.webp"] {
        let p = folder.join(name);
        if p.is_file() {
            return Some(path_string(&p));
        }
    }
    None
}

fn find_source(folder: &Path, workshop_type: &str, file_field: Option<&str>) -> (Option<String>, String) {
    match workshop_type {
        "video" => {
            if let Some(f) = file_field {
                let p = resolve_relative(folder, f);
                if p.is_file() {
                    return (Some(path_string(&p)), "video".to_string());
                }
            }
            if let Some(v) = largest_video(folder) {
                return (Some(path_string(&v)), "video".to_string());
            }
            (None, "video".to_string())
        }
        "scene" => {
            if let Some(asset) = largest_scene_asset(folder) {
                return (Some(path_string(&asset)), media_kind(&asset));
            }
            (None, "scene".to_string())
        }
        _ => {
            // web / unknown: expose a video if one exists anyway.
            if let Some(v) = largest_video(folder) {
                return (Some(path_string(&v)), "video".to_string());
            }
            (None, "unknown".to_string())
        }
    }
}

fn largest_video(folder: &Path) -> Option<PathBuf> {
    largest_by_ext(folder, &["mp4", "webm", "mov", "mkv", "avi", "wmv"])
}

fn largest_scene_asset(folder: &Path) -> Option<PathBuf> {
    largest_by_ext(folder, &["mp4", "webm", "pkg"])
}

fn media_kind(path: &Path) -> String {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("pkg") => "scene".to_string(),
        _ => "video".to_string(),
    }
}

fn largest_by_ext(folder: &Path, exts: &[&str]) -> Option<PathBuf> {
    let entries = fs::read_dir(folder).ok()?;
    let mut best: Option<(u64, PathBuf)> = None;
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if !exts.contains(&ext.as_str()) {
            continue;
        }
        let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        if best.as_ref().map_or(true, |(s, _)| size > *s) {
            best = Some((size, p));
        }
    }
    best.map(|(_, p)| p)
}

fn resolve_relative(folder: &Path, file: &str) -> PathBuf {
    let trimmed = file.trim().strip_prefix("file://").unwrap_or(file.trim());
    let p = Path::new(trimmed);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        folder.join(p)
    }
}

// ---------------------------------------------------------------------------
// Utilities
// ---------------------------------------------------------------------------

fn numeric_id(id: &str) -> u64 {
    id.parse::<u64>().unwrap_or(0)
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn emit_progress(app: &tauri::AppHandle, percent: f64, message: &str) {
    let _ = app.emit(
        EVT_PROGRESS,
        ProgressEvent {
            task_id: "workshop".to_string(),
            stage: "workshop".to_string(),
            percent,
            message: message.to_string(),
        },
    );
}
