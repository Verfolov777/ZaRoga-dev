//! ZaRoga — Dota 2 Custom Menu & Audio Studio.
//!
//! Thin Tauri command layer. All real logic lives in the modules below, each
//! owned by a dedicated sub-agent and compiled against `ipc_contracts`.

mod backgrounds;
mod error;
mod ipc_contracts;
mod media;
mod paths;
mod sharing;
mod source2;
mod steam_dota;
mod updater;
mod workshop;

use error::AppError;
use ipc_contracts::*;
use tauri::AppHandle;

// --- Steam / Dota bridge ---------------------------------------------------

#[tauri::command]
fn get_app_paths() -> Result<AppPaths, AppError> {
    paths::get_app_paths()
}

#[tauri::command]
fn detect_dota() -> Result<DotaInstallInfo, AppError> {
    steam_dota::detect_dota_install()
}

#[tauri::command]
fn get_process_state() -> ProcessState {
    steam_dota::process_state()
}

#[tauri::command]
fn get_language_state() -> Result<LanguageState, AppError> {
    steam_dota::get_language_state()
}

#[tauri::command]
fn install_background(app: AppHandle, req: InstallRequest) -> Result<InstallResult, AppError> {
    steam_dota::install_background(req, &app)
}

#[tauri::command]
fn uninstall_background(app: AppHandle) -> Result<(), AppError> {
    steam_dota::uninstall_background(&app)
}

// --- Media / FFmpeg --------------------------------------------------------

#[tauri::command]
fn check_ffmpeg() -> FfmpegStatus {
    media::check_ffmpeg()
}

#[tauri::command]
fn install_ffmpeg(app: AppHandle) -> Result<(), AppError> {
    media::install_ffmpeg(&app)
}

#[tauri::command]
fn probe_video(path: String) -> Result<VideoProbe, AppError> {
    media::probe_video(&path)
}

#[tauri::command]
fn find_best_loop(app: AppHandle, req: FindLoopRequest) -> Result<LoopResult, AppError> {
    media::find_best_loop(req, &app)
}

#[tauri::command]
fn encode_background(app: AppHandle, req: EncodeRequest) -> Result<(), AppError> {
    media::encode_background(req, &app)
}

#[tauri::command]
fn mix_audio(
    app: AppHandle,
    spec: AudioMixSpec,
    out_dir: String,
) -> Result<Vec<AudioEventFile>, AppError> {
    media::mix_audio_events(&spec, &out_dir, &app)
}

// --- Live scene frame pipe -------------------------------------------------

#[tauri::command]
fn start_frame_pipe(app: AppHandle, req: SceneRenderRequest) -> Result<String, AppError> {
    media::start_frame_pipe(req, &app)
}

#[tauri::command]
fn write_frames(pipe_id: String, data: Vec<u8>) -> Result<(), AppError> {
    media::write_frames(&pipe_id, data)
}

#[tauri::command]
fn finish_frame_pipe(pipe_id: String) -> Result<String, AppError> {
    media::finish_frame_pipe(&pipe_id)
}

// --- Source 2 VPK ----------------------------------------------------------

#[tauri::command]
fn build_vpk(app: AppHandle, req: BuildVpkRequest) -> Result<BuildVpkResult, AppError> {
    source2::build_vpk(req, &app)
}

// --- Background library ----------------------------------------------------

#[tauri::command]
fn list_backgrounds() -> Result<Vec<BackgroundItem>, AppError> {
    backgrounds::list_backgrounds()
}

#[tauri::command]
fn save_background(req: SaveBackgroundRequest) -> Result<BackgroundItem, AppError> {
    backgrounds::save_background(req)
}

#[tauri::command]
fn delete_background(id: String) -> Result<(), AppError> {
    backgrounds::delete_background(&id)
}

// --- Wallpaper Engine ------------------------------------------------------

#[tauri::command]
fn scan_workshop(app: AppHandle) -> Result<Vec<WorkshopItem>, AppError> {
    workshop::scan_workshop(&app)
}

#[tauri::command]
fn get_workshop_source(id: String) -> Result<WorkshopItem, AppError> {
    workshop::get_workshop_source(&id)
}

// --- Sharing ---------------------------------------------------------------

#[tauri::command]
fn export_recipe(recipe: Recipe, path: String) -> Result<(), AppError> {
    sharing::export_recipe(recipe, &path)
}

#[tauri::command]
fn import_recipe(path: String) -> Result<Recipe, AppError> {
    sharing::import_recipe(&path)
}

#[tauri::command]
fn resolve_recipe_source(recipe: Recipe) -> Result<String, AppError> {
    sharing::resolve_recipe_source(&recipe)
}

// --- Updater ---------------------------------------------------------------

#[tauri::command]
fn check_updates(app: AppHandle) -> Result<UpdateInfo, AppError> {
    updater::check_updates(&app)
}

// --- Native file dialogs ---------------------------------------------------

#[tauri::command]
fn pick_video_file() -> Option<String> {
    rfd::FileDialog::new()
        .add_filter("Video", &["mp4", "webm", "mkv", "mov", "avi"])
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
fn pick_audio_files() -> Vec<String> {
    rfd::FileDialog::new()
        .add_filter("Audio", &["mp3", "wav", "flac", "ogg", "m4a"])
        .pick_files()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[tauri::command]
fn pick_image_file() -> Option<String> {
    rfd::FileDialog::new()
        .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
fn pick_save_path(default_name: Option<String>) -> Option<String> {
    rfd::FileDialog::new()
        .set_file_name(default_name.unwrap_or_default())
        .add_filter("ZaRoga Recipe", &["zrbg", "json"])
        .save_file()
        .map(|p| p.to_string_lossy().into_owned())
}

// --- Entry point -----------------------------------------------------------

pub fn run() {
    let _ = paths::ensure_dirs();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_app_paths,
            detect_dota,
            get_process_state,
            get_language_state,
            install_background,
            uninstall_background,
            check_ffmpeg,
            install_ffmpeg,
            probe_video,
            find_best_loop,
            encode_background,
            mix_audio,
            start_frame_pipe,
            write_frames,
            finish_frame_pipe,
            build_vpk,
            list_backgrounds,
            save_background,
            delete_background,
            scan_workshop,
            get_workshop_source,
            export_recipe,
            import_recipe,
            resolve_recipe_source,
            check_updates,
            pick_video_file,
            pick_audio_files,
            pick_image_file,
            pick_save_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ZaRoga");
}
