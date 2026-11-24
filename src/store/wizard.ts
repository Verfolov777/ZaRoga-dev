// Wizard store — holds the full build configuration across the four steps.

import { create } from "zustand";
import type {
  AspectRatio,
  AudioEventMix,
  AudioMixMode,
  AudioMixSpec,
  EncodeQuality,
  EncodeSettings,
  MenuMode,
  GameAudioEvent,
  LoopResult,
  Recipe,
  UiTheme,
  VideoProbe,
  WorkshopItem,
} from "../types/ipc";
import type { Scene, SceneShaderPreset } from "../types/scene";
import { defaultScene } from "../types/scene";
import { defaultSceneForPreset } from "../scenes/presets";

export type SourceKind = "video" | "workshop" | "scene";

export const ASPECTS: AspectRatio[] = ["r16x9", "r21x9", "r32x9"];
export const QUALITIES: EncodeQuality[] = ["balanced", "high"];

/** Defaults for the advanced encoding controls. */
export function defaultEncodeSettings(): EncodeSettings {
  return { width: 0, height: 0, fps: 0, crf: 24, codec: "vp9" };
}

export const GAME_EVENTS: GameAudioEvent[] = [
  "menu",
  "game_start",
  "hero_select",
  "victory",
  "defeat",
];

export const DEFAULT_THEME: UiTheme = {
  play_button: "#D32F2F",
  top_bar: "#0E0F13",
  match_panel: "#171A21",
  enabled: false,
};

export const DEFAULT_LOOP_LEN = { min: 6, max: 30 };

export function emptyAudioMix(): AudioMixSpec {
  return {
    events: GAME_EVENTS.map((event) => emptyAudioEvent(event)),
    normalize: true,
  };
}

export function emptyAudioEvent(event: GameAudioEvent): AudioEventMix {
  return {
    event,
    mode: { mode: "single", track: "" },
    volume: 1,
    fade_in: 0,
    fade_out: 0,
  };
}

/** Collect the track file paths for an event's current mode. */
export function eventTracks(mix: AudioEventMix): string[] {
  if (mix.mode.mode === "single") return mix.mode.track ? [mix.mode.track] : [];
  return mix.mode.tracks;
}

export function eventCrossfade(mix: AudioEventMix): number {
  return mix.mode.mode === "playlist" ? mix.mode.crossfade : 0;
}

interface WizardState {
  step: number;
  name: string;

  // Step 1 — source
  sourceKind: SourceKind;
  videoPath: string | null;
  videoProbe: VideoProbe | null;
  workshopItems: WorkshopItem[];
  workshopItem: WorkshopItem | null;
  workshopSourcePath: string | null;
  scene: Scene;

  // Step 2 — loop & crop
  aspect: AspectRatio;
  quality: EncodeQuality;
  encodeSettings: EncodeSettings;
  menuMode: MenuMode;
  loopStart: number;
  loopEnd: number;
  loopResult: LoopResult | null;

  // Step 3 — audio & theme
  audio: AudioMixSpec;
  theme: UiTheme;

  // Setters
  setStep: (step: number) => void;
  setName: (name: string) => void;
  setSourceKind: (kind: SourceKind) => void;
  setVideo: (path: string, probe: VideoProbe) => void;
  clearVideo: () => void;
  setWorkshopItems: (items: WorkshopItem[]) => void;
  selectWorkshop: (item: WorkshopItem, sourcePath: string | null) => void;
  setScene: (scene: Scene) => void;
  setScenePreset: (preset: SceneShaderPreset) => void;
  setAspect: (aspect: AspectRatio) => void;
  setQuality: (quality: EncodeQuality) => void;
  setEncodeSettings: (patch: Partial<EncodeSettings>) => void;
  setMenuMode: (mode: MenuMode) => void;
  setLoop: (start: number, end: number, result: LoopResult | null) => void;
  setLoopResult: (result: LoopResult | null) => void;
  updateAudioEvent: (event: GameAudioEvent, patch: Partial<AudioEventMix>) => void;
  setNormalize: (normalize: boolean) => void;
  setThemeColor: (field: "play_button" | "top_bar" | "match_panel", color: string) => void;
  setThemeEnabled: (enabled: boolean) => void;
  loadRecipe: (recipe: Recipe) => void;
  reset: () => void;
}

function initialState() {
  return {
    step: 1,
    name: "",
    sourceKind: "video" as SourceKind,
    videoPath: null as string | null,
    videoProbe: null as VideoProbe | null,
    workshopItems: [] as WorkshopItem[],
    workshopItem: null as WorkshopItem | null,
    workshopSourcePath: null as string | null,
    scene: defaultScene(),
    aspect: "r16x9" as AspectRatio,
    quality: "high" as EncodeQuality,
    encodeSettings: defaultEncodeSettings(),
    menuMode: "events" as MenuMode,
    loopStart: 0,
    loopEnd: 0,
    loopResult: null as LoopResult | null,
    audio: emptyAudioMix(),
    theme: { ...DEFAULT_THEME },
  };
}

export const useWizardStore = create<WizardState>((set) => ({
  ...initialState(),

  setStep: (step) => set({ step }),
  setName: (name) => set({ name }),

  setSourceKind: (sourceKind) => set({ sourceKind }),

  setVideo: (path, probe) =>
    set({
      sourceKind: "video",
      videoPath: path,
      videoProbe: probe,
      workshopItem: null,
      workshopSourcePath: null,
    }),

  clearVideo: () => set({ videoPath: null, videoProbe: null }),

  setWorkshopItems: (items) => set({ workshopItems: items }),

  selectWorkshop: (item, sourcePath) =>
    set({
      sourceKind: "workshop",
      workshopItem: item,
      workshopSourcePath: sourcePath,
      videoPath: null,
      videoProbe: null,
    }),

  setScene: (scene) => set({ sourceKind: "scene", scene }),

  setScenePreset: (preset) =>
    set({ sourceKind: "scene", scene: defaultSceneForPreset(preset) }),

  setAspect: (aspect) => set({ aspect }),
  setQuality: (quality) => set({ quality }),
  setEncodeSettings: (patch) =>
    set((s) => ({ encodeSettings: { ...s.encodeSettings, ...patch } })),
  setMenuMode: (menuMode) => set({ menuMode }),

  setLoop: (start, end, result) =>
    set({ loopStart: start, loopEnd: end, loopResult: result }),
  setLoopResult: (result) => set({ loopResult: result }),

  updateAudioEvent: (event, patch) =>
    set((s) => ({
      audio: {
        ...s.audio,
        events: s.audio.events.map((e) => (e.event === event ? { ...e, ...patch } : e)),
      },
    })),

  setNormalize: (normalize) => set((s) => ({ audio: { ...s.audio, normalize } })),

  setThemeColor: (field, color) =>
    set((s) => ({ theme: { ...s.theme, [field]: color } })),
  setThemeEnabled: (enabled) =>
    set((s) => ({ theme: { ...s.theme, enabled } })),

  loadRecipe: (recipe) => {
    const kind: SourceKind =
      recipe.source.kind === "scene"
        ? "scene"
        : recipe.source.kind === "workshop"
          ? "workshop"
          : "video";

    const scene = (recipe.scene as Scene | null) ?? defaultScene();
    const loop = recipe.loop_range;

    set({
      ...initialState(),
      name: recipe.name,
      sourceKind: kind,
      aspect: recipe.aspect,
      quality: recipe.quality,
      encodeSettings: recipe.settings ?? defaultEncodeSettings(),
      menuMode: recipe.menu_mode ?? "events",
      loopStart: loop?.start ?? 0,
      loopEnd: loop?.end ?? 0,
      loopResult: loop ?? null,
      theme: { ...recipe.theme },
      audio: recipe.audio ?? emptyAudioMix(),
      scene,
      videoPath:
        recipe.source.kind === "local_file" ? (recipe.source.path ?? null) : null,
      workshopSourcePath:
        recipe.source.kind === "workshop" ? (recipe.source.file ?? null) : null,
      workshopItem:
        recipe.source.kind === "workshop"
          ? {
              id: recipe.source.workshop_id,
              title: recipe.name,
              workshop_type: "video",
              preview_path: null,
              source_path: recipe.source.file,
              source_kind: "video",
            }
          : null,
    });
  },

  reset: () => set({ ...initialState() }),
}));

/** The resolved source video path for the current selection (video or workshop). */
export function currentSourcePath(state: Pick<WizardState, "sourceKind" | "videoPath" | "workshopSourcePath">): string | null {
  if (state.sourceKind === "video") return state.videoPath;
  if (state.sourceKind === "workshop") return state.workshopSourcePath;
  return null;
}

// Re-export AudioMixMode for convenience in components.
export type { AudioMixMode };
