// Two-handle range scrubber used to trim the loop window.
//
// The whole track is the drag surface: pressing anywhere moves the nearest
// handle to the cursor and then keeps following it. This is far more reliable
// than requiring the user to grab a 4px line, especially in WebView2 where
// pointer capture and small hit targets are flaky.
//
// Dragging uses window-level pointer listeners (not `setPointerCapture`) so the
// drag keeps working even when the pointer leaves the track.

import { useRef } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";

export default function Timeline({
  duration,
  start,
  end,
  onChange,
  currentTime,
  disabled = false,
}: {
  duration: number;
  start: number;
  end: number;
  onChange: (start: number, end: number) => void;
  currentTime?: number;
  disabled?: boolean;
}) {
  const trackRef = useRef<HTMLDivElement>(null);
  // Keep the latest values in refs so the window listeners always read fresh
  // data without being re-registered on every render.
  const latest = useRef({ duration, start, end, onChange, disabled });
  latest.current = { duration, start, end, onChange, disabled };

  const pct = (t: number) =>
    duration > 0 ? Math.min(100, Math.max(0, (t / duration) * 100)) : 0;

  const toTime = (clientX: number): number => {
    const el = trackRef.current;
    const d = latest.current.duration;
    if (!el || d <= 0) return 0;
    const rect = el.getBoundingClientRect();
    const frac = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    return frac * d;
  };

  function applyHandle(which: "start" | "end", clientX: number) {
    const cur = latest.current;
    const d = cur.duration;
    if (d <= 0) return;
    const minGap = Math.min(0.5, Math.max(0.05, d / 20));
    const t = toTime(clientX);
    if (which === "start") {
      cur.onChange(Math.max(0, Math.min(t, cur.end - minGap)), cur.end);
    } else {
      cur.onChange(cur.start, Math.min(d, Math.max(t, cur.start + minGap)));
    }
  }

  function beginDrag(e: ReactPointerEvent<HTMLDivElement>) {
    if (disabled) return;
    e.preventDefault();

    // Pick the handle nearest to the press point. Clicking anywhere on the
    // track immediately moves that handle there.
    const t = toTime(e.clientX);
    const which: "start" | "end" =
      Math.abs(t - start) <= Math.abs(t - end) ? "start" : "end";
    applyHandle(which, e.clientX);

    const onMove = (ev: PointerEvent) => applyHandle(which, ev.clientX);
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
  }

  return (
    <div
      ref={trackRef}
      role="group"
      aria-label="loop range"
      onPointerDown={beginDrag}
      className={`relative h-9 w-full select-none rounded-md bg-neutral-900 ${
        disabled ? "opacity-50" : "cursor-ew-resize touch-none"
      }`}
    >
      <div className="absolute inset-0 rounded-md bg-neutral-900" />

      {/* selection region */}
      <div
        className="pointer-events-none absolute top-0 h-full rounded-md border border-dota-accent/60 bg-dota-accent/20"
        style={{ left: `${pct(start)}%`, width: `${pct(Math.max(start, end)) - pct(start)}%` }}
      />

      {/* playhead */}
      {currentTime !== undefined && (
        <div
          className="pointer-events-none absolute top-0 h-full w-0.5 bg-white/70"
          style={{ left: `${pct(currentTime)}%` }}
        />
      )}

      {/* start handle */}
      <div
        className="pointer-events-none absolute top-0 flex h-full w-7 -translate-x-1/2 items-center justify-center"
        style={{ left: `${pct(start)}%` }}
      >
        <div className="h-full w-1.5 rounded bg-dota-accent shadow" />
        <div className="absolute top-1 h-3.5 w-3.5 rounded-full border border-white/70 bg-dota-accent shadow" />
      </div>

      {/* end handle */}
      <div
        className="pointer-events-none absolute top-0 flex h-full w-7 -translate-x-1/2 items-center justify-center"
        style={{ left: `${pct(end)}%` }}
      >
        <div className="h-full w-1.5 rounded bg-dota-accent shadow" />
        <div className="absolute top-1 h-3.5 w-3.5 rounded-full border border-white/70 bg-dota-accent shadow" />
      </div>
    </div>
  );
}
