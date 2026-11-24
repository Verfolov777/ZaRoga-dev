import { useEffect, useState } from "react";
import { useI18n } from "./i18n";
import { useNavStore, type Page } from "./store/nav";
import {
  detectDota,
  getProcessState,
  checkFfmpeg,
} from "./lib/ipc";
import type { DotaInstallInfo, FfmpegStatus, ProcessState } from "./types/ipc";
import { IconCreate, IconLibrary, IconSettings } from "./components/icons";
import ToastHost from "./components/Toast";
import UpdateBanner from "./components/UpdateBanner";
import { useUpdaterStore } from "./store/updater";
import Create from "./pages/Create";
import Library from "./pages/Library";
import Settings from "./pages/Settings";

const NAV_ITEMS: { page: Page; icon: typeof IconCreate; labelKey: string }[] = [
  { page: "create", icon: IconCreate, labelKey: "nav.create" },
  { page: "library", icon: IconLibrary, labelKey: "nav.library" },
  { page: "settings", icon: IconSettings, labelKey: "nav.settings" },
];

function StatusDot({ color }: { color: string }) {
  return <span className="h-2 w-2 rounded-full" style={{ backgroundColor: color }} />;
}

function StatusChip({
  label,
  color,
}: {
  label: string;
  color: "green" | "red" | "amber" | "neutral";
}) {
  const dotColor =
    color === "green"
      ? "#34d399"
      : color === "red"
        ? "#f87171"
        : color === "amber"
          ? "#fbbf24"
          : "#6b7280";
  return (
    <span className="inline-flex items-center gap-1.5 rounded-full border border-neutral-800 bg-neutral-900 px-2.5 py-1 text-xs text-neutral-300">
      <StatusDot color={dotColor} />
      {label}
    </span>
  );
}

export default function App() {
  const { t } = useI18n();
  const page = useNavStore((s) => s.page);
  const setPage = useNavStore((s) => s.setPage);

  const [dotaInfo, setDotaInfo] = useState<DotaInstallInfo | null>(null);
  const [process, setProcess] = useState<ProcessState | null>(null);
  const [ffmpeg, setFfmpeg] = useState<FfmpegStatus | null>(null);
  const appVersion = useUpdaterStore((s) => s.currentVersion);
  const initUpdater = useUpdaterStore((s) => s.init);
  const checkForUpdates = useUpdaterStore((s) => s.check);

  useEffect(() => {
    void initUpdater();
  }, [initUpdater]);

  useEffect(() => {
    const enabled = () => localStorage.getItem("zaroga.auto_update") !== "false";
    if (!enabled()) return;

    const first = window.setTimeout(() => {
      if (enabled()) void checkForUpdates({ silent: true });
    }, 3000);
    const interval = window.setInterval(
      () => {
        if (enabled()) void checkForUpdates({ silent: true });
      },
      6 * 60 * 60 * 1000,
    );

    return () => {
      window.clearTimeout(first);
      window.clearInterval(interval);
    };
  }, [checkForUpdates]);

  useEffect(() => {
    let cancelled = false;
    const refresh = async () => {
      try {
        const [d, p, f] = await Promise.all([
          detectDota(),
          getProcessState(),
          checkFfmpeg(),
        ]);
        if (!cancelled) {
          setDotaInfo(d);
          setProcess(p);
          setFfmpeg(f);
        }
      } catch {
        /* status refresh failures are non-fatal */
      }
    };
    void refresh();
    // Status is informational; poll infrequently to avoid re-running the
    // (cached) backend detection every few seconds.
    const id = window.setInterval(refresh, 30000);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, []);

  let dotaLabel: string;
  let dotaColor: "green" | "red" | "amber" | "neutral";
  if (!dotaInfo) {
    dotaLabel = "…";
    dotaColor = "neutral";
  } else if (!dotaInfo.found) {
    dotaLabel = t("status.dota.missing");
    dotaColor = "red";
  } else if (process?.dota_running) {
    dotaLabel = t("status.dota.running");
    dotaColor = "amber";
  } else {
    dotaLabel = t("status.dota.installed");
    dotaColor = "green";
  }

  const ffmpegLabel = !ffmpeg
    ? "…"
    : ffmpeg.available
      ? t("status.ffmpeg.ready")
      : t("status.ffmpeg.missing");
  const ffmpegColor: "green" | "red" | "amber" | "neutral" = !ffmpeg
    ? "neutral"
    : ffmpeg.available
      ? "green"
      : "red";

  return (
    <div className="flex h-full">
      {/* Sidebar */}
      <aside className="flex w-56 shrink-0 flex-col border-r border-neutral-800 bg-dota-panel">
        <div className="flex items-center gap-2.5 px-5 py-5">
          <div className="flex h-8 w-8 items-center justify-center rounded bg-dota-red text-sm font-bold text-white">
            Z
          </div>
          <div>
            <p className="text-sm font-semibold leading-tight text-neutral-100">
              {t("app.title")}
            </p>
            <p className="text-[11px] leading-tight text-neutral-500">{t("app.tagline")}</p>
          </div>
        </div>

        <nav className="flex flex-1 flex-col gap-1 px-3">
          {NAV_ITEMS.map(({ page: p, icon: Icon, labelKey }) => (
            <button
              key={p}
              type="button"
              onClick={() => setPage(p)}
              className={`flex items-center gap-3 rounded-md px-3 py-2.5 text-sm transition-colors ${
                page === p
                  ? "bg-dota-red/15 text-neutral-100"
                  : "text-neutral-400 hover:bg-neutral-800 hover:text-neutral-200"
              }`}
            >
              <Icon size={18} className={page === p ? "text-dota-red" : ""} />
              {t(labelKey)}
            </button>
          ))}
        </nav>

        <div className="px-5 py-4 text-[11px] text-neutral-600">
          v{appVersion ?? "0.5.2"}
        </div>
      </aside>

      {/* Main */}
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex items-center justify-between border-b border-neutral-800 px-8 py-3">
          <span className="text-sm text-neutral-400">{t("app.tagline")}</span>
          <div className="flex items-center gap-2">
            <StatusChip label={dotaLabel} color={dotaColor} />
            <StatusChip label={ffmpegLabel} color={ffmpegColor} />
          </div>
        </header>

        <UpdateBanner />

        <main className="min-h-0 flex-1 overflow-hidden">
          {page === "create" && <Create />}
          {page === "library" && (
            <div className="h-full overflow-y-auto px-8 py-6">
              <Library />
            </div>
          )}
          {page === "settings" && (
            <div className="h-full overflow-y-auto px-8 py-6">
              <Settings />
            </div>
          )}
        </main>
      </div>

      <ToastHost />
    </div>
  );
}
