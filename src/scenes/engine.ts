// Three.js live-scenes engine: live preview + offline frame capture.
//
// Both the live `SceneEngine` and the offline `captureSceneFrames` build the
// same `SceneGraph`, which owns a single THREE.Scene containing:
//   * a full-screen background quad (NDC, per-preset GLSL shader),
//   * 2.5D parallax image/depth planes, and
//   * GPU point-sprite particle systems,
// rendered through one perspective camera driven by the scene's CameraLoop.
//
// A single global time `t` (seconds) wraps modulo `scene.period` and drives
// every animated term, so the whole composition loops seamlessly at t = T.

import * as THREE from "three";
import type {
  CameraLoop,
  CaptureOptions,
  ImageLayer,
  ParticleLayer,
  ParticlePreset,
  Scene,
  SceneEngine,
} from "../types/scene";
import { PRESET_UNIFORMS } from "./presets";
import {
  BACKGROUND_FRAGMENTS,
  BACKGROUND_VERTEX,
  PARALLAX_FRAGMENT,
  PARALLAX_VERTEX,
  PARTICLE_FRAGMENT,
  PARTICLE_VERTEX,
} from "./shaders";

type Uniforms = Record<string, THREE.IUniform>;

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

function hexToRGB(hex: string): [number, number, number] {
  let s = hex.trim().replace(/^#/, "");
  if (s.length === 3) {
    s = s
      .split("")
      .map((c) => c + c)
      .join("");
  }
  const n = parseInt(s, 16);
  if (Number.isNaN(n)) return [1, 1, 1];
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

function resolveFloatParam(value: unknown, fallback: number): number {
  if (typeof value === "number") return Number.isFinite(value) ? value : fallback;
  if (typeof value === "boolean") return value ? 1 : 0;
  if (typeof value === "string") {
    const n = parseFloat(value);
    return Number.isFinite(n) ? n : fallback;
  }
  return fallback;
}

function resolveColorParam(value: unknown, fallback: string): THREE.Color {
  let s = fallback;
  if (typeof value === "string") {
    s = value;
  } else if (typeof value === "number") {
    s = "#" + (value >>> 0).toString(16).padStart(6, "0");
  }
  const [r, g, b] = hexToRGB(s);
  return new THREE.Color().setRGB(r, g, b);
}

/** `speed` is the number of cycles per period; it must be an integer so the
 *  loop is seamless. We clamp/round defensively. */
function resolveCycles(speedParam: unknown, fallback: number): number {
  return Math.max(1, Math.round(resolveFloatParam(speedParam, fallback)));
}

function loadTexture(url: string, sRGB: boolean): Promise<THREE.Texture | null> {
  return new Promise((resolve) => {
    const loader = new THREE.TextureLoader();
    loader.setCrossOrigin("anonymous");
    loader.load(
      url,
      (tex) => {
        if (sRGB) tex.colorSpace = THREE.SRGBColorSpace;
        tex.wrapS = THREE.ClampToEdgeWrapping;
        tex.wrapT = THREE.ClampToEdgeWrapping;
        resolve(tex);
      },
      undefined,
      () => resolve(null),
    );
  });
}

function makeEmptyTexture(): THREE.Texture {
  const tex = new THREE.DataTexture(
    new Uint8Array([255, 255, 255, 255]),
    1,
    1,
    THREE.RGBAFormat,
  );
  tex.needsUpdate = true;
  return tex;
}

/** WebGL framebuffers are bottom-up; flip to standard top-down image order. */
function flipVertical(pixels: Uint8Array, width: number, height: number): void {
  const rowBytes = width * 4;
  const tmp = new Uint8Array(rowBytes);
  for (let y = 0; y < height >> 1; y++) {
    const a = y * rowBytes;
    const b = (height - 1 - y) * rowBytes;
    tmp.set(pixels.subarray(a, a + rowBytes));
    pixels.copyWithin(a, b, b + rowBytes);
    pixels.set(tmp, b);
  }
}

function createRenderer(
  canvas: HTMLCanvasElement | undefined,
  preserveDrawingBuffer: boolean,
): THREE.WebGLRenderer {
  try {
    return new THREE.WebGLRenderer({
      canvas,
      antialias: canvas !== undefined,
      alpha: false,
      premultipliedAlpha: false,
      preserveDrawingBuffer,
      powerPreference: "high-performance",
    });
  } catch (err) {
    throw new Error(
      "ZaRoga could not create a WebGL context. Your GPU or browser " +
        "may not support WebGL. " +
        (err instanceof Error ? err.message : String(err)),
    );
  }
}

/** Closed camera trajectory. All frequencies are integer multiples of 1/T. */
function applyCameraLoop(
  camera: THREE.PerspectiveCamera,
  loop: CameraLoop,
  t: number,
  period: number,
): { x: number; y: number } {
  const cycles = Math.max(1, Math.round(loop.speed));
  const w = (Math.PI * 2 * cycles) / period;
  const ang = w * t + loop.phase;
  const orbit = loop.orbit_radius || 0;
  camera.position.x = orbit * Math.cos(ang) + loop.amplitude.x * Math.sin(ang * 2);
  camera.position.y = loop.amplitude.y * Math.sin(ang);
  camera.position.z = -4 + orbit * Math.sin(ang) + loop.amplitude.z * Math.cos(ang);
  camera.lookAt(0, 0, 0);
  camera.updateMatrixWorld();
  return { x: camera.position.x, y: camera.position.y };
}

// ---------------------------------------------------------------------------
// Particle / parallax layer wrappers
// ---------------------------------------------------------------------------

const PARTICLE_MOTION: Record<ParticlePreset, number> = {
  sparks: 0,
  snow: 1,
  dust: 2,
  stars: 3,
  none: 0, // never constructed (filtered in build); kept for a total mapping
};

class ParallaxLayer {
  readonly mesh: THREE.Mesh;
  readonly layer: ImageLayer;
  private readonly uniforms: Uniforms;
  private readonly geometry: THREE.PlaneGeometry;
  private imageTex: THREE.Texture | null = null;
  private depthTex: THREE.Texture | null = null;

  constructor(layer: ImageLayer) {
    this.layer = layer;
    this.geometry = new THREE.PlaneGeometry(2, 2);
    this.uniforms = {
      u_image: { value: makeEmptyTexture() },
      u_depth: { value: makeEmptyTexture() },
      u_has_image: { value: 0 },
      u_has_depth: { value: 0 },
      u_aspect: { value: 1 },
      u_scale: { value: layer.scale },
      u_offset: { value: new THREE.Vector2(layer.offset.x, layer.offset.y) },
      u_depth_strength: { value: layer.depth_strength },
      u_parallax: { value: layer.parallax },
      u_opacity: { value: layer.opacity },
      u_camera_offset: { value: new THREE.Vector2(0, 0) },
    };
    const material = new THREE.ShaderMaterial({
      vertexShader: PARALLAX_VERTEX,
      fragmentShader: PARALLAX_FRAGMENT,
      uniforms: this.uniforms,
      transparent: true,
      depthWrite: false,
      depthTest: true,
    });
    this.mesh = new THREE.Mesh(this.geometry, material);
    this.mesh.frustumCulled = false;
    // Far layers sit slightly behind near layers for correct draw ordering.
    this.mesh.position.z = -layer.parallax * 0.1;
  }

  async load(): Promise<void> {
    const l = this.layer;
    const isDepth = l.kind === "depth";
    const colorPath = isDepth ? null : l.image_path;
    const depthPath = l.depth_path ?? (isDepth ? l.image_path : null);

    const jobs: Promise<void>[] = [];
    if (colorPath) {
      jobs.push(
        loadTexture(colorPath, true).then((tex) => {
          if (tex) this.setTexture("image", tex);
        }),
      );
    }
    if (depthPath) {
      jobs.push(
        loadTexture(depthPath, false).then((tex) => {
          if (tex) this.setTexture("depth", tex);
        }),
      );
    }
    await Promise.all(jobs);
  }

  private setTexture(kind: "image" | "depth", tex: THREE.Texture): void {
    if (kind === "image") {
      this.imageTex = tex;
      this.uniforms.u_image.value = tex;
      this.uniforms.u_has_image.value = 1;
    } else {
      this.depthTex = tex;
      this.uniforms.u_depth.value = tex;
      this.uniforms.u_has_depth.value = 1;
    }
  }

  setCameraOffset(x: number, y: number): void {
    this.uniforms.u_camera_offset.value.set(x, y);
  }

  resize(w: number, h: number): void {
    this.uniforms.u_aspect.value = w / h;
  }

  dispose(): void {
    this.geometry.dispose();
    (this.mesh.material as THREE.Material).dispose();
    this.imageTex?.dispose();
    this.depthTex?.dispose();
  }
}

class ParticleSystem {
  readonly points: THREE.Points;
  private readonly uniforms: Uniforms;
  private readonly geometry: THREE.BufferGeometry;

  constructor(layer: ParticleLayer) {
    const count = Math.max(1, Math.floor(layer.count));
    const positions = new Float32Array(count * 3);
    const seeds = new Float32Array(count);
    for (let i = 0; i < count; i++) {
      positions[i * 3] = Math.random();
      positions[i * 3 + 1] = Math.random();
      positions[i * 3 + 2] = Math.random();
      seeds[i] = Math.random();
    }
    this.geometry = new THREE.BufferGeometry();
    this.geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    this.geometry.setAttribute("a_seed", new THREE.BufferAttribute(seeds, 1));

    this.uniforms = {
      u_time: { value: 0 },
      u_period: { value: 1 },
      u_extent: { value: new THREE.Vector3(4, 2.2, 1) },
      u_size: { value: layer.size },
      u_cycles: { value: resolveCycles(layer.speed, 1) },
      u_viewport: { value: new THREE.Vector2(1, 1) },
      u_motion: { value: PARTICLE_MOTION[layer.preset] },
      u_color: { value: resolveColorParam(layer.color, "#ffffff") },
      u_opacity: { value: layer.opacity },
    };

    const material = new THREE.ShaderMaterial({
      vertexShader: PARTICLE_VERTEX,
      fragmentShader: PARTICLE_FRAGMENT,
      uniforms: this.uniforms,
      transparent: true,
      depthWrite: false,
      depthTest: false,
      blending:
        layer.blend === "additive" ? THREE.AdditiveBlending : THREE.NormalBlending,
    });

    this.points = new THREE.Points(this.geometry, material);
    this.points.frustumCulled = false;
    this.points.renderOrder = 100;
  }

  setTime(t: number, period: number): void {
    this.uniforms.u_time.value = t;
    this.uniforms.u_period.value = period;
  }

  resize(w: number, h: number): void {
    this.uniforms.u_viewport.value.set(w, h);
    this.uniforms.u_extent.value.set((w / h) * 1.9, 1.9, 1.0);
  }

  dispose(): void {
    this.geometry.dispose();
    (this.points.material as THREE.Material).dispose();
  }
}

// ---------------------------------------------------------------------------
// Scene graph (shared by live preview and capture)
// ---------------------------------------------------------------------------

class SceneGraph {
  readonly renderer: THREE.WebGLRenderer;
  readonly scene = new THREE.Scene();
  readonly camera: THREE.PerspectiveCamera;

  private bgMesh: THREE.Mesh | null = null;
  private bgMaterial: THREE.ShaderMaterial | null = null;
  private bgUniforms: Uniforms = {};
  private parallax: ParallaxLayer[] = [];
  private particles: ParticleSystem[] = [];

  private period = 1;
  private time = 0;
  private def: Scene | null = null;
  private width = 1;
  private height = 1;

  constructor(renderer: THREE.WebGLRenderer) {
    this.renderer = renderer;
    this.camera = new THREE.PerspectiveCamera(50, 1, 0.1, 100);
    this.camera.position.set(0, 0, -4);
    this.camera.lookAt(0, 0, 0);
  }

  get scenePeriod(): number {
    return this.period;
  }

  build(scene: Scene): void {
    this.clearScene();
    this.def = scene;
    this.period = Math.max(0.001, scene.period);
    this.time = 0;

    this.renderer.setClearColor(
      resolveColorParam(scene.background, "#000000"),
      1,
    );

    // Background full-screen quad.
    const specs = PRESET_UNIFORMS[scene.shader] ?? [];
    const uniforms: Uniforms = {
      u_time: { value: 0 },
      u_period: { value: this.period },
      u_resolution: { value: new THREE.Vector2(this.width, this.height) },
      u_cycles: { value: resolveCycles(scene.shader_params.speed, 1) },
    };
    for (const spec of specs) {
      const raw = scene.shader_params[spec.key];
      if (spec.kind === "color") {
        uniforms["u_" + spec.key] = {
          value: resolveColorParam(raw, String(spec.default)),
        };
      } else {
        uniforms["u_" + spec.key] = {
          value: resolveFloatParam(raw, Number(spec.default)),
        };
      }
    }
    this.bgUniforms = uniforms;
    this.bgMaterial = new THREE.ShaderMaterial({
      vertexShader: BACKGROUND_VERTEX,
      fragmentShader: BACKGROUND_FRAGMENTS[scene.shader],
      uniforms,
      depthTest: false,
      depthWrite: false,
    });
    const bgGeo = new THREE.PlaneGeometry(2, 2);
    this.bgMesh = new THREE.Mesh(bgGeo, this.bgMaterial);
    this.bgMesh.frustumCulled = false;
    this.bgMesh.renderOrder = -1000;
    this.scene.add(this.bgMesh);

    scene.layers.forEach((layer, i) => {
      const pl = new ParallaxLayer(layer);
      // Array order = back-to-front; make it deterministic via renderOrder.
      pl.mesh.renderOrder = i;
      this.parallax.push(pl);
      this.scene.add(pl.mesh);
    });

    for (const layer of scene.particles) {
      if (layer.preset === "none") continue;
      const ps = new ParticleSystem(layer);
      this.particles.push(ps);
      this.scene.add(ps.points);
    }

    this.applySize();
  }

  setTime(t: number): void {
    this.time = ((t % this.period) + this.period) % this.period;
  }

  resize(w: number, h: number): void {
    this.width = Math.max(1, w);
    this.height = Math.max(1, h);
    this.applySize();
  }

  private applySize(): void {
    this.camera.aspect = this.width / this.height;
    this.camera.updateProjectionMatrix();
    if (this.bgUniforms.u_resolution) {
      this.bgUniforms.u_resolution.value.set(this.width, this.height);
    }
    for (const pl of this.parallax) pl.resize(this.width, this.height);
    for (const ps of this.particles) ps.resize(this.width, this.height);
  }

  render(): void {
    const gl = this.renderer.getContext();
    if (gl.isContextLost()) {
      throw new Error("WebGL context was lost; the scene cannot render.");
    }
    if (!this.def) return;
    if (this.bgUniforms.u_time) this.bgUniforms.u_time.value = this.time;

    const cam = applyCameraLoop(this.camera, this.def.camera, this.time, this.period);
    for (const pl of this.parallax) pl.setCameraOffset(cam.x, cam.y);
    for (const ps of this.particles) ps.setTime(this.time, this.period);

    this.renderer.render(this.scene, this.camera);
  }

  async loadTextures(): Promise<void> {
    const jobs: Promise<void>[] = this.parallax.map((pl) => pl.load());
    await Promise.all(jobs);
  }

  private clearScene(): void {
    for (const pl of this.parallax) {
      this.scene.remove(pl.mesh);
      pl.dispose();
    }
    for (const ps of this.particles) {
      this.scene.remove(ps.points);
      ps.dispose();
    }
    this.parallax = [];
    this.particles = [];
    if (this.bgMesh) {
      this.scene.remove(this.bgMesh);
      this.bgMesh.geometry.dispose();
    }
    this.bgMaterial?.dispose();
    this.bgMesh = null;
    this.bgMaterial = null;
    this.bgUniforms = {};
  }

  dispose(): void {
    this.clearScene();
  }
}

// ---------------------------------------------------------------------------
// Live preview engine
// ---------------------------------------------------------------------------

class LiveSceneEngine implements SceneEngine {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly graph: SceneGraph;
  private raf = 0;
  private playing = false;
  private last = 0;
  private time = 0;

  constructor(canvas: HTMLCanvasElement) {
    this.renderer = createRenderer(canvas, false);
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    this.graph = new SceneGraph(this.renderer);
    const w = canvas.clientWidth || canvas.width || 640;
    const h = canvas.clientHeight || canvas.height || 360;
    this.renderer.setSize(w, h);
    const db = new THREE.Vector2();
    this.renderer.getDrawingBufferSize(db);
    this.graph.resize(db.x, db.y);
  }

  load(scene: Scene): void {
    this.graph.build(scene);
    this.time = 0;
    void this.graph.loadTextures();
  }

  play(): void {
    if (this.playing) return;
    this.playing = true;
    this.last = performance.now();
    this.raf = requestAnimationFrame(this.frame);
  }

  pause(): void {
    this.playing = false;
    if (this.raf) cancelAnimationFrame(this.raf);
  }

  setTime(t: number): void {
    this.time = t;
    this.graph.setTime(t);
    this.graph.render();
  }

  resize(w: number, h: number): void {
    this.renderer.setSize(w, h);
    const db = new THREE.Vector2();
    this.renderer.getDrawingBufferSize(db);
    this.graph.resize(db.x, db.y);
  }

  dispose(): void {
    this.pause();
    this.graph.dispose();
    this.renderer.dispose();
  }

  private frame = (now: number): void => {
    if (!this.playing) return;
    const dt = Math.min((now - this.last) / 1000, 0.1);
    this.last = now;
    this.time = (this.time + dt) % this.graph.scenePeriod;
    this.graph.setTime(this.time);
    this.graph.render();
    this.raf = requestAnimationFrame(this.frame);
  };
}

export function createSceneEngine(canvas: HTMLCanvasElement): SceneEngine {
  return new LiveSceneEngine(canvas);
}

// ---------------------------------------------------------------------------
// Offline frame capture (frame-pipe agnostic)
// ---------------------------------------------------------------------------

export async function captureSceneFrames(
  scene: Scene,
  opts: CaptureOptions,
): Promise<void> {
  const fps = Math.max(1, opts.fps);
  const width = Math.max(1, Math.floor(opts.width));
  const height = Math.max(1, Math.floor(opts.height));
  const total = Math.max(1, Math.round(fps * opts.duration_secs));
  const period = Math.max(0.001, scene.period);

  const renderer = createRenderer(undefined, true);
  const graph = new SceneGraph(renderer);
  graph.resize(width, height);
  graph.build(scene);
  renderer.setSize(width, height, false);
  await graph.loadTextures();

  const target = new THREE.WebGLRenderTarget(width, height, {
    minFilter: THREE.LinearFilter,
    magFilter: THREE.LinearFilter,
    format: THREE.RGBAFormat,
    depthBuffer: true,
    stencilBuffer: false,
  });

  const pixels = new Uint8Array(width * height * 4);

  try {
    for (let i = 0; i < total; i++) {
      const t = (i / fps) % period;
      graph.setTime(t);
      renderer.setRenderTarget(target);
      graph.render();
      renderer.readRenderTargetPixels(target, 0, 0, width, height, pixels);
      renderer.setRenderTarget(null);
      flipVertical(pixels, width, height);
      await opts.onFrame(pixels, i);
      opts.onProgress?.(Math.round(((i + 1) / total) * 100));
    }
  } finally {
    target.dispose();
    graph.dispose();
    renderer.dispose();
  }
}
