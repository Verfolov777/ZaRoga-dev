//! Portable recipe sharing (`.zrbg`).
//!
//! A recipe is a JSON description of a background *without* the (possibly
//! copyrighted) source video. The source is referenced only by id and/or a
//! SHA-256 content hash, so a friend can rebuild the background as long as
//! they already have the same source (the same Workshop item, or an identical
//! local file).

use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult};
use crate::ipc_contracts::*;

/// Current recipe format version.
const RECIPE_VERSION: u32 = 1;

const SOURCE_NOT_FOUND: &str = "source not found / hash mismatch";
const NO_VIDEO_SOURCE: &str = "this recipe has no video source (scene)";

/// Serialize `recipe` to pretty JSON and write it to `path`.
///
/// The UI already picked a `.zrbg` filename; if `path` has no extension we
/// append `.zrbg`. For a `LocalFile` source with a known path we store the
/// file's SHA-256 and size *in the recipe* — never the video bytes.
pub fn export_recipe(mut recipe: Recipe, path: &str) -> AppResult<()> {
    if recipe.version != RECIPE_VERSION {
        return Err(AppError::Invalid(format!(
            "unsupported recipe version {} (expected {})",
            recipe.version, RECIPE_VERSION
        )));
    }

    if let RecipeSource::LocalFile {
        path: Some(p),
        sha256,
        size,
    } = &mut recipe.source
    {
        let src = PathBuf::from(p.as_str());
        if src.is_file() {
            *size = std::fs::metadata(&src).ok().map(|m| m.len());
            *sha256 = Some(sha256_of_file(&src)?);
        }
    }

    let json = serde_json::to_string_pretty(&recipe)?;

    let out = if Path::new(path).extension().is_none() {
        format!("{}.zrbg", path)
    } else {
        path.to_string()
    };

    std::fs::write(&out, json)?;
    Ok(())
}

/// Read and parse a `.zrbg` recipe file, validating version and required fields.
pub fn import_recipe(path: &str) -> AppResult<Recipe> {
    let text = std::fs::read_to_string(path)?;
    let recipe: Recipe = serde_json::from_str(&text)?;

    if recipe.version != RECIPE_VERSION {
        return Err(AppError::Invalid(format!(
            "unsupported recipe version {} (expected {})",
            recipe.version, RECIPE_VERSION
        )));
    }

    if recipe.name.trim().is_empty() {
        return Err(AppError::Invalid("recipe is missing a name".to_string()));
    }

    Ok(recipe)
}

/// Resolve a recipe back to a concrete local video path the pipeline can use.
pub fn resolve_recipe_source(recipe: &Recipe) -> AppResult<String> {
    match &recipe.source {
        RecipeSource::Workshop {
            workshop_id,
            sha256,
            ..
        } => {
            let item = crate::workshop::get_workshop_source(workshop_id)
                .map_err(|_| AppError::Invalid(SOURCE_NOT_FOUND.to_string()))?;
            let source_path = item
                .source_path
                .ok_or_else(|| AppError::Invalid(SOURCE_NOT_FOUND.to_string()))?;
            let path = Path::new(&source_path);
            if !path.is_file() {
                return Err(AppError::Invalid(SOURCE_NOT_FOUND.to_string()));
            }
            if let Some(expected) = sha256 {
                ensure_hash_matches(path, expected)?;
            }
            Ok(source_path)
        }
        RecipeSource::LocalFile {
            path: Some(p),
            sha256,
            ..
        } => {
            let path = Path::new(p);
            if path.is_file() {
                if let Some(expected) = sha256 {
                    ensure_hash_matches(path, expected)?;
                }
                return Ok(p.clone());
            }
            // The original path is gone; if we have a hash, look for an
            // identical file among the user's backgrounds.
            if let Some(expected) = sha256 {
                if let Some(found) = find_matching_background(expected)? {
                    return Ok(found);
                }
            }
            Err(AppError::Invalid(SOURCE_NOT_FOUND.to_string()))
        }
        RecipeSource::LocalFile { path: None, .. } | RecipeSource::Scene => {
            Err(AppError::Invalid(NO_VIDEO_SOURCE.to_string()))
        }
    }
}

fn ensure_hash_matches(path: &Path, expected: &str) -> AppResult<()> {
    let actual = sha256_of_file(path)?;
    if !actual.eq_ignore_ascii_case(expected.trim()) {
        return Err(AppError::Invalid(SOURCE_NOT_FOUND.to_string()));
    }
    Ok(())
}

/// Compute the lowercase-hex SHA-256 of a file, reading it in chunks.
fn sha256_of_file(path: &Path) -> AppResult<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Recursively search the backgrounds directory for a file whose SHA-256
/// matches `expected`, returning its path if found.
fn find_matching_background(expected: &str) -> AppResult<Option<String>> {
    let paths = crate::paths::get_app_paths()?;
    let root = PathBuf::from(&paths.backgrounds_dir);
    if !root.is_dir() {
        return Ok(None);
    }

    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.is_file() {
                if let Ok(h) = sha256_of_file(&p) {
                    if h.eq_ignore_ascii_case(expected.trim()) {
                        return Ok(Some(p.to_string_lossy().into_owned()));
                    }
                }
            }
        }
    }
    Ok(None)
}
