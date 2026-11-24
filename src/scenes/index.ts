// Public API for the ZaRoga live-scenes engine.
//
// This is the only module the wizard / preview panels import. The exact export
// surface is:
//
//   createSceneEngine(canvas: HTMLCanvasElement): SceneEngine
//   captureSceneFrames(scene: Scene, opts: CaptureOptions): Promise<void>
//
// plus the following convenience re-exports (all from `../types/scene`):
//   SCENE_PRESETS, defaultScene, and the scene-related types.

export { createSceneEngine, captureSceneFrames } from "./engine";

export { SCENE_PRESETS, defaultScene } from "../types/scene";

export type {
  Scene,
  SceneEngine,
  CaptureOptions,
  SceneShaderPreset,
  ParticlePreset,
  ShaderParams,
  ImageLayer,
  ParticleLayer,
  CameraLoop,
} from "../types/scene";
