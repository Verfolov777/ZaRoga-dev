// Dota 2 main-menu mock overlay. Draws the menu skeleton as semi-transparent
// shapes so the user can see which regions the in-game UI will cover. Colors
// reflect the user's UiTheme (live) or the default palette when disabled.

import type { UiTheme } from "../types/ipc";

function rgba(hex: string, alpha: number): string {
  const h = hex.replace("#", "");
  const full = h.length === 3 ? h.split("").map((c) => c + c).join("") : h;
  const n = parseInt(full, 16);
  if (Number.isNaN(n)) return hex;
  const r = (n >> 16) & 255;
  const g = (n >> 8) & 255;
  const b = n & 255;
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

const DEFAULT_PLAY = "#D32F2F";
const DEFAULT_TOP = "#0E0F13";
const DEFAULT_PANEL = "#171A21";

export default function DotaMenuMock({
  theme,
  className = "",
}: {
  theme: UiTheme;
  className?: string;
}) {
  const play = theme.enabled && theme.play_button ? theme.play_button : DEFAULT_PLAY;
  const top = theme.enabled && theme.top_bar ? theme.top_bar : DEFAULT_TOP;
  const panel = theme.enabled && theme.match_panel ? theme.match_panel : DEFAULT_PANEL;

  return (
    <div
      className={`pointer-events-none absolute inset-0 overflow-hidden ${className}`}
      aria-hidden="true"
    >
      {/* Top bar */}
      <div
        className="absolute inset-x-0 top-0 flex h-[11%] items-center gap-2 px-4"
        style={{ backgroundColor: rgba(top, 0.78) }}
      >
        <div
          className="h-5 w-5 rounded-sm"
          style={{ backgroundColor: rgba(play, 0.9) }}
        />
        <span className="text-[10px] font-semibold uppercase tracking-widest text-white/70">
          DOTA 2
        </span>
        <div className="ml-4 flex gap-2">
          {[0, 1, 2, 3].map((i) => (
            <div
              key={i}
              className="h-4 w-12 rounded-sm bg-white/15"
              style={{ opacity: 0.9 }}
            />
          ))}
        </div>
        <div className="ml-auto flex items-center gap-2">
          <div className="h-5 w-5 rounded-full bg-white/20" />
          <div className="h-5 w-5 rounded-full bg-white/10" />
        </div>
      </div>

      {/* Left profile card */}
      <div
        className="absolute left-4 top-[17%] h-[34%] w-[24%] rounded-md border border-white/10 p-3"
        style={{ backgroundColor: rgba(panel, 0.72) }}
      >
        <div className="flex items-center gap-2">
          <div className="flex h-12 w-12 items-center justify-center rounded-full bg-white/15 text-lg text-white/40">
            🙂
          </div>
          <div className="flex-1 space-y-1.5">
            <div className="h-3 w-3/4 rounded bg-white/25" />
            <div className="h-2 w-1/2 rounded bg-white/15" />
          </div>
        </div>
        <div className="mt-3 flex items-center gap-2">
          <div
            className="h-4 w-4 rounded-sm"
            style={{ backgroundColor: rgba(play, 0.9) }}
          />
          <div className="h-2 w-16 rounded bg-white/20" />
        </div>
        <div className="mt-2 space-y-1.5">
          <div className="h-2 w-full rounded bg-white/10" />
          <div className="h-2 w-5/6 rounded bg-white/10" />
          <div className="h-2 w-2/3 rounded bg-white/10" />
        </div>
      </div>

      {/* Bottom-left Play button panel */}
      <div
        className="absolute bottom-[6%] left-4 flex h-[16%] w-[28%] items-center justify-center rounded-md border border-white/10"
        style={{ backgroundColor: rgba(play, 0.82) }}
      >
        <span className="text-base font-bold uppercase tracking-widest text-white">
          Play
        </span>
      </div>

      {/* Bottom-right news / panels */}
      <div className="absolute bottom-[6%] right-4 flex h-[26%] w-[18%] flex-col gap-2">
        <div
          className="flex-1 rounded-md border border-white/10"
          style={{ backgroundColor: rgba(panel, 0.72) }}
        />
        <div
          className="h-[38%] rounded-md border border-white/10"
          style={{ backgroundColor: rgba(panel, 0.6) }}
        />
      </div>
    </div>
  );
}
