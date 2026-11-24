// Scene format — the single schema shared by the scene editor, the live
// preview engine and the offline frame capturer. Advanced users can hand-edit
// a scene JSON that conforms to this schema (spec section 4, SubAgent 4 §3).

export type SceneShaderPreset =
  | "northern_lights"
  | "deep_space"
  | "embers"
  | "mist_rays"
  | "moonlit_night";

export type ParticlePreset =
  | "sparks"
  | "snow"
  | "dust"
  | "stars"
  | "none";

export interface ShaderParams {
  [key: string]: number | string | boolean;
}

export interface ImageLayer {
  id: string;
  kind: "image" | "depth";
  image_path: string | null;
  depth_path: string | null;
  parallax: number;
  depth_strength: number;
  scale: number;
  offset: { x: number; y: number };
  opacity: number;
}

export interface ParticleLayer {
  id: string;
  preset: ParticlePreset;
  count: number;
  speed: number;
  size: number;
  color: string;
  opacity: number;
  blend: "normal" | "additive";
}

export interface CameraLoop {
  amplitude: { x: number; y: number; z: number };
  speed: number;
  phase: number;
  orbit_radius: number;
}

export interface Scene {
  version: 1;
  name: string;
  shader: SceneShaderPreset;
  shader_params: ShaderParams;
  /** Loop period in seconds. All motion uses sin(2*pi*t/T) for a perfect loop. */
  period: number;
  background: string;
  layers: ImageLayer[];
  particles: ParticleLayer[];
  camera: CameraLoop;
}

export const SCENE_PRESETS: SceneShaderPreset[] = [
  "northern_lights",
  "deep_space",
  "embers",
  "mist_rays",
  "moonlit_night",
];

export function defaultScene(): Scene {
  return {
    version: 1,
    name: "Untitled Scene",
    shader: "northern_lights",
    shader_params: {},
    period: 10,
    background: "#02010a",
    layers: [],
    particles: [
      { id: "snow", preset: "snow", count: 240, speed: 1, size: 2, color: "#aef", opacity: 0.6, blend: "additive" },
    ],
    camera: {
      amplitude: { x: 0.4, y: 0.2, z: 0.3 },
      speed: 1,
      phase: 0,
      orbit_radius: 0,
    },
  };
}

// --- Scene engine public API -------------------------------------------------
// Implemented by SubAgent_LiveScenes_And_WE in `src/scenes/index.ts`. The
// wizard and preview panels consume only this surface.

export interface SceneEngine {
  load(scene: Scene): void;
  play(): void;
  pause(): void;
  setTime(t: number): void;
  resize(w: number, h: number): void;
  dispose(): void;
}

export interface CaptureOptions {
  fps: number;
  duration_secs: number;
  width: number;
  height: number;
  /** Called with raw RGBA bytes for each rendered frame, in order. */
  onFrame: (rgba: Uint8Array, frameIndex: number) => Promise<void> | void;
  onProgress?: (percent: number) => void;
}

// NOTE: the runtime implementation of these lives in `src/scenes/index.ts`
// (owned by SubAgent 4), which exports:
//   createSceneEngine(canvas: HTMLCanvasElement): SceneEngine
//   captureSceneFrames(scene: Scene, opts: CaptureOptions): Promise<void>
