// Shared frontend helpers (no Tauri business logic, just small utilities).

import { convertFileSrc } from "@tauri-apps/api/core";
import type { AspectRatio, EncodeQuality, EncodeSettings } from "../types/ipc";

/** Convert a filesystem path to an asset:// URL usable in <video>/<img>. */
export function mediaSrc(path: string): string {
  return convertFileSrc(path);
}

/** Best-effort extraction of a human-readable message from a thrown value. */
export function errorMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  if (e && typeof e === "object") {
    const obj = e as Record<string, unknown>;
    if (typeof obj.message === "string") return obj.message;
    if (typeof obj.error === "string") return obj.error;
    return JSON.stringify(e);
  }
  return String(e);
}

/** Detect the backend's serialized "Dota 2 is currently running" error. */
export function isDotaRunningError(e: unknown): boolean {
  const msg = errorMessage(e).toLowerCase();
  return msg.includes("currently running") || msg.includes("close the game");
}

export const ASPECT_RESOLUTIONS: Record<AspectRatio, [number, number][]> = {
  r16x9: [
    [1920, 1080],
    [2560, 1440],
  ],
  r21x9: [
    [2560, 1080],
    [3440, 1440],
  ],
  r32x9: [
    [3840, 1080],
    [5120, 1440],
  ],
};

export function aspectDecimal(aspect: AspectRatio): number {
  switch (aspect) {
    case "r21x9":
      return 21 / 9;
    case "r32x9":
      return 32 / 9;
    default:
      return 16 / 9;
  }
}

export function encodeResolution(
  aspect: AspectRatio,
  quality: EncodeQuality,
): [number, number] {
  const list = ASPECT_RESOLUTIONS[aspect];
  return quality === "high" ? list[1] : list[0];
}

export interface ResolutionPreset {
  label: string;
  width: number;
  height: number;
}

/** Selectable output sizes for each aspect ratio (all exactly on-ratio). */
export const RESOLUTION_PRESETS: Record<AspectRatio, ResolutionPreset[]> = {
  r16x9: [
    { label: "1280 × 720", width: 1280, height: 720 },
    { label: "1920 × 1080", width: 1920, height: 1080 },
    { label: "2560 × 1440", width: 2560, height: 1440 },
    { label: "2880 × 1620", width: 2880, height: 1620 },
    { label: "3840 × 2160", width: 3840, height: 2160 },
  ],
  r21x9: [
    { label: "2560 × 1080", width: 2560, height: 1080 },
    { label: "3440 × 1440", width: 3440, height: 1440 },
    { label: "5120 × 2160", width: 5120, height: 2160 },
  ],
  r32x9: [
    { label: "3840 × 1080", width: 3840, height: 1080 },
    { label: "5120 × 1440", width: 5120, height: 1440 },
    { label: "7680 × 2160", width: 7680, height: 2160 },
  ],
};

/** Apply explicit settings on top of the aspect/quality fallback. */
export function encodeResolutionFor(
  aspect: AspectRatio,
  quality: EncodeQuality,
  settings?: EncodeSettings | null,
): [number, number] {
  if (settings && settings.width >= 16 && settings.height >= 16) {
    return [settings.width, settings.height];
  }
  return encodeResolution(aspect, quality);
}

export function formatDuration(secs: number): string {
  if (!Number.isFinite(secs)) return "—";
  const s = Math.max(0, Math.round(secs));
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${m}:${rem.toString().padStart(2, "0")}`;
}

export function formatSeconds(secs: number): string {
  if (!Number.isFinite(secs)) return "0s";
  const rounded = Math.round(secs * 10) / 10;
  return `${rounded}s`;
}

export function basename(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function stemName(path: string): string {
  const base = basename(path);
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(0, dot) : base;
}

export function slugify(name: string): string {
  return (
    name
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "") || "background"
  );
}

/** Join path fragments with a forward slash (accepted on Windows too). */
export function joinPath(...parts: string[]): string {
  return parts
    .map((p) => p.replace(/[\\/]+$/, ""))
    .filter(Boolean)
    .join("/");
}
