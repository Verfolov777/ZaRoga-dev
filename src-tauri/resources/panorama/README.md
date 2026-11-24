# Panorama template resources

Compiled Source-2 Panorama assets from three known-good Dota 2 background VPKs
(events / without events / cinema). They are embedded in the binary with
`include_bytes!` (see `src-tauri/src/source2/panorama.rs`).

## Files

| File | Role |
| --- | --- |
| `working/dashboard_background_last_match.vxml_c` | Native `DOTADashboardBackgroundLastMatch` layout. Movie: `<MoviePanel id="MovieBackground" src="s2r://123/123.webm" repeat="true" autoplay="onload" />`. Packed under every background name. |
| `working/shared_background.vcss_c` | Shared minimal style for all background names: sizes `#MovieBackground`, hides the old `#BackgroundScene`/`#BackgroundMap`, full opacity on the home page, and hides the monster-hoard “Show treasure” title/button. |
| `working/dashboard_background_manager.vcss_c` | Style for the stock manager layout: collapse inactive backgrounds, fade in the active one. |
| `working/dashboard_background_monster_hoard_2026.vxml_c` | Monster-hoard background; the “View Treasure” title/button block has been removed from the layout. |
| `working/dashboard_page_home.vxml_c` | "Without events" home page (1613 bytes). |
| `working/dashboard_page_home_cinema.vxml_c` | "Cinema" home page (2091 bytes). |
| `working/zaroga_mod_menu.vcss_c` | Cinema UI-hiding styles (social controls, right column, event toggle/treasure). |
| `working/friend_menu_home.vcss_c` | Cinema friend-menu override (imports `zaroga_mod/menu`). |
| `working/dashboard_search_results.vcss_c` | Cinema search-results override (imports `zaroga_mod/menu`). |
| `working/events_monster_hunter.vcss_c` | Monster-hunter event style. |
| `dashboard.vcss_c` | Main dashboard stylesheet; UI theme colors are patched at runtime. |
| `README.md` | This file. |

## Menu modes

- **Events:** no `dashboard_page_home` override; stock home page with all buttons/events.
- **Without events:** `dashboard_page_home` 1613 (minimal home; one small element may remain).
- **Cinema:** `dashboard_page_home` 2091 + `zaroga_mod/menu`, `friend_menu_home`, `dashboard_search_results` CSS; no home-page buttons.

## How the video is installed

The encoded video is **packed inside `pak01_dir.vpk`** at `123/123.webm`. The
layout references it as `s2r://123/123.webm`. This is the proven working setup
(VP9 4K/60 was tested). No loose video file is written for new installs.

## VPK v2

The app writes VPK v2 itself: 28-byte header, extension/directory/name tree,
inline file data (`archiveIndex = 0x7FFF`), 28-byte archive-MD5 records (1 MiB
chunks), and the 48-byte "other MD5" section. The writer is validated against a
real `pak01_dir.vpk` and by loading the resulting archive in Dota 2.
