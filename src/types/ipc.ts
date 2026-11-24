// Mirror of `src-tauri/src/ipc_contracts.rs`. Keep in sync manually.
// Field names are snake_case (serde defaults); enums use snake_case values.

export interface AppPaths {
  portable: boolean;
  backgrounds_dir: string;
  settings_dir: string;
  logs_dir: string;
  temp_dir: string;
  projects_dir: string;
}

export interface DotaInstallInfo {
  found: boolean;
  steam_path: string | null;
  dota_path: string | null;
  game_dir: string | null;
  content_dir: string | null;
  app_id: number;
}

export interface LanguageState {
  ui_language: string;
  audio_language: string;
  target_lang_folder: string | null;
  is_custom_installed: boolean;
}

export interface ProcessState {
  dota_running: boolean;
  steam_running: boolean;
}

export interface InstallRequest {
  background_id: string;
  vpk_path: string;
  target_lang: string | null;
}

export interface InstallResult {
  installed: boolean;
  target_dir: string;
  vpk_path: string;
  language_changed: boolean;
  warning: string | null;
}

export interface FfmpegStatus {
  available: boolean;
  ffmpeg_path: string | null;
  ffprobe_path: string | null;
  version: string | null;
}

export interface VideoProbe {
  width: number;
  height: number;
  duration_secs: number;
  fps: number;
  has_audio: boolean;
  codec: string;
}

export interface FindLoopRequest {
  video_path: string;
  min_loop_len: number;
  max_loop_len: number;
  fps: number;
  sample_width: number;
}

export interface LoopResult {
  start: number;
  end: number;
  score: number;
  seamless: boolean;
  crossfade_secs: number;
}

export type AspectRatio = "r16x9" | "r21x9" | "r32x9";
export type EncodeQuality = "balanced" | "high";
export type EncodeCodec = "vp9" | "vp8";
export type MenuMode = "events" | "without_events" | "cinema";

/** Fine-grained encoding overrides (all zeroed fields mean "auto"). */
export interface EncodeSettings {
  /** Target width; 0 = derive from aspect + quality preset. */
  width: number;
  /** Target height; 0 = derive from aspect + quality preset. */
  height: number;
  /** Target frame rate; 0 = keep the source frame rate. */
  fps: number;
  /** Constant-quality level (lower = better); 0 = default (24). */
  crf: number;
  codec: EncodeCodec;
}

export interface EncodeRequest {
  input_path: string;
  output_path: string;
  aspect: AspectRatio;
  quality: EncodeQuality;
  start: number;
  end: number;
  crossfade_secs: number;
  strip_audio: boolean;
  settings?: EncodeSettings;
}

export type GameAudioEvent =
  | "menu"
  | "game_start"
  | "hero_select"
  | "victory"
  | "defeat";

export type AudioMixMode =
  | { mode: "single"; track: string }
  | { mode: "random"; tracks: string[] }
  | { mode: "playlist"; tracks: string[]; crossfade: number };

export interface AudioEventMix {
  event: GameAudioEvent;
  mode: AudioMixMode;
  volume: number;
  fade_in: number;
  fade_out: number;
}

export interface AudioMixSpec {
  events: AudioEventMix[];
  normalize: boolean;
}

export interface UiTheme {
  play_button: string;
  top_bar: string;
  match_panel: string;
  enabled: boolean;
}

export interface AudioEventFile {
  event: GameAudioEvent;
  file: string;
}

export interface BuildVpkRequest {
  output_dir: string;
  video_file: string;
  theme: UiTheme;
  audio_files: AudioEventFile[];
  /** Home-page mode: events / without events / cinema. */
  menu_mode: MenuMode;
}

export interface BuildVpkResult {
  vpk_path: string;
  entries: string[];
}

export interface BackgroundItem {
  id: string;
  name: string;
  vpk_path: string;
  preview_path: string | null;
  aspect: AspectRatio;
  quality: EncodeQuality;
  installed: boolean;
  recipe: Recipe | null;
}

export interface SaveBackgroundRequest {
  id: string;
  name: string;
  vpk_path: string;
  preview_path: string | null;
  aspect: AspectRatio;
  quality: EncodeQuality;
  recipe: Recipe | null;
}

export interface SceneRenderRequest {
  scene: unknown;
  fps: number;
  duration_secs: number;
  width: number;
  height: number;
  output_path: string;
}

export interface WorkshopItem {
  id: string;
  title: string;
  workshop_type: string;
  preview_path: string | null;
  source_path: string | null;
  source_kind: string;
}

export type RecipeSource =
  | { kind: "workshop"; workshop_id: string; file: string | null; sha256: string | null }
  | { kind: "local_file"; path: string | null; sha256: string | null; size: number | null }
  | { kind: "scene" };

export interface Recipe {
  version: number;
  name: string;
  source: RecipeSource;
  loop_range: LoopResult | null;
  aspect: AspectRatio;
  quality: EncodeQuality;
  /** Advanced encoding settings; absent in recipes from older builds. */
  settings?: EncodeSettings | null;
  /** Home-page mode; absent = events. */
  menu_mode?: MenuMode;
  theme: UiTheme;
  audio: AudioMixSpec | null;
  scene: unknown;
}

export interface UpdateInfo {
  update_available: boolean;
  current_version: string;
  latest_version: string;
  notes: string;
  download_url: string | null;
}

export interface ProgressEvent {
  task_id: string;
  stage: string;
  percent: number;
  message: string;
}

// Event channel name (see EVT_PROGRESS in ipc_contracts.rs).
export const PROGRESS_EVENT = "progress";
