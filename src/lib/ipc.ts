// Typed wrappers around Tauri `invoke` + `listen`. The rest of the frontend
// imports from here rather than calling `invoke` directly, so every backend
// call is type-checked against the contract.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppPaths,
  AudioEventFile,
  AudioMixSpec,
  BackgroundItem,
  BuildVpkRequest,
  BuildVpkResult,
  DotaInstallInfo,
  EncodeRequest,
  FfmpegStatus,
  FindLoopRequest,
  InstallRequest,
  InstallResult,
  LanguageState,
  LoopResult,
  ProcessState,
  ProgressEvent,
  Recipe,
  SaveBackgroundRequest,
  SceneRenderRequest,
  UiTheme,
  UpdateInfo,
  VideoProbe,
  WorkshopItem,
} from "../types/ipc";
import { PROGRESS_EVENT } from "../types/ipc";

// --- App -----------------------------------------------------------

export const getAppPaths = () => invoke<AppPaths>("get_app_paths");

// --- Steam / Dota ---------------------------------------------------

export const detectDota = () => invoke<DotaInstallInfo>("detect_dota");
export const getProcessState = () => invoke<ProcessState>("get_process_state");
export const getLanguageState = () => invoke<LanguageState>("get_language_state");
export const installBackground = (req: InstallRequest) =>
  invoke<InstallResult>("install_background", { req });
export const uninstallBackground = () => invoke<void>("uninstall_background");

// --- Media / FFmpeg ------------------------------------------------

export const checkFfmpeg = () => invoke<FfmpegStatus>("check_ffmpeg");
export const installFfmpeg = () => invoke<void>("install_ffmpeg");
export const probeVideo = (path: string) => invoke<VideoProbe>("probe_video", { path });
export const findBestLoop = (req: FindLoopRequest) =>
  invoke<LoopResult>("find_best_loop", { req });
export const encodeBackground = (req: EncodeRequest) =>
  invoke<void>("encode_background", { req });
export const mixAudio = (spec: AudioMixSpec, outDir: string) =>
  invoke<AudioEventFile[]>("mix_audio", { spec, outDir });

// --- Live scene frame pipe ----------------------------------------

export const startFramePipe = (req: SceneRenderRequest) =>
  invoke<string>("start_frame_pipe", { req });
export const writeFrames = (pipeId: string, data: Uint8Array) =>
  invoke<void>("write_frames", { pipeId, data });
export const finishFramePipe = (pipeId: string) =>
  invoke<string>("finish_frame_pipe", { pipeId });

// --- Source 2 VPK --------------------------------------------------

export const buildVpk = (req: BuildVpkRequest) =>
  invoke<BuildVpkResult>("build_vpk", { req });

// --- Background library ----------------------------------------------

export const listBackgrounds = () => invoke<BackgroundItem[]>("list_backgrounds");
export const saveBackground = (req: SaveBackgroundRequest) =>
  invoke<BackgroundItem>("save_background", { req });
export const deleteBackground = (id: string) => invoke<void>("delete_background", { id });

// --- Wallpaper Engine ----------------------------------------------

export const scanWorkshop = () => invoke<WorkshopItem[]>("scan_workshop");
export const getWorkshopSource = (id: string) =>
  invoke<WorkshopItem>("get_workshop_source", { id });

// --- Sharing -------------------------------------------------------

export const exportRecipe = (recipe: Recipe, path: string) =>
  invoke<void>("export_recipe", { recipe, path });
export const importRecipe = (path: string) => invoke<Recipe>("import_recipe", { path });
export const resolveRecipeSource = (recipe: Recipe) =>
  invoke<string>("resolve_recipe_source", { recipe });

// --- Updater -------------------------------------------------------

export const checkUpdates = () => invoke<UpdateInfo>("check_updates");

// --- Dialogs -------------------------------------------------------

export const pickVideoFile = () => invoke<string | null>("pick_video_file");
export const pickAudioFiles = () => invoke<string[]>("pick_audio_files");
export const pickImageFile = () => invoke<string | null>("pick_image_file");
export const pickSavePath = (defaultName?: string) =>
  invoke<string | null>("pick_save_path", { defaultName: defaultName ?? null });

// --- Progress events ------------------------------------------------

export function onProgress(handler: (e: ProgressEvent) => void): Promise<UnlistenFn> {
  return listen<ProgressEvent>(PROGRESS_EVENT, (event) => handler(event.payload));
}

// Re-export shared UI types for convenience elsewhere in the UI.
export type { UiTheme, AudioMixSpec };
