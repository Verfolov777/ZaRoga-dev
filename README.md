# ZaRoga

Desktop app (Windows x64) to create, preview and install custom **Dota 2 main-menu backgrounds** (video, live procedural scenes, Wallpaper Engine video wallpapers), **custom music** and **Panorama UI color overrides** — in one click, without touching Valve's base archives.

Built on **Tauri v2 (Rust)** + **React 18 / TypeScript / TailwindCSS / Zustand** + **Three.js (WebGL/GLSL)** + **FFmpeg**.

> For a polished, user-facing overview see [`DESCRIPTION.md`](DESCRIPTION.md) (Russian).

> ⚠️ This is a cosmetic modding tool. It does not inject code and does not touch ranked/network gameplay. It bundles compiled Panorama resources for Dota 2 compatibility; Dota 2 and Valve assets remain Valve's property. User videos, music and other media are not part of this repository.
>
> License: see [NOTICE.md](NOTICE.md). No license is granted unless a `LICENSE` file is added.

---

## What it can do

- **Video backgrounds** from a local file or a Wallpaper Engine video wallpaper.
- **Procedural live scenes** (Three.js/GLSL) that loop perfectly by design.
- **Seamless loop finder** with a two-handle trim timeline, plus 16:9 / 21:9 / 32:9 cropping.
- **Encoding controls**: resolution presets (720p … 4K, including 2880×1620), frame rate (source/24/30/60), VP9 or VP8, CRF quality.
- **Music by game event**: menu, game start, hero select, victory, defeat — single/random/playlist, volume, fades, normalize, crossfade.
- **UI colors**: play button, top bar, match-search panel.
- **Menu modes**: with events (stock home page), without events (minimal home page), or cinema (no home-page buttons, video only). The monster-hoard “Show treasure” button is hidden in all modes.
- **Side archives**: any `pakNN_dir.vpk` already in the language folder (e.g. `pak02_dir.vpk`) is moved aside while installed, so it cannot override the selected mode; it is restored on uninstall.
- **Library**: preview, install/uninstall, edit, share `.zrbg` recipes, delete.
- **Signed auto-updates** from the public release feed, with an in-app banner and install progress.
- **One-click install** with automatic backups, and a clean "Back to clean Dota" uninstall.

---

## How it works (safe injection)

Dota 2 loads extra resources from per-language folders such as `game/dota_<lang>/pak01_dir.vpk`. ZaRoga:

1. Picks the folder for Dota's **current UI language** (`game/dota/cfg/boot.vcfg` → `UILanguage`), so the game language does not change and Russian UI stays Russian. English has no `dota_english` folder, so it falls back to an empty voice folder + `-language`.
2. **Backs up** the original `pak01_dir.vpk` to `pak01_dir.vpk.zrbak`.
3. Writes the generated `pak01_dir.vpk` into that folder.
4. **Packs the encoded video inside the VPK** at `123/123.webm`; the layout references it as `s2r://123/123.webm` (the known-good mod's setup).
5. Writes/updates the `-language <lang>` launch option.

The generated `pak01_dir.vpk` contains:

| Resource | Purpose |
| --- | --- |
| `123/123.webm` | Encoded looping background video (VP9/VP8), stored inside the VPK |
| `panorama/layout/dashboard_background_*.vxml_c` | Every background name uses the native `DOTADashboardBackgroundLastMatch` layout with `<MoviePanel src="s2r://123/123.webm" repeat="true" autoplay="onload">`; `monster_hoard_2026` has its own layout |
| `panorama/styles/dashboard_background_*.vcss_c` | Shared minimal style (hides old scene/map panels, full-screen movie on home page) plus the manager style |
| `panorama/layout/dashboard_page_home.vxml_c` | **Without events:** minimal home page (1613 bytes). **Cinema:** a different home layout (2091 bytes) plus `zaroga_mod/menu`, `friend_menu_home` and `dashboard_search_results` CSS that hide all home-page UI |
| `panorama/layout/events/monster_hunter/dashboard_background_monster_hunter.vxml_c` | Monster-hunter event hook |
| `sounds/music/*.vsnd_c` | Custom music for menu / game start / hero select / victory / defeat (best-effort format) |

"Back to clean Dota" restores the original language VPK from `.zrbak` and reverts any launch-option change.


---

## Repository layout

```
src/                     React frontend
  types/ipc.ts           IPC contracts (mirror of ipc_contracts.rs)
  types/scene.ts         Scene format schema
  lib/ipc.ts             typed invoke() wrappers + event listeners
  scenes/                Three.js live-scene engine (SubAgent 4)
  pages/ components/ store/ i18n/   UI (SubAgent 6)
src-tauri/
  src/ipc_contracts.rs   single source of truth for IPC payload types
  src/error.rs           AppError
  src/paths.rs           portable-mode filesystem layout
  src/steam_dota.rs      Steam/Dota detection + language-folder injection (SA1)
  src/source2/           VPK v2 writer + vxml_c/vcss_c/vsnd_c patching (SA2)
  src/media/             FFmpeg engine + loop finder + frame pipe (SA3)
  src/workshop.rs        Wallpaper Engine scanner (SA4)
  src/sharing.rs         .zrbg recipes (SA5)
  capabilities/          Tauri permissions (updater / process)
```

---

## Prerequisites (build machine)

- **Node.js 18+** and npm
- **Rust** (stable) — install via [rustup](https://rustup.rs)
- **MSVC Build Tools** (Visual Studio 2022 Build Tools with the "Desktop development with C++" workload) — required to compile the Rust/Win32 backend
- **WebView2 Runtime** (preinstalled on Windows 11, otherwise install the Evergreen runtime)
- **FFmpeg** — not required to build; the app discovers it in `PATH` or self-installs it via `winget install Gyan.FFmpeg` at runtime

---

## Development

```powershell
npm install
npm run tauri dev
```

## Production build (installer + portable)

```powershell
npm run tauri build
```

Produces:
- `src-tauri/target/release/ZaRoga.exe` (standalone binary)
- `src-tauri/target/release/bundle/nsis/*.exe` (installer)

> ⚠️ **Do not build the exe with a bare `cargo build --release`.**
> Tauri decides dev vs prod via the `custom-protocol` Cargo feature
> (see the `[features]` section in `src-tauri/Cargo.toml`). `tauri build`
> enables it automatically; a bare `cargo build --release` does **not**, so the
> resulting exe would try to load the frontend from `http://localhost:1420`
> (`ERR_CONNECTION_REFUSED`) instead of the embedded assets. To build directly
> with cargo, pass the feature explicitly:
> `cargo build --release --features custom-protocol`.

### Portable mode

Create a folder `ZaRoga-data` next to the exe; on launch the app detects it and redirects `backgrounds/settings/logs/temp` inside it. Ship the exe + that folder together for a fully portable build.

---

## Validated areas / known risks

- **VPK v2** header, tree, CRC32 and archive-MD5 section are **validated against real `pak01_dir.vpk` archives**.
- **Background assets** are the exact compiled layouts/styles from known-good Dota 2 background VPKs: every background name shares the native `DOTADashboardBackgroundLastMatch` + `<MoviePanel>` layout and a shared minimal style; the manager style, home page, monster-hoard and monster-hunter hooks are included.
- **The video is packed inside the VPK** at `123/123.webm` and referenced as `s2r://123/123.webm`; this avoids loose-file path/priority issues.
- **The background follows Dota's UI language.** It is installed into `dota_<UILanguage>` (from `boot.vcfg`); switching the UI language requires reinstalling (or adding multi-language injection).
- **`.vsnd_c` audio** remains best-effort: the real format is KV3 binary referencing external files.
- **Launch options** are written/updated to `-language <UILanguage>`; uninstall restores the previous value.
- **Dota updates** can change compiled Panorama formats. Layouts/styles are bundled (no runtime `resourcecompiler`).


## IPC contract

Every Tauri command and payload type is defined in `src-tauri/src/ipc_contracts.rs` and mirrored in `src/types/ipc.ts`. Keep them in sync; the frontend calls the backend only through `src/lib/ipc.ts`.
