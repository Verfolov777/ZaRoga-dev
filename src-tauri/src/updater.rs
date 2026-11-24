//! Safe auto-update check.
//!
//! [`check_updates`] makes a single, idempotent HTTP call to the GitHub
//! releases API and never errors the UI: every failure path collapses to
//! `update_available: false` plus a human-readable note. The hourly re-check
//! is driven from the frontend by simply calling [`check_updates`] again —
//! there is no caching or other side effect to manage.
//!
//! # Release artifact integrity
//!
//! Downloads are not performed here yet. When a download-and-verify step is
//! added, releases are expected to ship a binary asset plus two detached
//! sidecar files named after the asset:
//!
//! * `<asset>.sha256` — lowercase-hex SHA-256 of the asset, checked with
//!   [`verify_sha256`].
//! * `<asset>.sig`    — a 64-byte raw Ed25519 signature (no ASN.1 wrapper, not
//!   hex-encoded) over the asset bytes, checked with [`verify_ed25519`].

use ed25519_dalek::{Signature, VerifyingKey};
use tauri::AppHandle;

use crate::error::AppResult;
use crate::ipc_contracts::UpdateInfo;

/// Release repository in `owner/repo` form. Leave empty until the public
/// repository is published; update checks stay disabled while it is empty.
const GITHUB_REPO: &str = "";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Release signing public key.
///
/// **Placeholder** — the orchestrator must replace this with the real 32-byte
/// Ed25519 public key used to sign release assets before shipping. A zero key
/// can never verify a real signature, so [`verify_ed25519`] safely returns
/// `false` for every signature until then.
const ED25519_PUBLIC_KEY: [u8; 32] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

const UPDATE_ENABLED: bool = false;

/// Check GitHub for the latest release and report whether an update exists.
pub fn check_updates(_app: &AppHandle) -> AppResult<UpdateInfo> {
    let current = CURRENT_VERSION.to_string();

    let fallback = UpdateInfo {
        update_available: false,
        current_version: current.clone(),
        latest_version: current.clone(),
        notes: String::new(),
        download_url: None,
    };

    if !UPDATE_ENABLED || GITHUB_REPO.is_empty() {
        return Ok(UpdateInfo {
            notes: "Automatic update checks are disabled.".to_string(),
            ..fallback
        });
    }

    let url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        GITHUB_REPO
    );
    let user_agent = format!("ZaRoga/{}", CURRENT_VERSION);

    let response = match ureq::get(&url).set("User-Agent", &user_agent).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _body)) => {
            let note = match code {
                403 | 429 => "GitHub rate limit reached; update check skipped.".to_string(),
                404 => "No releases found for this repository.".to_string(),
                other => format!("Update check failed (HTTP {other})."),
            };
            return Ok(UpdateInfo {
                notes: note,
                ..fallback
            });
        }
        Err(ureq::Error::Transport(t)) => {
            return Ok(UpdateInfo {
                notes: format!("Update check failed: {t}"),
                ..fallback
            });
        }
    };

    let body: serde_json::Value = match response.into_json() {
        Ok(v) => v,
        Err(e) => {
            return Ok(UpdateInfo {
                notes: format!("Could not parse the update response: {e}"),
                ..fallback
            });
        }
    };

    let tag_name = body
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();

    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let release_body = body.get("body").and_then(|v| v.as_str()).unwrap_or("");

    let mut notes = String::new();
    if !name.is_empty() {
        notes.push_str(name);
        if !release_body.is_empty() {
            notes.push_str("\n\n");
        }
    }
    notes.push_str(release_body);

    let download_url = body
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|assets| {
            assets.iter().find_map(|a| {
                a.get("browser_download_url")
                    .and_then(|u| u.as_str())
                    .map(|s| s.to_string())
            })
        });

    let update_available = match (parse_version(&tag_name), parse_version(CURRENT_VERSION)) {
        (Some(latest), Some(cur)) => latest > cur,
        _ => false,
    };

    let latest_version = if tag_name.is_empty() {
        current.clone()
    } else {
        tag_name
    };

    Ok(UpdateInfo {
        update_available,
        current_version: current,
        latest_version,
        notes,
        download_url,
    })
}

/// Verify a lowercase-hex SHA-256 digest against raw bytes.
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(bytes);
    let actual = hex::encode(digest);
    actual.eq_ignore_ascii_case(expected_hex.trim())
}

/// Verify a detached Ed25519 signature over `bytes`.
///
/// `signature` must be the raw 64-byte signature, exactly as stored in the
/// `<asset>.sig` sidecar file (not hex-encoded, no ASN.1 wrapper).
pub fn verify_ed25519(bytes: &[u8], signature: &[u8; 64]) -> bool {
    let Ok(key) = VerifyingKey::from_bytes(&ED25519_PUBLIC_KEY) else {
        return false;
    };
    let sig = Signature::from_bytes(signature);
    key.verify_strict(bytes, &sig).is_ok()
}

/// Parse a `major.minor.patch` version, ignoring a leading `v` and any
/// non-numeric suffix (e.g. `v1.2.3-beta` -> `(1, 2, 3)`).
fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim();
    let s = s.strip_prefix('v').unwrap_or(s);
    let mut it = s.split('.');

    let major = parse_component(it.next()?)?;
    let minor = it.next().map(parse_component).unwrap_or(Some(0))?;
    let patch = it.next().map(parse_component).unwrap_or(Some(0))?;

    Some((major, minor, patch))
}

fn parse_component(s: &str) -> Option<u32> {
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse().ok()
    }
}
