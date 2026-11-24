// GLSL presets for the ZaRoga live-scenes engine.
//
// Every time-varying term is a function of the normalized phase
//   ph = TAU * (u_time / u_period)
// and only ever appears as sin(ph * k) / cos(ph * k) with integer k, or as
// `fract(seed + k * t)` with integer k (monotonic rise/fall that wraps an exact
// number of cells per period). This guarantees every shader is pixel-identical
// at t = 0 and t = T, so the loop is mathematically seamless.

import type { SceneShaderPreset } from "../types/scene";

// ---------------------------------------------------------------------------
// Shared helpers (hash / value noise / fbm), injected into every fragment.
// ---------------------------------------------------------------------------

const COMMON = /* glsl */ `
#define TAU 6.28318530718

float hash21(vec2 p) {
  p = fract(p * vec2(123.34, 345.45));
  p += dot(p, p + 34.345);
  return fract(p.x * p.y);
}

float vnoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  float a = hash21(i);
  float b = hash21(i + vec2(1.0, 0.0));
  float c = hash21(i + vec2(0.0, 1.0));
  float d = hash21(i + vec2(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float fbm(vec2 p) {
  float v = 0.0;
  float amp = 0.5;
  for (int i = 0; i < 5; i++) {
    v += amp * vnoise(p);
    p *= 2.0;
    amp *= 0.5;
  }
  return v;
}
`;

// ---------------------------------------------------------------------------
// Full-screen background quad vertex shader (renders in NDC, ignores camera).
// ---------------------------------------------------------------------------

export const BACKGROUND_VERTEX = /* glsl */ `
precision highp float;
varying vec2 v_uv;
void main() {
  v_uv = position.xy * 0.5 + 0.5;
  gl_Position = vec4(position.xy, 0.0, 1.0);
}
`;

// ---------------------------------------------------------------------------
// The five looping background presets.
// ---------------------------------------------------------------------------

const NORTHERN_LIGHTS = /* glsl */ `
precision highp float;
uniform float u_time;
uniform float u_period;
uniform vec2 u_resolution;
uniform float u_cycles;
uniform float u_intensity;
uniform float u_color_shift;
uniform float u_brightness;
varying vec2 v_uv;

void main() {
  vec2 uv = gl_FragCoord.xy / u_resolution.xy;
  vec2 p = vec2(uv.x * (u_resolution.x / u_resolution.y), uv.y);
  float ph = TAU * (u_time / u_period);

  vec3 col = mix(vec3(0.0, 0.0, 0.02), vec3(0.01, 0.02, 0.05), uv.y);

  float aur = 0.0;
  for (int i = 0; i < 5; i++) {
    float fi = float(i);
    float x = p.x * 1.5 + fi * 0.9;
    float sway = sin(ph * u_cycles + fi * 2.0) * 0.8;
    float y = uv.y * 8.0 + fi * 2.5;
    float n = vnoise(vec2(x + sway, y + sin(ph * u_cycles * 2.0 + fi) * 0.6));
    float band = smoothstep(0.3, 0.85, n);
    band *= smoothstep(0.0, 0.6, uv.y) * (1.0 - smoothstep(0.2, 0.9, uv.y));
    aur += band * (0.4 + 0.3 * sin(ph * u_cycles * 2.0 + fi * 1.3));
  }
  aur *= u_intensity * 0.35;

  vec3 c1 = vec3(0.1, 0.9, 0.6);
  vec3 c2 = vec3(0.3, 0.5, 1.0);
  vec3 c3 = vec3(0.7, 0.2, 1.0);
  float m = clamp(aur * 1.5 + uv.y * u_color_shift, 0.0, 1.0);
  vec3 aurCol = mix(c1, c2, m);
  aurCol = mix(aurCol, c3, smoothstep(0.5, 1.0, m));
  col += aurCol * aur * u_brightness;

  vec2 starP = p * 300.0;
  vec2 sid = floor(starP);
  col += vec3(0.5) * step(0.998, hash21(sid));

  gl_FragColor = vec4(col, 1.0);
}
`;

const DEEP_SPACE = /* glsl */ `
precision highp float;
uniform float u_time;
uniform float u_period;
uniform vec2 u_resolution;
uniform float u_cycles;
uniform float u_star_density;
uniform float u_nebula_intensity;
uniform float u_hue;
varying vec2 v_uv;

vec3 hsv2rgb(vec3 c) {
  vec3 q = abs(fract(c.xxx + vec3(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0);
  return c.z * mix(vec3(1.0), clamp(q - 1.0, 0.0, 1.0), c.y);
}

void main() {
  vec2 uv = gl_FragCoord.xy / u_resolution.xy;
  vec2 p = vec2(uv.x * (u_resolution.x / u_resolution.y), uv.y);
  float ph = TAU * (u_time / u_period);

  vec3 col = mix(vec3(0.0, 0.0, 0.02), vec3(0.01, 0.01, 0.04), uv.y);

  vec2 drift = vec2(sin(ph * u_cycles), cos(ph * u_cycles)) * 0.5;
  float n = fbm(p * 2.0 + drift);
  float n2 = fbm(p * 4.0 - drift * 1.5 + 3.1);
  float neb = smoothstep(0.35, 0.95, n * 0.6 + n2 * 0.4);
  vec3 nebCol = hsv2rgb(vec3(u_hue + n * 0.35, 0.55, 0.3));
  col += nebCol * neb * u_nebula_intensity;

  float den = 120.0 + 120.0 * u_star_density;
  vec2 sp = p * den;
  vec2 sid = floor(sp);
  float sh = hash21(sid);
  vec2 sf = fract(sp) - 0.5;
  float star = smoothstep(0.09, 0.0, length(sf)) * step(0.97, sh);
  float tw = 0.7 + 0.3 * sin(ph * u_cycles * 3.0 + sh * TAU);
  col += vec3(0.8, 0.85, 1.0) * star * tw * 0.9;

  gl_FragColor = vec4(col, 1.0);
}
`;

const EMBERS = /* glsl */ `
precision highp float;
uniform float u_time;
uniform float u_period;
uniform vec2 u_resolution;
uniform float u_cycles;
uniform float u_ember_count;
uniform float u_glow;
uniform vec3 u_ember_color;
varying vec2 v_uv;

void main() {
  vec2 uv = gl_FragCoord.xy / u_resolution.xy;
  vec2 p = vec2(uv.x * (u_resolution.x / u_resolution.y), uv.y);
  float ph = TAU * (u_time / u_period);

  vec3 col = vec3(0.005, 0.003, 0.001);
  col += (1.0 - uv.y) * 0.05 * vec3(0.8, 0.3, 0.08);

  float grid = 16.0 + 16.0 * u_ember_count;
  vec2 g = p * grid;
  vec2 id = floor(g);
  vec2 f = fract(g);
  float seed = hash21(id);

  // Rise an exact integer number of cells per period => loops.
  float yy = fract(seed + u_cycles * (u_time / u_period));
  float xx = 0.5 + 0.12 * sin(ph * u_cycles * 2.0 + seed * TAU);
  float d = length(f - vec2(xx, yy));
  float glow = smoothstep(0.14, 0.0, d);
  float flicker = 0.55 + 0.45 * sin(ph * u_cycles * 3.0 + seed * TAU);

  vec3 ecol = mix(u_ember_color, vec3(1.0, 0.15, 0.03), seed * 0.6);
  col += ecol * glow * flicker * u_glow;

  gl_FragColor = vec4(col, 1.0);
}
`;

const MIST_RAYS = /* glsl */ `
precision highp float;
uniform float u_time;
uniform float u_period;
uniform vec2 u_resolution;
uniform float u_cycles;
uniform float u_ray_intensity;
uniform float u_fog_density;
uniform float u_light_angle;
varying vec2 v_uv;

void main() {
  vec2 uv = gl_FragCoord.xy / u_resolution.xy;
  float aspect = u_resolution.x / u_resolution.y;
  vec2 p = vec2(uv.x * aspect, uv.y);
  float ph = TAU * (u_time / u_period);

  float ang = u_light_angle + ph * u_cycles;
  vec2 light = vec2(0.5 * aspect, 0.55) + vec2(cos(ang), sin(ang)) * 0.12;

  vec2 dir = p - light;
  float dist = length(dir);
  dir /= max(dist, 1e-4);

  float acc = 0.0;
  float stepLen = dist / 24.0;
  vec2 pos = light;
  for (int i = 0; i < 24; i++) {
    pos += dir * stepLen;
    float n = vnoise(pos * 2.5 + vec2(sin(ph * u_cycles) * 0.4, 0.0));
    acc += n * stepLen;
  }
  float rays = exp(-acc * u_fog_density * 2.2) * u_ray_intensity;

  vec3 col = vec3(0.015, 0.02, 0.03);
  col += vec3(0.85, 0.9, 1.0) * rays * 1.3;
  col *= smoothstep(1.8, 0.0, dist);
  col += vec3(0.9, 0.92, 1.0) * smoothstep(0.06, 0.0, dist) * 0.9;

  gl_FragColor = vec4(col, 1.0);
}
`;

const MOONLIT_NIGHT = /* glsl */ `
precision highp float;
uniform float u_time;
uniform float u_period;
uniform vec2 u_resolution;
uniform float u_cycles;
uniform float u_cloud_density;
uniform float u_shimmer;
uniform float u_moon_size;
varying vec2 v_uv;

void main() {
  vec2 uv = gl_FragCoord.xy / u_resolution.xy;
  float aspect = u_resolution.x / u_resolution.y;
  vec2 p = vec2(uv.x * aspect, uv.y);
  float ph = TAU * (u_time / u_period);

  vec3 col = mix(vec3(0.02, 0.03, 0.08), vec3(0.04, 0.07, 0.16), uv.y);

  vec2 moonPos = vec2(0.7 * aspect, 0.72);
  float md = length(p - moonPos);
  float moon = smoothstep(0.12 * u_moon_size, 0.10 * u_moon_size, md);
  col = mix(col, vec3(0.85, 0.87, 0.95), moon);
  col += vec3(0.5, 0.6, 0.8) * smoothstep(0.4, 0.05, md) * 0.15;

  vec2 drift = vec2(sin(ph * u_cycles), cos(ph * u_cycles)) * 0.4;
  float cloud = fbm(p * 2.2 + drift + fbm(p * 3.5 - drift * 1.3) * 0.4);
  cloud = smoothstep(0.52, 0.85, cloud) * u_cloud_density;
  col = mix(col, vec3(0.55, 0.62, 0.75), cloud * 0.55);

  float water = 1.0 - smoothstep(0.34, 0.40, uv.y);
  vec3 waterCol = vec3(0.01, 0.05, 0.1);
  float refl = smoothstep(0.06, 0.0, abs(p.x - moonPos.x));
  float shimmer = sin(ph * u_cycles * 4.0 - uv.y * 45.0) * 0.5 + 0.5;
  waterCol += vec3(0.7, 0.75, 0.9) * refl * shimmer * u_shimmer * 0.5;
  col = mix(col, waterCol, water);

  gl_FragColor = vec4(col, 1.0);
}
`;

export const BACKGROUND_FRAGMENTS: Record<SceneShaderPreset, string> = {
  northern_lights: COMMON + NORTHERN_LIGHTS,
  deep_space: COMMON + DEEP_SPACE,
  embers: COMMON + EMBERS,
  mist_rays: COMMON + MIST_RAYS,
  moonlit_night: COMMON + MOONLIT_NIGHT,
};

// ---------------------------------------------------------------------------
// 2.5D parallax image/depth layer.
// ---------------------------------------------------------------------------

export const PARALLAX_VERTEX = /* glsl */ `
precision highp float;
varying vec2 v_uv;
uniform float u_aspect;
uniform float u_scale;
uniform vec2 u_offset;
void main() {
  v_uv = position.xy * 0.5 + 0.5;
  vec3 p = position;
  p.x *= u_aspect;
  p.xy *= u_scale;
  p.xy += u_offset;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.0);
}
`;

export const PARALLAX_FRAGMENT = /* glsl */ `
precision highp float;
varying vec2 v_uv;
uniform sampler2D u_image;
uniform sampler2D u_depth;
uniform float u_has_image;
uniform float u_has_depth;
uniform float u_depth_strength;
uniform float u_parallax;
uniform float u_opacity;
uniform vec2 u_camera_offset;
void main() {
  vec2 uv = v_uv;
  float depth = 0.5;
  if (u_has_depth > 0.5) {
    depth = texture2D(u_depth, uv).r;
    vec2 shift = (depth - 0.5) * u_camera_offset * u_depth_strength * u_parallax;
    uv += shift;
  }
  vec4 col;
  if (u_has_image > 0.5) {
    col = texture2D(u_image, uv);
  } else {
    col = vec4(vec3(depth), 1.0);
  }
  gl_FragColor = vec4(col.rgb, col.a * u_opacity);
}
`;

// ---------------------------------------------------------------------------
// GPU point-sprite particle layer.
// ---------------------------------------------------------------------------

export const PARTICLE_VERTEX = /* glsl */ `
#define TAU 6.28318530718
precision highp float;
attribute float a_seed;
uniform float u_time;
uniform float u_period;
uniform vec3 u_extent;
uniform float u_size;
uniform float u_cycles;
uniform vec2 u_viewport;
uniform float u_motion;
varying float v_alpha;
void main() {
  float t = u_time / max(u_period, 1e-3);
  float ph = TAU * t;
  vec3 p = position;
  float seed = a_seed;
  float alpha = 1.0;

  if (u_motion < 0.5) {
    // sparks: rise, wrapping an integer number of cells per period.
    p.y = fract(p.y + u_cycles * t);
    p.x += 0.05 * sin(ph * u_cycles + seed * TAU);
  } else if (u_motion < 1.5) {
    // snow: fall.
    p.y = fract(p.y - u_cycles * t);
    p.x += 0.08 * sin(ph * u_cycles * 2.0 + seed * TAU);
  } else if (u_motion < 2.5) {
    // dust: slow drift.
    p.x += 0.04 * sin(ph * u_cycles + seed * TAU);
    p.y += 0.02 * sin(ph * u_cycles * 2.0 + seed * TAU * 2.0);
  } else {
    // stars: static positions with integer-frequency twinkle.
    alpha = 0.55 + 0.45 * sin(ph * u_cycles * 3.0 + seed * TAU);
  }

  vec3 world = (p - 0.5) * 2.0 * u_extent;
  vec4 mv = modelViewMatrix * vec4(world, 1.0);
  gl_Position = projectionMatrix * mv;
  // u_size is a CSS-pixel size at a 720p reference height. The previous
  // perspective-scaled formula produced ~200px sprites at 1080p (240 additive
  // particles then whited out the whole preview).
  gl_PointSize = clamp(u_size * (u_viewport.y / 720.0), 1.0, 64.0);
  v_alpha = alpha;
}
`;

export const PARTICLE_FRAGMENT = /* glsl */ `
precision highp float;
varying float v_alpha;
uniform vec3 u_color;
uniform float u_opacity;
void main() {
  vec2 c = gl_PointCoord - 0.5;
  float d = length(c);
  float a = smoothstep(0.5, 0.05, d);
  gl_FragColor = vec4(u_color, a * u_opacity * v_alpha);
}
`;
