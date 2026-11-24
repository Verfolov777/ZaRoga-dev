//! Steam / Dota 2 bridge.
//!
//! Detects the Dota 2 install, watches for `dota2.exe` / `steam.exe`, and
//! implements the "language-folder" background-injection mechanic.
//!
//! # How the injection works
//!
//! Dota 2 ships its voice (audio) content in per-language folders under the
//! game dir: `game/dota_english` (base, never present as a real folder),
//! `game/dota_russian`, `game/dota_spanish`, etc. The folder Dota actually
//! loads is chosen from the *effective* game language:
//!
//!   * the Steam per-game language (stored in `localconfig.vdf` under the
//!     `apps/570` entry), or
//!   * a `-language <code>` launch option, which overrides it.
//!
//! The community trick exploited here: pick a voice folder the user has NOT
//! downloaded (so it is absent or empty), place our built `pak01_dir.vpk` into
//! it, then force `-language <that language>`. Because the folder contains no
//! real voice archives, Dota falls back to English voice while still mounting
//! our `pak01_dir.vpk`. This keeps the base install untouched and survives
//! game verification, unlike overwriting `game/dota/pak01_dir.vpk`.
//!
//! UI language vs voice language: Dota's *voice* language follows the Steam
//! per-game language (overridden by `-language`). The *UI* (text) language is a
//! separate in-game setting; we report it best-effort from the Steam per-game
//! language (and `-language`) since the Dota UI-language convar is not
//! reliably readable from disk. See [`get_language_state`].

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use tauri::Emitter;

use crate::error::{AppError, AppResult};
use crate::ipc_contracts::*;

/// Cached Dota-2 install info (the registry + VDF scan is only needed once).
static DOTA_CACHE: OnceLock<Mutex<Option<DotaInstallInfo>>> = OnceLock::new();

/// AppID for Dota 2.
const DOTA_APP_ID: u32 = 570;

/// Priority-ordered candidate voice folders. The folder suffix is also the
/// Steam/Dota language code used by the `-language` launch option (note the
/// odd-but-correct `koreana`, `schinese`, `tchinese`, `brazilian` codes).
/// `english` is intentionally absent: `dota_english` is not a real folder.
const VOICE_LANG_SUFFIXES: &[&str] = &[
    "russian",
    "spanish",
    "french",
    "german",
    "koreana",
    "schinese",
    "tchinese",
    "japanese",
    "brazilian",
    "italian",
    "polish",
    "portuguese",
    "turkish",
    "ukrainian",
    "czech",
    "thai",
    "romanian",
    "hungarian",
    "swedish",
    "danish",
    "dutch",
    "finnish",
    "norwegian",
    "greek",
    "bulgarian",
    "vietnamese",
    "latam",
];

/// Name of the state file persisted under the settings dir.
const STATE_FILE: &str = "steam_dota_state.json";

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Detect the Dota 2 installation.
///
/// Reads `HKCU\Software\Valve\Steam\SteamPath`, then scans
/// `<SteamPath>\steamapps\libraryfolders.vdf` for a library containing AppID
/// 570, falling back to the default `<SteamPath>\steamapps\common\dota 2 beta`.
/// Never errors: a missing install is reported via `DotaInstallInfo::found`.
pub fn detect_dota_install() -> AppResult<DotaInstallInfo> {
    let cache = DOTA_CACHE.get_or_init(|| Mutex::new(None));
    {
        let guard = cache.lock().unwrap();
        if let Some(info) = guard.as_ref() {
            return Ok(info.clone());
        }
    }
    let info = detect_dota_install_inner()?;
    *cache.lock().unwrap() = Some(info.clone());
    Ok(info)
}

fn detect_dota_install_inner() -> AppResult<DotaInstallInfo> {
    let steam_path = read_steam_path();

    let dota_path = steam_path.as_deref().and_then(|sp| {
        locate_dota_in_library_folders(sp).or_else(|| default_dota_path(sp))
    });

    let found = dota_path.is_some();
    let (dota_path, game_dir, content_dir) = match dota_path {
        Some(dp) => {
            let game = dp.join("game");
            let content = game.join("dota");
            (
                Some(dp.to_string_lossy().into_owned()),
                Some(game.to_string_lossy().into_owned()),
                Some(content.to_string_lossy().into_owned()),
            )
        }
        None => (None, None, None),
    };

    Ok(DotaInstallInfo {
        found,
        steam_path: steam_path.map(|p| p.to_string_lossy().into_owned()),
        dota_path,
        game_dir,
        content_dir,
        app_id: DOTA_APP_ID,
    })
}

/// Snapshot of whether `dota2.exe` and `steam.exe` are currently running.
pub fn process_state() -> ProcessState {
    let mut system = sysinfo::System::new();
    system.refresh_processes();

    let mut dota_running = false;
    let mut steam_running = false;
    for process in system.processes().values() {
        let name = process.name();
        if name.eq_ignore_ascii_case("dota2.exe") {
            dota_running = true;
        } else if name.eq_ignore_ascii_case("steam.exe") {
            steam_running = true;
        }
        if dota_running && steam_running {
            break;
        }
    }

    ProcessState {
        dota_running,
        steam_running,
    }
}

/// Current UI / audio language and custom-install status.
pub fn get_language_state() -> AppResult<LanguageState> {
    let info = detect_dota_install()?;

    let mut ui_language = String::from("english");
    let mut audio_language = String::from("english");

    if let Some(sp) = info.steam_path.as_deref() {
        if let Some(lc) = find_localconfig(Path::new(sp)) {
            if let Ok(raw) = std::fs::read_to_string(&lc) {
                let text = raw.trim_start_matches('\u{feff}');
                if let Some(ctx) = read_app570_context(text) {
                    if let Some(lang) = ctx.language {
                        ui_language = lang.clone();
                        audio_language = lang;
                    }
                    if let Some(opts) = ctx.launch_options.as_deref() {
                        if let Some(lang) = launch_options_language(opts) {
                            audio_language = lang;
                        }
                    }
                }
            }
        }
    }

    let state = load_state()?;
    let is_custom_installed = state.as_ref().map_or(false, |s| {
        s.installed
            && !s.target_dir.is_empty()
            && PathBuf::from(&s.target_dir).join("pak01_dir.vpk").is_file()
    });
    let target_lang_folder = if is_custom_installed {
        state.as_ref().map(|s| s.target_lang_folder.clone())
    } else {
        None
    };

    Ok(LanguageState {
        ui_language,
        audio_language,
        target_lang_folder,
        is_custom_installed,
    })
}

/// The language currently selected in Steam for Dota 2 (the `apps/570`
/// `language` value), ignoring any `-language` launch override. Used to install
/// the background into the folder the user actually plays in.
fn current_steam_language(info: &DotaInstallInfo) -> Option<String> {
    let sp = info.steam_path.as_deref()?;
    let lc = find_localconfig(Path::new(sp))?;
    let raw = std::fs::read_to_string(lc).ok()?;
    let text = raw.trim_start_matches('\u{feff}');
    read_app570_context(text).and_then(|c| c.language)
}

/// The language selected for Dota's **UI**, stored in
/// `game/dota/cfg/boot.vcfg` (`UILanguage`). This is the folder whose Panorama
/// resources (layout/style) Dota actually mounts.
fn current_ui_language(info: &DotaInstallInfo) -> Option<String> {
    let game_dir = info.game_dir.as_deref()?;
    let path = Path::new(game_dir).join("dota").join("cfg").join("boot.vcfg");
    let raw = std::fs::read_to_string(path).ok()?;
    for line in raw.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("\"UILanguage\"") else {
            continue;
        };
        let value = rest.trim().trim_matches('"').trim();
        if !value.is_empty() {
            return Some(value.to_lowercase());
        }
    }
    None
}

/// Path of the currently installed background VPK (from the persisted state),
/// or `None` when nothing is installed. Used to flag the active Library card.
pub fn installed_vpk_path() -> Option<String> {
    let state = load_state().ok().flatten()?;
    let p = state.vpk_path.trim();
    if p.is_empty() {
        None
    } else {
        Some(p.to_string())
    }
}

/// Install a built background into a Dota 2 language folder.
///
/// Copies `req.vpk_path` into `game/dota_<lang>/pak01_dir.vpk` and, when
/// possible, sets Dota's Steam launch option `-language <lang>` so the folder
/// is loaded. Refuses to run while Dota 2 is open.
pub fn install_background(req: InstallRequest, app: &tauri::AppHandle) -> AppResult<InstallResult> {
    if process_state().dota_running {
        return Err(AppError::DotaRunning);
    }
    emit_progress(app, "prepare", 5.0, "Checking Dota 2 installation…");

    let info = detect_dota_install()?;
    if !info.found {
        return Err(AppError::DotaNotFound);
    }
    let game_dir = PathBuf::from(
        info.game_dir
            .as_deref()
            .ok_or(AppError::DotaNotFound)?,
    );
    if !game_dir.is_dir() {
        return Err(AppError::DotaNotFound);
    }

    let vpk_src = PathBuf::from(&req.vpk_path);
    if !vpk_src.is_file() {
        return Err(AppError::Invalid(format!(
            "Built VPK not found at {}",
            req.vpk_path
        )));
    }

    // Use the folder of Dota's **UI language** (`boot.vcfg` UILanguage).
    // This is the proven method: a standalone VPK replaces that folder's
    // `pak01_dir.vpk` (backed up first) and the UI loads it without changing
    // the game language. The previous picker chose an empty voice folder and
    // forced `-language`, which tied the background to Spanish.
    let preferred = req
        .target_lang
        .as_deref()
        .map(str::to_string)
        .or_else(|| current_ui_language(&info))
        .or_else(|| current_steam_language(&info));
    let preferred_non_english = preferred
        .as_deref()
        .filter(|l| !l.trim().is_empty() && !l.eq_ignore_ascii_case("english"));

    let state = load_state()?;
    let existing = state.as_ref().map(|s| s.target_lang_folder.as_str());
    let (folder_name, lang_code) =
        pick_target_lang(&game_dir, preferred_non_english, existing)
            .or_else(|| pick_target_lang(&game_dir, None, existing))
            .ok_or(AppError::NoLanguageFolder)?;

    // When Dota's UI language is known and non-English, its folder is loaded
    // directly and no launch-option change is needed. English/unknown falls
    // back to the old "empty voice folder + -language" method.
    let using_ui_folder = preferred_non_english
        .map(|l| folder_name.eq_ignore_ascii_case(&format!("dota_{l}")))
        .unwrap_or(false);

    // Restore any previous install first (ours or a manual `pakNN` leftover),
    // so a later `pak02_dir.vpk` can never override the mode we install.
    if state.as_ref().map(|s| s.installed).unwrap_or(false) {
        uninstall_background(app)?;
    }

    let primary_dir = game_dir.join(&folder_name);
    emit_progress(app, "copy", 30.0, "Copying VPK into the UI language folder…");
    std::fs::create_dir_all(&primary_dir)?;

    let target_vpk = primary_dir.join("pak01_dir.vpk");
    let mut vpk_backup: Option<String> = None;
    let mut vpk_existed = false;
    if target_vpk.is_file() {
        vpk_existed = true;
        let bak = PathBuf::from(format!("{}.zrbak", target_vpk.display()));
        if !bak.is_file() {
            std::fs::copy(&target_vpk, &bak)?;
        }
        vpk_backup = Some(bak.to_string_lossy().into_owned());
    }

    // Dota loads pak01, pak02, ... in order, so a leftover pak02 overrides our
    // pak01. Move every extra pakNN_dir.vpk aside (with a unique backup) while
    // the background is installed.
    let mut extra_vpk_backups: Vec<ExtraVpkBackup> = Vec::new();
    let entries: Vec<_> = std::fs::read_dir(&primary_dir)
        .map(|rd| rd.flatten().collect())
        .unwrap_or_default();
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_extra_pak_dir_name(&name) {
            continue;
        }
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let mut bak = PathBuf::from(format!("{}.zrbak", path.display()));
        let mut n = 2;
        while bak.exists() {
            bak = PathBuf::from(format!("{}.zrbak{n}", path.display()));
            n += 1;
        }
        std::fs::rename(&path, &bak)?;
        extra_vpk_backups.push(ExtraVpkBackup {
            file: name,
            backup: bak.to_string_lossy().into_owned(),
        });
    }
    std::fs::copy(&vpk_src, &target_vpk)?;

    let primary = InstalledTarget {
        folder: folder_name.clone(),
        target_dir: primary_dir.to_string_lossy().into_owned(),
        vpk_backup: vpk_backup.clone(),
        vpk_existed,
        extra_vpk_backups,
    };
    let targets = vec![primary.clone()];
    let primary_folder = folder_name.clone();
    let primary_code = lang_code.clone();

    // The encoded video is packed inside the VPK at `123/123.webm` by
    // `build_vpk`; new installs do not write a loose video.
    let mut warning: Option<String> = None;
    let loose_video_backup: Option<String> = None;
    let loose_video_written = false;

    let (language_changed, original_launch_options, localconfig_path) =
        match apply_language(&lang_code, &info) {
            Ok(LangEditOutcome::Changed { path, original }) => (
                true,
                original,
                Some(path.to_string_lossy().into_owned()),
            ),
            Ok(LangEditOutcome::NotNeeded) => (false, None, None),
            Ok(LangEditOutcome::Unavailable(reason)) => {
                let msg = format!(
                    "Background files were installed into {folder_name}, but the -language {lang_code} launch option could not be set ({reason}). If the background does not appear, set Dota's launch language manually."
                );
                if warning.is_none() {
                    warning = Some(msg);
                }
                (false, None, None)
            }
            Err(e) => {
                let msg = format!(
                    "Background files were installed into {folder_name}, but the -language {lang_code} launch option could not be set ({e}). If the background does not appear, set Dota's launch language manually."
                );
                if warning.is_none() {
                    warning = Some(msg);
                }
                (false, None, None)
            }
        };
    if !using_ui_folder && warning.is_none() {
        warning = Some(format!(
            "Dota's UI language is English or unknown; the background was installed into {folder_name} and -language {lang_code} was set. Set Dota's UI language to your preferred one and reinstall to keep it."
        ));
    }

    append_install_log(&[
        format!("version {}", env!("CARGO_PKG_VERSION")),
        format!("game_dir {}", game_dir.display()),
        format!("preferred_language {preferred:?}"),
        format!("target_folder {folder_name}"),
        format!("target_lang {lang_code}"),
        format!("using_ui_folder {using_ui_folder}"),
        format!("steam_running {}", process_state().steam_running),
        format!("vpk_existed {vpk_existed}"),
        format!("vpk_backup {:?}", primary.vpk_backup),
        format!("language_changed {language_changed}"),
        format!("language_original {:?}", original_launch_options),
        format!("video_in_vpk true"),
        format!("warning {:?}", warning),
    ]);

    emit_progress(app, "config", 80.0, "Saving installation state…");
    save_state(&SteamDotaState {
        installed: true,
        language_changed,
        target_lang_folder: primary_folder.clone(),
        target_lang: primary_code,
        target_dir: primary_dir.to_string_lossy().into_owned(),
        vpk_path: req.vpk_path.clone(),
        original_launch_options,
        localconfig_path,
        loose_video_backup,
        loose_video_written,
        vpk_backup: primary.vpk_backup.clone(),
        vpk_existed: primary.vpk_existed,
        targets,
    })?;

    emit_progress(app, "done", 100.0, "Background installed.");
    Ok(InstallResult {
        installed: true,
        target_dir: primary_dir.to_string_lossy().into_owned(),
        vpk_path: req.vpk_path,
        language_changed,
        warning,
    })
}

/// Remove the injected background and restore Dota 2's launch options.
pub fn uninstall_background(app: &tauri::AppHandle) -> AppResult<()> {
    if process_state().dota_running {
        return Err(AppError::DotaRunning);
    }
    emit_progress(app, "prepare", 10.0, "Checking for an installed background…");

    let state = match load_state()? {
        Some(s) if s.installed => s,
        _ => {
            emit_progress(app, "done", 100.0, "No ZaRoga background is installed.");
            return Ok(());
        }
    };

    emit_progress(app, "copy", 40.0, "Restoring the original language VPKs…");
    if state.targets.is_empty() {
        // Legacy single-target state.
        let legacy = InstalledTarget {
            folder: state.target_lang_folder.clone(),
            target_dir: state.target_dir.clone(),
            vpk_backup: state.vpk_backup.clone(),
            vpk_existed: state.vpk_existed,
            extra_vpk_backups: Vec::new(),
        };
        restore_installed_target(&legacy);
    } else {
        for target in &state.targets {
            restore_installed_target(target);
        }
    }

    // --- Restore the loose background video ------------------------------
    if state.loose_video_written {
        if let Ok(info) = detect_dota_install() {
            if let Some(game_dir) = info.game_dir.as_deref() {
                let loose_target = PathBuf::from(game_dir).join(crate::source2::LOOSE_VIDEO_REL_PATH);
                match state.loose_video_backup.as_deref() {
                    Some(bak) if Path::new(bak).is_file() => {
                        let _ = std::fs::copy(bak, &loose_target);
                        let _ = std::fs::remove_file(bak);
                    }
                    _ => {
                        let _ = std::fs::remove_file(&loose_target);
                    }
                }
            }
        }
    }

    if state.language_changed {
        emit_progress(app, "config", 75.0, "Restoring the Steam launch options…");
        restore_language(&state);
    }

    clear_state()?;
    emit_progress(app, "done", 100.0, "Background removed and Dota 2 restored.");
    Ok(())
}

fn is_extra_pak_dir_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if !lower.starts_with("pak") || !lower.ends_with("_dir.vpk") {
        return false;
    }
    let mid = &lower[3..lower.len() - 8];
    !mid.is_empty() && mid.chars().all(|c| c.is_ascii_digit()) && mid != "01"
}

fn restore_installed_target(target: &InstalledTarget) {
    let target_dir = PathBuf::from(&target.target_dir);
    let injected = target_dir.join("pak01_dir.vpk");
    match target.vpk_backup.as_deref() {
        Some(bak) if Path::new(bak).is_file() => {
            let _ = std::fs::copy(bak, &injected);
            let _ = std::fs::remove_file(bak);
        }
        None if !target.vpk_existed => {
            // We created this language folder ourselves; nothing to restore.
            let _ = std::fs::remove_file(&injected);
        }
        _ => {
            // No usable backup: leave the file alone rather than risk deleting
            // Valve's original archive.
        }
    }
    for extra in &target.extra_vpk_backups {
        let src = PathBuf::from(&extra.backup);
        if src.is_file() {
            let _ = std::fs::copy(&src, target_dir.join(&extra.file));
            let _ = std::fs::remove_file(&src);
        }
    }
    if target_dir.is_dir()
        && std::fs::read_dir(&target_dir)
            .map(|mut rd| rd.next().is_none())
            .unwrap_or(false)
    {
        let _ = std::fs::remove_dir(&target_dir);
    }
}

// ---------------------------------------------------------------------------
// Steam install discovery
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn read_steam_path() -> Option<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let steam = hkcu.open_subkey("Software\\Valve\\Steam").ok()?;
    let path: String = steam.get_value("SteamPath").ok()?;
    Some(PathBuf::from(path))
}

#[cfg(target_os = "linux")]
fn read_steam_path() -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    [
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".steam/root"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ]
    .into_iter()
    .find(|path| path.is_dir())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn read_steam_path() -> Option<PathBuf> {
    None
}

fn default_dota_path(steam_path: &Path) -> Option<PathBuf> {
    let p = steam_path
        .join("steamapps")
        .join("common")
        .join("dota 2 beta");
    p.is_dir().then_some(p)
}

/// Find a library folder (from `libraryfolders.vdf`) that contains Dota 2.
fn locate_dota_in_library_folders(steam_path: &Path) -> Option<PathBuf> {
    let vdf = steam_path.join("steamapps").join("libraryfolders.vdf");
    let raw = std::fs::read_to_string(&vdf).ok()?;
    let text = raw.trim_start_matches('\u{feff}');
    let root = parse_vdf(text).ok()?;
    let folders = find_obj(obj(&root)?, "libraryfolders")?;

    let mut fallback: Option<PathBuf> = None;
    for entry in folders {
        let folder_obj = match obj(&entry.value) {
            Some(o) => o,
            None => continue,
        };
        let path = match find_str(folder_obj, "path") {
            Some(p) => p,
            None => continue,
        };
        let dota = PathBuf::from(path)
            .join("steamapps")
            .join("common")
            .join("dota 2 beta");
        if !dota.is_dir() {
            continue;
        }
        let has_570 = find_obj(folder_obj, "apps")
            .map(|apps| apps.iter().any(|a| a.key == "570"))
            .unwrap_or(false);
        if has_570 {
            return Some(dota);
        }
        if fallback.is_none() {
            fallback = Some(dota);
        }
    }
    fallback
}

// ---------------------------------------------------------------------------
// localconfig.vdf access
// ---------------------------------------------------------------------------

/// Locate the most relevant `localconfig.vdf`. There may be multiple
/// `userdata/<id>` folders; prefer one whose config actually contains a `570`
/// app entry, otherwise the most recently modified.
#[cfg(windows)]
fn steam_active_user_id() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let steam = hkcu.open_subkey("Software\\Valve\\Steam").ok()?;
    let id: u32 = steam.get_value("ActiveUser").ok()?;
    if id == 0 {
        None
    } else {
        Some(id.to_string())
    }
}

#[cfg(not(windows))]
fn steam_active_user_id() -> Option<String> {
    // There is no Linux registry equivalent. Returning None deliberately selects
    // the existing userdata scan below, which finds a config containing app 570.
    None
}

fn find_localconfig(steam_path: &Path) -> Option<PathBuf> {
    let userdata = steam_path.join("userdata");

    // Prefer the account Steam is currently logged in as. This matters on
    // shared PCs where several userdata folders contain a Dota entry.
    if let Some(id) = steam_active_user_id() {
        let active = userdata.join(id).join("config").join("localconfig.vdf");
        if active.is_file() {
            return Some(active);
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(rd) = std::fs::read_dir(&userdata) {
        for entry in rd.flatten() {
            let config = entry.path().join("config").join("localconfig.vdf");
            if config.is_file() {
                candidates.push(config);
            }
        }
    }
    if candidates.is_empty() {
        return None;
    }

    for c in &candidates {
        if let Ok(raw) = std::fs::read_to_string(c) {
            if read_app570_context(raw.trim_start_matches('\u{feff}')).is_some() {
                return Some(c.clone());
            }
        }
    }

    candidates.sort_by_key(|c| std::fs::metadata(c).and_then(|m| m.modified()).ok());
    candidates.into_iter().last()
}

/// Snapshot of the Dota 2 (`570`) app entry in a `localconfig.vdf`.
struct App570Context {
    /// Value of the `LaunchOptions` key, if present.
    launch_options: Option<String>,
    /// Steam per-game language (`language`, possibly under `UserConfig`).
    language: Option<String>,
    /// Byte span of the `LaunchOptions` value token (quotes included).
    launch_options_span: Option<(usize, usize)>,
    /// Byte span of the `570` block's `{ ... }`.
    block_span: Option<(usize, usize)>,
}

fn read_app570_context(text: &str) -> Option<App570Context> {
    let root = parse_vdf(text).ok()?;
    let store = find_obj(obj(&root)?, "UserLocalConfigStore")?;
    let software = find_obj(store, "Software")?;
    let valve = find_obj(software, "Valve")?;
    let steam = find_obj(valve, "Steam")?;
    let apps = find_obj(steam, "apps")?;
    let app570_entry = find_entry(apps, "570")?;
    let app570 = obj(&app570_entry.value)?;

    let launch_options = find_str(app570, "LaunchOptions").map(str::to_string);
    let launch_options_span = match find_entry(app570, "LaunchOptions").map(|e| &e.value) {
        Some(Vdf::Str(_, span)) => *span,
        _ => None,
    };
    let language = find_str(app570, "language")
        .map(str::to_string)
        .or_else(|| {
            find_obj(app570, "UserConfig")
                .and_then(|uc| find_str(uc, "language"))
                .map(str::to_string)
        });
    let block_span = match &app570_entry.value {
        Vdf::Obj(_, span) => *span,
        _ => None,
    };

    Some(App570Context {
        launch_options,
        language,
        launch_options_span,
        block_span,
    })
}

// ---------------------------------------------------------------------------
// Language editing
// ---------------------------------------------------------------------------

enum LangEditOutcome {
    /// The effective language already matched the target; nothing written.
    NotNeeded,
    /// Launch options were rewritten.
    Changed {
        path: PathBuf,
        /// The previous `LaunchOptions` value (or `None` if there was no key).
        original: Option<String>,
    },
    /// Could not locate a config to edit; the caller should warn the user.
    Unavailable(String),
}

/// Set Dota's effective language to `target` by editing `LaunchOptions`.
#[allow(dead_code)]
fn apply_language(target: &str, info: &DotaInstallInfo) -> AppResult<LangEditOutcome> {
    let steam_path = match info.steam_path.as_deref() {
        Some(p) => Path::new(p),
        None => {
            return Ok(LangEditOutcome::Unavailable(
                "Steam install path not found".to_string(),
            ))
        }
    };
    let lc = match find_localconfig(steam_path) {
        Some(p) => p,
        None => {
            return Ok(LangEditOutcome::Unavailable(
                "localconfig.vdf not found".to_string(),
            ))
        }
    };

    let raw = std::fs::read_to_string(&lc)?;
    let text = raw.trim_start_matches('\u{feff}');
    let ctx = match read_app570_context(text) {
        Some(c) => c,
        None => {
            return Ok(LangEditOutcome::Unavailable(
                "Dota 2 (570) entry not found in localconfig.vdf".to_string(),
            ))
        }
    };

    // If the effective language is already the target, there is nothing to do.
    let current_launch_lang = ctx.launch_options.as_deref().and_then(launch_options_language);
    let already_target = match current_launch_lang {
        Some(l) => l.eq_ignore_ascii_case(target),
        None => ctx
            .language
            .as_deref()
            .map(|l| l.eq_ignore_ascii_case(target))
            .unwrap_or(false),
    };
    if already_target {
        return Ok(LangEditOutcome::NotNeeded);
    }

    let original = ctx.launch_options.clone();
    let current = ctx.launch_options.as_deref().unwrap_or("");
    let new_value = set_language(&launch_options_remove_language(current), target);
    let new_text = edit_launch_options(text, &ctx, &new_value)?;

    // Always back up before writing.
    let bak = PathBuf::from(format!("{}.bak", lc.display()));
    std::fs::write(&bak, raw.as_bytes())?;
    std::fs::write(&lc, new_text)?;

    Ok(LangEditOutcome::Changed { path: lc, original })
}

/// Restore launch options recorded in a previous install.
fn restore_language(state: &SteamDotaState) {
    let Some(path) = state.localconfig_path.as_deref() else {
        return;
    };
    let lc = PathBuf::from(path);
    let Ok(raw) = std::fs::read_to_string(&lc) else {
        return;
    };
    let text = raw.trim_start_matches('\u{feff}');
    let Some(ctx) = read_app570_context(text) else {
        return;
    };

    // Restore exactly what was there before the install. `None` (no key
    // before) is restored to an empty launch-options string, which Steam
    // treats identically to "no launch options".
    let restore_value = state.original_launch_options.clone().unwrap_or_default();
    let Ok(new_text) = edit_launch_options(text, &ctx, &restore_value) else {
        return;
    };

    let bak = PathBuf::from(format!("{}.bak", lc.display()));
    let _ = std::fs::write(&bak, raw.as_bytes());
    let _ = std::fs::write(&lc, new_text);
}

/// Rewrite the `LaunchOptions` value to `new_value`, replacing an existing
/// value in place or inserting a fresh key inside the `570` block.
fn edit_launch_options(text: &str, ctx: &App570Context, new_value: &str) -> AppResult<String> {
    let quoted = format!("\"{}\"", vdf_escape(new_value));

    if let Some((s, e)) = ctx.launch_options_span {
        if s < e && e <= text.len() && text.is_char_boundary(s) && text.is_char_boundary(e) {
            let mut out = String::with_capacity(text.len() + quoted.len());
            out.push_str(&text[..s]);
            out.push_str(&quoted);
            out.push_str(&text[e..]);
            return Ok(out);
        }
    }

    if let Some((s, _e)) = ctx.block_span {
        let insert_at = s + 1; // just after the opening brace
        if insert_at <= text.len() && text.is_char_boundary(insert_at) {
            let mut out = String::with_capacity(text.len() + quoted.len() + 32);
            out.push_str(&text[..insert_at]);
            out.push_str(&format!("\n\t\t\t\t\t\t\"LaunchOptions\"\t\t{}\n", quoted));
            out.push_str(&text[insert_at..]);
            return Ok(out);
        }
    }

    Err(AppError::Invalid(
        "Could not locate the Dota 2 (570) LaunchOptions entry in localconfig.vdf".to_string(),
    ))
}

fn launch_options_language(opts: &str) -> Option<String> {
    let tokens: Vec<&str> = opts.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        if *tok == "-language" {
            if let Some(v) = tokens.get(i + 1) {
                return Some((*v).to_string());
            }
        } else if let Some(rest) = tok.strip_prefix("-language=") {
            if !rest.is_empty() {
                return Some(rest.to_string());
            }
        }
    }
    None
}

/// Remove any `-language` flag (space- or `=`-separated) from a launch-options
/// string, preserving every other option.
fn launch_options_remove_language(opts: &str) -> String {
    let tokens: Vec<&str> = opts.split_whitespace().collect();
    let mut out: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i];
        if t == "-language" {
            i += 1;
            if i < tokens.len() {
                i += 1; // skip the value
            }
        } else if t.starts_with("-language=") {
            i += 1;
        } else {
            out.push(t);
            i += 1;
        }
    }
    out.join(" ")
}

fn set_language(opts_without_lang: &str, lang: &str) -> String {
    let trimmed = opts_without_lang.trim();
    if trimmed.is_empty() {
        format!("-language {lang}")
    } else {
        format!("{trimmed} -language {lang}")
    }
}

// ---------------------------------------------------------------------------
// Target folder selection
// ---------------------------------------------------------------------------

/// Choose `(folder_name, lang_code)` for injection.
#[allow(dead_code)]
fn pick_target_lang(
    game_dir: &Path,
    forced: Option<&str>,
    existing_folder: Option<&str>,
) -> Option<(String, String)> {
    if let Some(f) = forced {
        let code = f.strip_prefix("dota_").unwrap_or(f);
        if code.trim().is_empty() || code.eq_ignore_ascii_case("english") {
            return None;
        }
        return Some((format!("dota_{code}"), code.to_string()));
    }

    // Reuse the previously injected folder if it is still just our vpk.
    if let Some(existing) = existing_folder {
        let code = existing.strip_prefix("dota_").unwrap_or(existing);
        if !code.eq_ignore_ascii_case("english") && reusable_folder(&game_dir.join(existing)) {
            return Some((existing.to_string(), code.to_string()));
        }
    }

    for code in VOICE_LANG_SUFFIXES {
        let folder = format!("dota_{code}");
        if usable_empty_folder(&game_dir.join(&folder)) {
            return Some((folder, code.to_string()));
        }
    }
    None
}

/// A folder is usable for a fresh injection only if it is absent or empty
/// (strictly empty — a single `pak01_dir.vpk` here would be real voice audio).
fn usable_empty_folder(path: &Path) -> bool {
    if !path.exists() {
        return true;
    }
    if !path.is_dir() {
        return false;
    }
    std::fs::read_dir(path)
        .map(|mut rd| rd.next().is_none())
        .unwrap_or(false)
}

/// A folder may be reused only if absent, empty, or holding nothing but our own
/// injected `pak01_dir.vpk` (so we never clobber a downloaded language).
fn reusable_folder(path: &Path) -> bool {
    if !path.exists() {
        return true;
    }
    if !path.is_dir() {
        return false;
    }
    let entries: Vec<_> = match std::fs::read_dir(path) {
        Ok(rd) => rd.flatten().collect(),
        Err(_) => return false,
    };
    if entries.is_empty() {
        return true;
    }
    entries.len() == 1
        && entries[0].file_name().to_string_lossy().as_ref() == "pak01_dir.vpk"
}

// ---------------------------------------------------------------------------
// Minimal VDF parser (no external crate)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum Vdf {
    /// Quoted string value; the span covers the quoted token (quotes included).
    Str(String, Option<(usize, usize)>),
    /// `{ ... }` block; the span covers the braces.
    Obj(Vec<VdfEntry>, Option<(usize, usize)>),
}

#[derive(Debug, Clone)]
struct VdfEntry {
    key: String,
    value: Vdf,
}

fn obj(v: &Vdf) -> Option<&[VdfEntry]> {
    match v {
        Vdf::Obj(entries, _) => Some(entries.as_slice()),
        _ => None,
    }
}

fn find_entry<'a>(entries: &'a [VdfEntry], key: &str) -> Option<&'a VdfEntry> {
    entries.iter().find(|e| e.key == key)
}

fn find<'a>(entries: &'a [VdfEntry], key: &str) -> Option<&'a Vdf> {
    find_entry(entries, key).map(|e| &e.value)
}

fn find_str<'a>(entries: &'a [VdfEntry], key: &str) -> Option<&'a str> {
    match find(entries, key) {
        Some(Vdf::Str(s, _)) => Some(s.as_str()),
        _ => None,
    }
}

fn find_obj<'a>(entries: &'a [VdfEntry], key: &str) -> Option<&'a [VdfEntry]> {
    match find(entries, key) {
        Some(Vdf::Obj(es, _)) => Some(es.as_slice()),
        _ => None,
    }
}

struct VdfCursor<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> VdfCursor<'a> {
    fn new(src: &'a str) -> Self {
        VdfCursor { src, pos: 0 }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn starts_with(&self, s: &str) -> bool {
        self.src[self.pos..].starts_with(s)
    }

    /// Skip whitespace and `//` / `/* */` comments.
    fn skip_ws(&mut self) {
        loop {
            while matches!(self.peek(), Some(c) if c.is_whitespace()) {
                self.bump();
            }
            if self.starts_with("//") {
                while let Some(c) = self.peek() {
                    if c == '\n' {
                        break;
                    }
                    self.bump();
                }
            } else if self.starts_with("/*") {
                self.bump();
                self.bump();
                while !self.starts_with("*/") && self.peek().is_some() {
                    self.bump();
                }
                if self.starts_with("*/") {
                    self.bump();
                    self.bump();
                }
            } else {
                break;
            }
        }
    }

    /// Parse a double-quoted string, handling `\"`, `\\`, `\n`, `\r`, `\t`.
    /// Returns `(value, start, end)` where `start..end` is the quoted token
    /// including both quotes.
    fn parse_string(&mut self) -> Result<(String, usize, usize), String> {
        let start = self.pos;
        if self.peek() != Some('"') {
            return Err("expected '\"'".to_string());
        }
        self.bump(); // opening quote
        let mut out = String::new();
        loop {
            match self.bump() {
                Some('"') => break,
                Some('\\') => match self.bump() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some(c) => {
                        out.push('\\');
                        out.push(c);
                    }
                    None => return Err("unterminated escape sequence".to_string()),
                },
                Some(c) => out.push(c),
                None => return Err("unterminated string".to_string()),
            }
        }
        let end = self.pos;
        Ok((out, start, end))
    }

    fn parse_value(&mut self) -> Result<Vdf, String> {
        self.skip_ws();
        match self.peek() {
            Some('"') => {
                let (s, start, end) = self.parse_string()?;
                Ok(Vdf::Str(s, Some((start, end))))
            }
            Some('{') => {
                let start = self.pos;
                self.bump();
                let entries = self.parse_entries()?;
                let end = self.pos;
                Ok(Vdf::Obj(entries, Some((start, end))))
            }
            _ => Err("expected string or '{' in VDF".to_string()),
        }
    }

    fn parse_entries(&mut self) -> Result<Vec<VdfEntry>, String> {
        let mut entries = Vec::new();
        loop {
            self.skip_ws();
            match self.peek() {
                None => return Err("unexpected end of file inside '{...}'".to_string()),
                Some('}') => {
                    self.bump();
                    return Ok(entries);
                }
                Some('"') => {
                    let (key, ..) = self.parse_string()?;
                    let value = self.parse_value()?;
                    entries.push(VdfEntry { key, value });
                }
                Some(_) => return Err("unexpected token inside '{...}'".to_string()),
            }
        }
    }
}

/// Parse a whole VDF document into a single object of top-level entries.
fn parse_vdf(src: &str) -> Result<Vdf, String> {
    let mut c = VdfCursor::new(src);
    let mut entries = Vec::new();
    loop {
        c.skip_ws();
        match c.peek() {
            None => break,
            Some('{') => {
                // Bare object at the root (unusual) — splice its entries in.
                c.bump();
                let mut inner = c.parse_entries()?;
                entries.append(&mut inner);
            }
            Some('"') => {
                let (key, ..) = c.parse_string()?;
                let value = c.parse_value()?;
                entries.push(VdfEntry { key, value });
            }
            Some(_) => return Err("unexpected token at document root".to_string()),
        }
    }
    Ok(Vdf::Obj(entries, None))
}

fn vdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// State file
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExtraVpkBackup {
    #[serde(default)]
    file: String,
    #[serde(default)]
    backup: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct InstalledTarget {
    #[serde(default)]
    folder: String,
    #[serde(default)]
    target_dir: String,
    #[serde(default)]
    vpk_backup: Option<String>,
    #[serde(default)]
    vpk_existed: bool,
    /// Extra `pakNN_dir.vpk` files moved aside while installed.
    #[serde(default)]
    extra_vpk_backups: Vec<ExtraVpkBackup>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SteamDotaState {
    #[serde(default)]
    installed: bool,
    #[serde(default)]
    language_changed: bool,
    #[serde(default)]
    target_lang_folder: String,
    #[serde(default)]
    target_lang: String,
    #[serde(default)]
    target_dir: String,
    #[serde(default)]
    vpk_path: String,
    #[serde(default)]
    original_launch_options: Option<String>,
    #[serde(default)]
    localconfig_path: Option<String>,
    /// Backup path of the original loose background video (if we overwrote one).
    #[serde(default)]
    loose_video_backup: Option<String>,
    /// Whether we wrote a loose background video (to restore/remove on uninstall).
    #[serde(default)]
    loose_video_written: bool,
    /// Backup of the original language VPK (`dota_<lang>/pak01_dir.vpk`), if it
    /// existed before we injected ours (legacy single-target field).
    #[serde(default)]
    vpk_backup: Option<String>,
    /// Whether the target language folder already had a stock `pak01_dir.vpk`.
    #[serde(default)]
    vpk_existed: bool,
    /// All language folders we merged the background into (new multi-language
    /// install). Empty for legacy single-target state.
    #[serde(default)]
    targets: Vec<InstalledTarget>,
}

fn state_path() -> AppResult<PathBuf> {
    let paths = crate::paths::get_app_paths()?;
    Ok(PathBuf::from(&paths.settings_dir).join(STATE_FILE))
}

fn load_state() -> AppResult<Option<SteamDotaState>> {
    let p = state_path()?;
    if !p.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&p)?;
    match serde_json::from_str::<SteamDotaState>(&text) {
        Ok(s) => Ok(Some(s)),
        // A corrupt state file is treated as "nothing installed".
        Err(_) => Ok(None),
    }
}

fn save_state(state: &SteamDotaState) -> AppResult<()> {
    let p = state_path()?;
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&p, serde_json::to_string_pretty(state)?)?;
    Ok(())
}

fn clear_state() -> AppResult<()> {
    let p = state_path()?;
    if p.is_file() {
        std::fs::remove_file(&p)?;
    }
    Ok(())
}

/// Append diagnostics for the last install to
/// `%LOCALAPPDATA%\ZaRogaData\install.log`. Kept intentionally small and
/// path-only (no game content), so users can attach it to a bug report.
fn append_install_log(lines: &[String]) {
    let Ok(paths) = crate::paths::get_app_paths() else {
        return;
    };
    let dir = PathBuf::from(&paths.logs_dir);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("install.log");
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut text = format!("=== {ts} ===\n");
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = file.write_all(text.as_bytes());
    }
}

// ---------------------------------------------------------------------------
// Progress
// ---------------------------------------------------------------------------

fn emit_progress(app: &tauri::AppHandle, stage: &str, percent: f64, message: &str) {
    let _ = app.emit(
        crate::ipc_contracts::EVT_PROGRESS,
        ProgressEvent {
            task_id: "install".to_string(),
            stage: stage.to_string(),
            percent,
            message: message.to_string(),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_pak_names() {
        assert!(!is_extra_pak_dir_name("pak01_dir.vpk"));
        assert!(is_extra_pak_dir_name("pak02_dir.vpk"));
        assert!(is_extra_pak_dir_name("PAK10_DIR.VPK"));
        assert!(!is_extra_pak_dir_name("pak02_dir.vpk.zrbak"));
        assert!(!is_extra_pak_dir_name("dota_addons"));
    }
}
