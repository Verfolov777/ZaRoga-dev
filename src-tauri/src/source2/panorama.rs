//! Compiled Panorama (`.vxml_c` / `.vcss_c`) handling.
//!
//! The background mirrors a known-good VPK:
//!
//! * Every dashboard background name uses the same native
//!   `DOTADashboardBackgroundLastMatch` layout with a `<MoviePanel
//!   src="s2r://123/123.webm" repeat="true" autoplay="onload">`.
//! * A shared minimal stylesheet hides the old scene/map panels and makes the
//!   movie full-screen on the home page.
//! * The stock manager layout is styled separately (collapse inactive
//!   backgrounds, fade in the active one).
//! * Page-home hooks for "without events" and "cinema" modes (cinema also
//!   packs UI-hiding styles), plus monster-hoard and monster-hunter hooks.
//! * The encoded **video is packed inside the VPK** at `123/123.webm`; this is
//!   the proven working setup (VP9 4K/60 also works).
//!
//! The main dashboard stylesheet is still patched at runtime for UI colors.

use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};
use crate::ipc_contracts::*;

// ---------------------------------------------------------------------------
// Embedded templates (resources/panorama/working/)
// ---------------------------------------------------------------------------

const BUNDLED_MAIN_CSS: &[u8] = include_bytes!("../../resources/panorama/dashboard.vcss_c");

/// Working dashboard-background assets taken from a known-good Dota 2 mod:
/// native `DOTADashboardBackgroundLastMatch` layout + `<MoviePanel>` whose
/// `src` is a VPK-internal `s2r://123/123.webm`, plus the manager override.
const SHARED_LAYOUT: &[u8] =
    include_bytes!("../../resources/panorama/working/dashboard_background_last_match.vxml_c");
const SHARED_STYLE: &[u8] =
    include_bytes!("../../resources/panorama/working/shared_background.vcss_c");
const MANAGER_STYLE: &[u8] =
    include_bytes!("../../resources/panorama/working/dashboard_background_manager.vcss_c");
const MONSTER_HOARD_LAYOUT: &[u8] =
    include_bytes!("../../resources/panorama/working/dashboard_background_monster_hoard_2026.vxml_c");
const PAGE_HOME_LAYOUT: &[u8] =
    include_bytes!("../../resources/panorama/working/dashboard_page_home.vxml_c");
const PAGE_HOME_CINEMA_LAYOUT: &[u8] =
    include_bytes!("../../resources/panorama/working/dashboard_page_home_cinema.vxml_c");
const CINEMA_MENU_STYLE: &[u8] =
    include_bytes!("../../resources/panorama/working/zaroga_mod_menu.vcss_c");
const CINEMA_FRIEND_STYLE: &[u8] =
    include_bytes!("../../resources/panorama/working/friend_menu_home.vcss_c");
const CINEMA_SEARCH_STYLE: &[u8] =
    include_bytes!("../../resources/panorama/working/dashboard_search_results.vcss_c");
const EVENT_MONSTER_STYLE: &[u8] =
    include_bytes!("../../resources/panorama/working/events_monster_hunter.vcss_c");

/// The movie is packed **inside** the language VPK under this path. The working
/// layout references it as `s2r://123/123.webm`.
pub const VIDEO_VPK_PATH: &str = "123/123.webm";

pub struct BackgroundAsset {
    pub layout: &'static str,
    pub layout_data: &'static [u8],
    pub style: Option<(&'static str, &'static [u8])>,
}

/// Background names overridden by the known-good VPK. They all share the same
/// `DOTADashboardBackgroundLastMatch` layout and the shared minimal stylesheet.
const SHARED_BACKGROUNDS: &[(&str, &str)] = &[
    (
        "dashboard_background_10th_anniversary.vxml_c",
        "dashboard_background_10th_anniversary.vcss_c",
    ),
    (
        "dashboard_background_arlington_major_2022.vxml_c",
        "dashboard_background_arlington_major_2022.vcss_c",
    ),
    (
        "dashboard_background_bali_major_2023.vxml_c",
        "dashboard_background_bali_major_2023.vcss_c",
    ),
    (
        "dashboard_background_collectors_cache_2024_2.vxml_c",
        "dashboard_background_collectors_cache_2024_2.vcss_c",
    ),
    (
        "dashboard_background_collectors_cache_winter_2025.vxml_c",
        "dashboard_background_collectors_cache_winter_2025.vcss_c",
    ),
    (
        "dashboard_background_cosmic_heroes_hoard_2025.vxml_c",
        "dashboard_background_cosmic_heroes_hoard_2025.vcss_c",
    ),
    (
        "dashboard_background_dawnbreaker.vxml_c",
        "dashboard_background_dawnbreaker.vcss_c",
    ),
    (
        "dashboard_background_default.vxml_c",
        "dashboard_background_default.vcss_c",
    ),
    (
        "dashboard_background_diretide_2020.vxml_c",
        "dashboard_background_diretide_2020.vcss_c",
    ),
    (
        "dashboard_background_heroes_hoard_spring_2025.vxml_c",
        "dashboard_background_heroes_hoard_spring_2025.vcss_c",
    ),
    (
        "dashboard_background_hoodwink.vxml_c",
        "dashboard_background_hoodwink.vcss_c",
    ),
    (
        "dashboard_background_largo.vxml_c",
        "dashboard_background_largo.vcss_c",
    ),
    (
        "dashboard_background_last_match.vxml_c",
        "dashboard_background_last_match.vcss_c",
    ),
    (
        "dashboard_background_lima_major_2023.vxml_c",
        "dashboard_background_lima_major_2023.vcss_c",
    ),
    (
        "dashboard_background_loadout_treasure.vxml_c",
        "dashboard_background_loadout_treasure.vcss_c",
    ),
    (
        "dashboard_background_map_update_2023.vxml_c",
        "dashboard_background_map_update_2023.vcss_c",
    ),
    (
        "dashboard_background_marci.vxml_c",
        "dashboard_background_marci.vcss_c",
    ),
    (
        "dashboard_background_primal_beast.vxml_c",
        "dashboard_background_primal_beast.vcss_c",
    ),
    (
        "dashboard_background_stockholm_major_2022.vxml_c",
        "dashboard_background_stockholm_major_2022.vcss_c",
    ),
];

/// Files to pack into the language VPK. Mirrors the three known-good VPKs:
/// all shared background names use one LastMatch layout + one style; the
/// monster-hoard layout/style and monster-hunter hooks are always included.
/// The home page is omitted for "events", minimal for "without events", and
/// replaced by the cinema layout + UI-hiding styles for "cinema".
pub fn background_assets(mode: MenuMode) -> Vec<BackgroundAsset> {
    let mut out = Vec::new();
    for &(layout, style) in SHARED_BACKGROUNDS {
        out.push(BackgroundAsset {
            layout,
            layout_data: SHARED_LAYOUT,
            style: Some((style, SHARED_STYLE)),
        });
    }
    out.push(BackgroundAsset {
        layout: "dashboard_background_monster_hoard_2026.vxml_c",
        layout_data: MONSTER_HOARD_LAYOUT,
        style: Some((
            "dashboard_background_monster_hoard_2026.vcss_c",
            SHARED_STYLE,
        )),
    });
    match mode {
        MenuMode::Events => {}
        MenuMode::WithoutEvents => out.push(BackgroundAsset {
            layout: "dashboard_page_home.vxml_c",
            layout_data: PAGE_HOME_LAYOUT,
            style: None,
        }),
        MenuMode::Cinema => out.push(BackgroundAsset {
            layout: "dashboard_page_home.vxml_c",
            layout_data: PAGE_HOME_CINEMA_LAYOUT,
            style: None,
        }),
    }
    out.push(BackgroundAsset {
        layout: "events/monster_hunter/dashboard_background_monster_hunter.vxml_c",
        layout_data: SHARED_LAYOUT,
        style: Some((
            "events/monster_hunter/dashboard_background_monster_hunter.vcss_c",
            EVENT_MONSTER_STYLE,
        )),
    });
    out
}

/// Styles not tied to a layout (the stock manager layout consumes these).
pub fn extra_styles(mode: MenuMode) -> Vec<(&'static str, &'static [u8])> {
    let mut out: Vec<(&'static str, &'static [u8])> =
        vec![("dashboard_background_manager.vcss_c", MANAGER_STYLE)];
    if mode == MenuMode::Cinema {
        out.push(("zaroga_mod/menu.vcss_c", CINEMA_MENU_STYLE));
        out.push(("friend_menu_home.vcss_c", CINEMA_FRIEND_STYLE));
        out.push(("dashboard_search_results.vcss_c", CINEMA_SEARCH_STYLE));
    }
    out
}

/// Internal VPK path the color-patched main stylesheet is written under.
pub const VCSS_TARGET_PATH: &str = "panorama/styles/dashboard.vcss_c";

/// Legacy loose-video path used by older installs. New installs pack
/// the video inside the VPK at [`VIDEO_VPK_PATH`]; this constant is only needed
/// by the uninstaller to clean up legacy state.
pub const LOOSE_VIDEO_REL_PATH: &str =
    "dota/panorama/videos/events/map_update_2023/map_update_2023_embiggening.webm";

// ---------------------------------------------------------------------------
// Color targets (main dashboard stylesheet)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorTarget {
    PlayButton,
    TopBar,
    MatchPanel,
}

/// Stock dashboard colors (7-byte `#RRGGBB`) replaced by the theme.
const STOCK_COLORS: &[(ColorTarget, &str)] = &[
    (ColorTarget::PlayButton, "#3cad53"),
    (ColorTarget::TopBar, "#0E1619"),
    (ColorTarget::MatchPanel, "#283136"),
];

// ---------------------------------------------------------------------------
// Dashboard background style name for a given layout name
// ---------------------------------------------------------------------------

/// For a layout name `X.vxml_c`, the matching stylesheet name is `X.vcss_c`.
pub fn background_style_name(layout_name: &str) -> String {
    layout_name.replace(".vxml_c", ".vcss_c")
}

// ---------------------------------------------------------------------------
// Dashboard background layout names
// ---------------------------------------------------------------------------

pub fn dashboard_template_names() -> Vec<&'static str> {
    background_assets(MenuMode::Cinema)
        .into_iter()
        .map(|a| a.layout)
        .collect()
}

pub fn load_main_dashboard_css() -> AppResult<Vec<u8>> {
    Ok(BUNDLED_MAIN_CSS.to_vec())
}

// ---------------------------------------------------------------------------
// Color patching (main dashboard stylesheet)
// ---------------------------------------------------------------------------

pub fn patch_byte_sequence(blob: &[u8], needle: &[u8], replacement: &[u8]) -> AppResult<Vec<u8>> {
    if needle.is_empty() {
        return Err(AppError::Message("patch needle must not be empty".into()));
    }
    if needle.len() != replacement.len() {
        return Err(AppError::Message(format!(
            "patch requires equal-length replacement (needle {} bytes, replacement {} bytes)",
            needle.len(),
            replacement.len()
        )));
    }
    let mut out = blob.to_vec();
    let mut replaced = 0usize;
    let mut idx = 0usize;
    while idx + needle.len() <= out.len() {
        if &out[idx..idx + needle.len()] == needle {
            out[idx..idx + replacement.len()].copy_from_slice(replacement);
            replaced += 1;
            idx += needle.len();
        } else {
            idx += 1;
        }
    }
    if replaced == 0 {
        return Err(AppError::Message("patch target not found in template".into()));
    }
    Ok(out)
}

fn validate_hex_color(color: &str) -> AppResult<()> {
    let trimmed = color.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if (hex.len() != 6 && hex.len() != 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AppError::Invalid(format!(
            "invalid color {color:?}: expected #RRGGBB or #RRGGBBAA"
        )));
    }
    Ok(())
}

/// Overwrite the stock dashboard colors in the main stylesheet with the theme's.
pub fn patch_colors(blob: &[u8], theme: &UiTheme) -> AppResult<Vec<u8>> {
    let mut out = blob.to_vec();
    let mut replaced_any = false;
    for &(target, stock_hex) in STOCK_COLORS {
        let custom_hex = match target {
            ColorTarget::PlayButton => theme.play_button.as_str(),
            ColorTarget::TopBar => theme.top_bar.as_str(),
            ColorTarget::MatchPanel => theme.match_panel.as_str(),
        };
        validate_hex_color(custom_hex)?;
        if let Ok(patched) = patch_byte_sequence(&out, stock_hex.as_bytes(), custom_hex.as_bytes()) {
            out = patched;
            replaced_any = true;
        }
    }
    if !replaced_any {
        return Err(AppError::Message(
            "none of the stock dashboard colors were found; color offsets may have changed".into(),
        ));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// resourcecompiler.exe (optional; for regenerating templates)
// ---------------------------------------------------------------------------

pub fn find_resource_compiler() -> Option<PathBuf> {
    let mut cands = Vec::new();
    if let Ok(info) = crate::steam_dota::detect_dota_install() {
        if let Some(dota) = info.dota_path.as_deref() {
            let root = PathBuf::from(dota);
            cands.push(root.join("game/bin/win64/resourcecompiler.exe"));
            cands.push(root.join("game/dota/bin/win64/resourcecompiler.exe"));
        }
    }
    cands.into_iter().find(|c| c.is_file())
}

pub fn resource_compiler_available() -> bool {
    find_resource_compiler().is_some()
}

/// Compile a `.vxml_c`/`.vcss_c` from source (full-fidelity fallback).
#[allow(dead_code)]
pub fn compile_with_resource_compiler(source: &str, out_path: &Path) -> AppResult<Vec<u8>> {
    let rc = find_resource_compiler().ok_or_else(|| {
        AppError::Message("resourcecompiler.exe (Dota 2 Workshop Tools) was not found".into())
    })?;
    let src_path = out_path.with_extension("src");
    std::fs::write(&src_path, source.as_bytes())?;
    let output = std::process::Command::new(&rc)
        .arg("-i")
        .arg(&src_path)
        .output()
        .map_err(|e| AppError::Message(format!("failed to run resourcecompiler: {e}")))?;
    if !output.status.success() {
        return Err(AppError::Message(format!(
            "resourcecompiler failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let _ = std::fs::remove_file(&src_path);
    std::fs::read(out_path).map_err(|e| AppError::Message(format!("failed to read output: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_hex_colors() {
        assert!(validate_hex_color("#D32F2F").is_ok());
        assert!(validate_hex_color("red").is_err());
    }

    #[test]
    fn byte_sequence_patch_replaces_all() {
        assert_eq!(&patch_byte_sequence(b"xx#abc#abc", b"#abc", b"#def").unwrap(), b"xx#def#def");
    }

    #[test]
    fn style_name_derives_correctly() {
        assert_eq!(
            background_style_name("dashboard_background_default.vxml_c"),
            "dashboard_background_default.vcss_c"
        );
    }

    #[test]
    fn template_names_well_formed() {
        for n in dashboard_template_names() {
            assert!(n.ends_with(".vxml_c"));
        }
    }

    /// The known-good assets are embedded and point at the VPK movie.
    #[test]
    fn working_background_assets_are_valid() {
        let events = background_assets(MenuMode::Events);
        assert_eq!(events.len(), 21);
        assert!(!events
            .iter()
            .any(|a| a.layout == "dashboard_page_home.vxml_c"));
        let last_match = events
            .iter()
            .find(|a| a.layout == "dashboard_background_last_match.vxml_c")
            .expect("last_match layout");
        assert!(last_match.style.is_some());
        assert!(last_match
            .layout_data
            .windows(b"123/123.webm".len())
            .any(|w| w == b"123/123.webm"));
        let monster = events
            .iter()
            .find(|a| a.layout == "dashboard_background_monster_hoard_2026.vxml_c")
            .expect("monster hoard layout");
        assert!(monster.style.is_some());

        let without = background_assets(MenuMode::WithoutEvents);
        assert_eq!(without.len(), 22);
        let home_without = without
            .iter()
            .find(|a| a.layout == "dashboard_page_home.vxml_c")
            .expect("minimal home");
        assert_eq!(home_without.layout_data.len(), 1613);

        let cinema = background_assets(MenuMode::Cinema);
        assert_eq!(cinema.len(), 22);
        let home_cinema = cinema
            .iter()
            .find(|a| a.layout == "dashboard_page_home.vxml_c")
            .expect("cinema home");
        assert_eq!(home_cinema.layout_data.len(), 2091);

        assert_eq!(extra_styles(MenuMode::Events).len(), 1);
        let cinema_styles = extra_styles(MenuMode::Cinema);
        assert_eq!(cinema_styles.len(), 4);
        assert!(cinema_styles
            .iter()
            .any(|(path, _)| *path == "zaroga_mod/menu.vcss_c"));
        assert!(CINEMA_FRIEND_STYLE
            .windows(b"zaroga_mod/menu.vcss".len())
            .any(|w| w == b"zaroga_mod/menu.vcss"));
        assert_eq!(VIDEO_VPK_PATH, "123/123.webm");
    }

    #[test]
    fn color_patch_replaces_stock() {
        let theme = UiTheme {
            play_button: "#D32F2F".into(),
            top_bar: "#1976D2".into(),
            match_panel: "#388E3C".into(),
            enabled: true,
        };
        let mut blob = Vec::new();
        for &(_, hex) in STOCK_COLORS {
            blob.extend_from_slice(hex.as_bytes());
            blob.push(b';');
        }
        let patched = patch_colors(&blob, &theme).unwrap();
        assert!(patched.windows(7).any(|w| w == b"#D32F2F"));
    }
}
