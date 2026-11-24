//! Single source of truth for every IPC contract between the Rust core and the
//! React frontend. This file is mirrored on the frontend side by
//! `src/types/ipc.ts`. Every Tauri command payload type lives here.
//!
//! Naming convention: struct fields are `snake_case` and are serialized as-is
//! (serde defaults). Enums use `#[serde(rename_all = "snake_case")]` so their
//! variants become e.g. `"r16x9"`, `"single"`, `"menu"`.

use serde::{Deserialize, Serialize};

/// Event name emitted by the backend for long-running task progress.
pub const EVT_PROGRESS: &str = "progress";

// ---------------------------------------------------------------------------
// App paths & portable mode
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPaths {
    /// True when a `ZaRoga-data` folder exists next to the executable.
    pub portable: bool,
    /// Finished backgrounds (built `.vpk` + preview).
    pub backgrounds_dir: String,
    /// Settings / config directory.
    pub settings_dir: String,
    /// Log files.
    pub logs_dir: String,
    /// Temporary render cache.
    pub temp_dir: String,
    /// Project / recipe files.
    pub projects_dir: String,
}

// ---------------------------------------------------------------------------
// Steam / Dota 2 detection
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DotaInstallInfo {
    pub found: bool,
    pub steam_path: Option<String>,
    /// Root of the Dota 2 install, e.g. `.../steamapps/common/dota 2 beta`.
    pub dota_path: Option<String>,
    /// `dota 2 beta/game`.
    pub game_dir: Option<String>,
    /// `dota 2 beta/game/dota` (the content dir with `pak01_dir.vpk`).
    pub content_dir: Option<String>,
    pub app_id: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageState {
    pub ui_language: String,
    pub audio_language: String,
    /// The `game/dota_<lang>` folder currently used for custom injection.
    pub target_lang_folder: Option<String>,
    pub is_custom_installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessState {
    pub dota_running: bool,
    pub steam_running: bool,
}

// ---------------------------------------------------------------------------
// Install / uninstall
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallRequest {
    /// Identifier of the built background (maps to a folder under backgrounds_dir).
    pub background_id: String,
    /// Path to the built `pak01_dir.vpk` to install.
    pub vpk_path: String,
    /// Force a specific `dota_<lang>` target folder. When omitted, the backend
    /// picks the best empty language folder automatically.
    pub target_lang: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallResult {
    pub installed: bool,
    pub target_dir: String,
    pub vpk_path: String,
    /// True if the Dota 2 voice language setting had to be switched.
    pub language_changed: bool,
    /// Present when the VPK was copied but the language could not be set
    /// automatically — the UI should surface it to the user.
    pub warning: Option<String>,
}

// ---------------------------------------------------------------------------
// FFmpeg
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FfmpegStatus {
    pub available: bool,
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoProbe {
    pub width: u32,
    pub height: u32,
    pub duration_secs: f64,
    pub fps: f64,
    pub has_audio: bool,
    pub codec: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FindLoopRequest {
    pub video_path: String,
    /// Minimum loop duration in seconds.
    pub min_loop_len: f64,
    /// Maximum loop duration in seconds.
    pub max_loop_len: f64,
    /// Sample fps used for the low-res frame extraction.
    pub fps: u32,
    /// Sample frame width (height derived from aspect).
    pub sample_width: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoopResult {
    pub start: f64,
    pub end: f64,
    /// 0..1 similarity score (1 = pixel-identical).
    pub score: f64,
    pub seamless: bool,
    /// Optional crossfade length in seconds applied at the seam.
    pub crossfade_secs: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AspectRatio {
    R16x9,
    R21x9,
    R32x9,
}

impl AspectRatio {
    pub fn label(&self) -> &'static str {
        match self {
            AspectRatio::R16x9 => "16:9",
            AspectRatio::R21x9 => "21:9",
            AspectRatio::R32x9 => "32:9",
        }
    }

    pub fn resolutions(&self) -> &'static [(u32, u32)] {
        match self {
            AspectRatio::R16x9 => &[(1920, 1080), (2560, 1440)],
            AspectRatio::R21x9 => &[(2560, 1080), (3440, 1440)],
            AspectRatio::R32x9 => &[(3840, 1080), (5120, 1440)],
        }
    }

    pub fn resolution(&self, quality: EncodeQuality) -> (u32, u32) {
        let idx = match quality {
            EncodeQuality::Balanced => 0,
            EncodeQuality::High => 1,
        };
        self.resolutions()[idx]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncodeQuality {
    Balanced,
    High,
}

/// Video codec the Dota 2 Panorama movie player accepts. VP9 is the default
/// (better quality at the same size); VP8 is offered as a compatibility
/// fallback for older GPUs/drivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EncodeCodec {
    #[default]
    Vp9,
    Vp8,
}

/// Fine-grained encoding overrides. Every field is optional/zero-defaulted so
/// recipes saved by older builds keep loading correctly.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EncodeSettings {
    /// Target width; `0` = derive from the aspect ratio + quality preset.
    #[serde(default)]
    pub width: u32,
    /// Target height; `0` = derive from the aspect ratio + quality preset.
    #[serde(default)]
    pub height: u32,
    /// Target frame rate; `0` = keep the source frame rate.
    #[serde(default)]
    pub fps: u32,
    /// Constant-quality level (lower = better); `0` = default (24).
    #[serde(default)]
    pub crf: u32,
    #[serde(default)]
    pub codec: EncodeCodec,
}

impl EncodeSettings {
    /// Resolve the target resolution, falling back to the aspect/quality
    /// preset when no explicit size was requested.
    pub fn target_resolution(&self, aspect: AspectRatio, quality: EncodeQuality) -> (u32, u32) {
        if self.width >= 16 && self.height >= 16 {
            (self.width, self.height)
        } else {
            aspect.resolution(quality)
        }
    }

    /// Validated CRF (values outside 1..=63 fall back to the default 24).
    pub fn effective_crf(&self) -> u32 {
        if (1..=63).contains(&self.crf) {
            self.crf
        } else {
            24
        }
    }

    /// Validated output frame rate (`None` = keep the source rate).
    pub fn effective_fps(&self) -> Option<u32> {
        if (1..=240).contains(&self.fps) {
            Some(self.fps)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncodeRequest {
    pub input_path: String,
    pub output_path: String,
    pub aspect: AspectRatio,
    pub quality: EncodeQuality,
    /// Loop window in the source video (seconds).
    pub start: f64,
    pub end: f64,
    /// Optional crossfade at the seam.
    pub crossfade_secs: f64,
    /// Whether to strip audio from the video track.
    pub strip_audio: bool,
    /// Optional advanced encoding overrides (resolution / fps / crf / codec).
    #[serde(default)]
    pub settings: Option<EncodeSettings>,
}

// ---------------------------------------------------------------------------
// Audio mixing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameAudioEvent {
    Menu,
    GameStart,
    HeroSelect,
    Victory,
    Defeat,
}

impl GameAudioEvent {
    pub fn all() -> [GameAudioEvent; 5] {
        [
            GameAudioEvent::Menu,
            GameAudioEvent::GameStart,
            GameAudioEvent::HeroSelect,
            GameAudioEvent::Victory,
            GameAudioEvent::Defeat,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum AudioMixMode {
    Single { track: String },
    Random { tracks: Vec<String> },
    Playlist { tracks: Vec<String>, crossfade: f64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioEventMix {
    pub event: GameAudioEvent,
    pub mode: AudioMixMode,
    /// Output gain multiplier (1.0 = unity).
    pub volume: f64,
    pub fade_in: f64,
    pub fade_out: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioMixSpec {
    pub events: Vec<AudioEventMix>,
    /// Whether to normalize loudness with `loudnorm`.
    pub normalize: bool,
}

// ---------------------------------------------------------------------------
// UI theme (vcss_c overrides)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiTheme {
    /// Hex color, e.g. `#D32F2F`.
    pub play_button: String,
    pub top_bar: String,
    pub match_panel: String,
    pub enabled: bool,
}

// ---------------------------------------------------------------------------
// VPK build
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioEventFile {
    pub event: GameAudioEvent,
    /// Path to a WAV (or MP3) file to wrap into `.vsnd_c`.
    pub file: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MenuMode {
    /// Stock Dota home page: all buttons and event panels.
    #[default]
    Events,
    /// Minimal home page (hides event panels; one small element may remain).
    WithoutEvents,
    /// Cinema: no home-page buttons, only the video.
    Cinema,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildVpkRequest {
    /// Directory to write the resulting `pak01_dir.vpk`.
    pub output_dir: String,
    /// Path to the encoded WebM video to embed as `123/123.webm`.
    pub video_file: String,
    pub theme: UiTheme,
    pub audio_files: Vec<AudioEventFile>,
    /// Home-page mode: events / without events / cinema.
    #[serde(default)]
    pub menu_mode: MenuMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildVpkResult {
    pub vpk_path: String,
    pub entries: Vec<String>,
}

// ---------------------------------------------------------------------------
// Background library
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackgroundItem {
    pub id: String,
    pub name: String,
    pub vpk_path: String,
    pub preview_path: Option<String>,
    pub aspect: AspectRatio,
    pub quality: EncodeQuality,
    pub installed: bool,
    pub recipe: Option<Recipe>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveBackgroundRequest {
    pub id: String,
    pub name: String,
    pub vpk_path: String,
    pub preview_path: Option<String>,
    pub aspect: AspectRatio,
    pub quality: EncodeQuality,
    pub recipe: Option<Recipe>,
}

// ---------------------------------------------------------------------------
// Scenes / live render
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneRenderRequest {
    /// Scene definition (mirrors `src/types/scene.ts`). Kept as opaque JSON on
    /// the Rust side; only the frame-pipe parameters below matter to Rust.
    pub scene: serde_json::Value,
    pub fps: u32,
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub output_path: String,
}

// ---------------------------------------------------------------------------
// Wallpaper Engine
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkshopItem {
    pub id: String,
    pub title: String,
    /// `video` | `scene` | `web` | `unknown`.
    pub workshop_type: String,
    pub preview_path: Option<String>,
    pub source_path: Option<String>,
    pub source_kind: String,
}

// ---------------------------------------------------------------------------
// Sharing / recipes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecipeSource {
    Workshop {
        workshop_id: String,
        file: Option<String>,
        sha256: Option<String>,
    },
    LocalFile {
        path: Option<String>,
        sha256: Option<String>,
        size: Option<u64>,
    },
    Scene,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recipe {
    pub version: u32,
    pub name: String,
    pub source: RecipeSource,
    pub loop_range: Option<LoopResult>,
    pub aspect: AspectRatio,
    pub quality: EncodeQuality,
    /// Advanced encoding settings; absent in recipes from older builds.
    #[serde(default)]
    pub settings: Option<EncodeSettings>,
    /// Home-page mode (events / without events / cinema).
    #[serde(default)]
    pub menu_mode: MenuMode,
    pub theme: UiTheme,
    pub audio: Option<AudioMixSpec>,
    pub scene: Option<serde_json::Value>,
}

// ---------------------------------------------------------------------------
// Updater
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub update_available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub notes: String,
    pub download_url: Option<String>,
}

// ---------------------------------------------------------------------------
// Progress
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressEvent {
    /// Correlates progress events with the task that started them.
    pub task_id: String,
    /// Short machine-readable stage id, e.g. `encode`, `loop_search`, `vpk`.
    pub stage: String,
    /// 0..=100.
    pub percent: f64,
    /// Human-readable message (localized on the frontend by `stage`).
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frontend sends `RecipeSource` as an internally-tagged (flat) object.
    /// Guard against regressing to an adjacently-tagged `{ kind, value }` shape.
    #[test]
    fn recipe_source_accepts_frontend_flat_format() {
        let workshop: RecipeSource = serde_json::from_str(
            r#"{"kind":"workshop","workshop_id":"123","file":"x.webm","sha256":null}"#,
        )
        .unwrap();
        match workshop {
            RecipeSource::Workshop { workshop_id, .. } => assert_eq!(workshop_id, "123"),
            _ => panic!("expected workshop variant"),
        }

        let local: RecipeSource = serde_json::from_str(
            r#"{"kind":"local_file","path":"C:/v.mp4","sha256":null,"size":null}"#,
        )
        .unwrap();
        assert!(matches!(local, RecipeSource::LocalFile { .. }));

        let scene: RecipeSource = serde_json::from_str(r#"{"kind":"scene"}"#).unwrap();
        assert!(matches!(scene, RecipeSource::Scene));

        assert_eq!(
            serde_json::to_string(&scene).unwrap(),
            r#"{"kind":"scene"}"#
        );
    }

    #[test]
    fn encode_settings_fall_back_to_presets() {
        let settings = EncodeSettings::default();
        assert_eq!(
            settings.target_resolution(AspectRatio::R21x9, EncodeQuality::High),
            (3440, 1440)
        );
        assert_eq!(settings.effective_crf(), 24);
        assert_eq!(settings.effective_fps(), None);
    }

    #[test]
    fn encode_settings_validate_overrides() {
        let settings = EncodeSettings {
            width: 2560,
            height: 1440,
            crf: 18,
            fps: 60,
            codec: EncodeCodec::Vp8,
        };
        assert_eq!(
            settings.target_resolution(AspectRatio::R16x9, EncodeQuality::Balanced),
            (2560, 1440)
        );
        assert_eq!(settings.effective_crf(), 18);
        assert_eq!(settings.effective_fps(), Some(60));

        let out_of_range = EncodeSettings { crf: 99, fps: 999, ..Default::default() };
        assert_eq!(out_of_range.effective_crf(), 24);
        assert_eq!(out_of_range.effective_fps(), None);
    }

    #[test]
    fn recipe_without_settings_still_deserializes() {
        let json = r##"{
            "version": 1,
            "name": "old",
            "source": {"kind": "scene"},
            "loop_range": null,
            "aspect": "r16x9",
            "quality": "high",
            "theme": {"play_button": "#D32F2F", "top_bar": "#1976D2", "match_panel": "#388E3C", "enabled": true},
            "audio": null,
            "scene": null
        }"##;
        let recipe: Recipe = serde_json::from_str(json).unwrap();
        assert!(recipe.settings.is_none());
    }
}
