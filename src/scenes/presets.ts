// Default shader parameters and default scene values for each built-in preset.
//
// Shader params are keyed WITHOUT the `u_` prefix; the engine prepends `u_`
// and binds them to the matching GLSL uniforms. The shared `speed` param is
// always present and is interpreted as the number of motion cycles per loop
// period (rounded to the nearest integer so the loop stays mathematically
// seamless).

import type {
  ParticleLayer,
  Scene,
  SceneShaderPreset,
  ShaderParams,
} from "../types/scene";
import { defaultScene } from "../types/scene";

export interface UniformSpec {
  /** `shader_params` key (no `u_` prefix). */
  key: string;
  /** `float` = numeric, `color` = hex string ("#rrggbb"). */
  kind: "float" | "color";
  default: number | string;
}

export const PRESET_UNIFORMS: Record<SceneShaderPreset, UniformSpec[]> = {
  northern_lights: [
    { key: "intensity", kind: "float", default: 1.0 },
    { key: "color_shift", kind: "float", default: 0.4 },
    { key: "brightness", kind: "float", default: 1.0 },
  ],
  deep_space: [
    { key: "star_density", kind: "float", default: 1.0 },
    { key: "nebula_intensity", kind: "float", default: 1.0 },
    { key: "hue", kind: "float", default: 0.6 },
  ],
  embers: [
    { key: "ember_count", kind: "float", default: 1.0 },
    { key: "glow", kind: "float", default: 1.0 },
    { key: "ember_color", kind: "color", default: "#ff6a1a" },
  ],
  mist_rays: [
    { key: "ray_intensity", kind: "float", default: 1.0 },
    { key: "fog_density", kind: "float", default: 1.0 },
    { key: "light_angle", kind: "float", default: 0.0 },
  ],
  moonlit_night: [
    { key: "cloud_density", kind: "float", default: 1.0 },
    { key: "shimmer", kind: "float", default: 1.0 },
    { key: "moon_size", kind: "float", default: 1.0 },
  ],
};

export const PRESET_LABELS: Record<SceneShaderPreset, string> = {
  northern_lights: "Northern Lights",
  deep_space: "Deep Space",
  embers: "Embers",
  mist_rays: "Mist Rays",
  moonlit_night: "Moonlit Night",
};

const PRESET_BACKGROUND: Record<SceneShaderPreset, string> = {
  northern_lights: "#02010a",
  deep_space: "#01020a",
  embers: "#0a0301",
  mist_rays: "#05070a",
  moonlit_night: "#020410",
};

const PRESET_PARTICLES: Record<SceneShaderPreset, ParticleLayer[]> = {
  northern_lights: [
    {
      id: "snow",
      preset: "snow",
      count: 240,
      speed: 1,
      size: 2,
      color: "#aee4ff",
      opacity: 0.55,
      blend: "additive",
    },
  ],
  deep_space: [],
  embers: [],
  mist_rays: [
    {
      id: "dust",
      preset: "dust",
      count: 160,
      speed: 1,
      size: 3,
      color: "#cfe0ff",
      opacity: 0.35,
      blend: "additive",
    },
  ],
  moonlit_night: [],
};

/** Merge the shared `speed` param with each preset's typed defaults. */
export function defaultShaderParams(shader: SceneShaderPreset): ShaderParams {
  const out: ShaderParams = { speed: 1 };
  for (const spec of PRESET_UNIFORMS[shader]) {
    out[spec.key] = spec.default;
  }
  return out;
}

/** A ready-to-edit Scene with sensible defaults for a given preset. */
export function defaultSceneForPreset(shader: SceneShaderPreset): Scene {
  const scene = defaultScene();
  scene.name = PRESET_LABELS[shader];
  scene.shader = shader;
  scene.shader_params = defaultShaderParams(shader);
  scene.background = PRESET_BACKGROUND[shader];
  scene.layers = [];
  scene.particles = PRESET_PARTICLES[shader].map((p) => ({ ...p }));
  return scene;
}
