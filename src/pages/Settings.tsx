import { useEffect, useState } from "react";
import { useI18n, LANGUAGES } from "../i18n";
import { toast } from "../store/toast";
import { useUpdaterStore } from "../store/updater";
import {
  checkFfmpeg,
  installFfmpeg,
  getAppPaths,
  uninstallBackground,
  onProgress,
} from "../lib/ipc";
import type { AppPaths, FfmpegStatus } from "../types/ipc";
import { errorMessage, isDotaRunningError } from "../components/util";
import { Button, Panel, SectionHeader, Toggle } from "../components/ui";
import { IconCheck, IconDownload, IconWarning } from "../components/icons";

const AUTO_UPDATE_KEY = "zaroga.auto_update";

function readAutoUpdate(): boolean {
  try {
    return localStorage.getItem(AUTO_UPDATE_KEY) !== "false";
  } catch {
    return true;
  }
}

export default function Settings() {
  const { t, lang, setLang } = useI18n();

  const [ffmpeg, setFfmpeg] = useState<FfmpegStatus | null>(null);
  const [installing, setInstalling] = useState(false);
  const [ffmpegProgress, setFfmpegProgress] = useState<number | null>(null);
  const [paths, setPaths] = useState<AppPaths | null>(null);
  const [autoUpdate, setAutoUpdate] = useState(readAutoUpdate);

  const updateStatus = useUpdaterStore((s) => s.status);
  const update = useUpdaterStore((s) => s.update);
  const updateError = useUpdaterStore((s) => s.error);
  const updateProgress = useUpdaterStore((s) => s.progress);
  const currentVersion = useUpdaterStore((s) => s.currentVersion);
  const checkForUpdates = useUpdaterStore((s) => s.check);
  const installUpdate = useUpdaterStore((s) => s.install);

  const checking = updateStatus === "checking";
  const installingUpdate =
    updateStatus === "downloading" || updateStatus === "installing";

  useEffect(() => {
    void useUpdaterStore.getState().init();
    void checkFfmpeg().then(setFfmpeg).catch(() => {});
    void getAppPaths().then(setPaths).catch(() => {});
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void onProgress((e) => {
      if (cancelled || e.stage !== "ffmpeg_install") return;
      setFfmpegProgress(Math.min(100, e.percent));
    }).then((fn) => {
      if (cancelled) fn();
      else unlisten = fn;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    try {
      localStorage.setItem(AUTO_UPDATE_KEY, String(autoUpdate));
    } catch {
      /* ignore */
    }
  }, [autoUpdate]);

  async function doInstallFfmpeg() {
    setInstalling(true);
    setFfmpegProgress(0);
    try {
      await installFfmpeg();
      const status = await checkFfmpeg();
      setFfmpeg(status);
      toast("success", t("settings.ffmpeg.available"));
    } catch (e) {
      toast("error", errorMessage(e));
    } finally {
      setInstalling(false);
      setFfmpegProgress(null);
    }
  }

  async function doCheckUpdates() {
    await checkForUpdates();
  }

  async function doCleanDota() {
    try {
      await uninstallBackground();
      toast("success", t("settings.clean.done"));
    } catch (e) {
      if (isDotaRunningError(e)) toast("error", t("build.dotaRunning"));
      else toast("error", errorMessage(e));
    }
  }

  const pathRows: { label: string; value: string }[] = paths
    ? [
        { label: t("settings.paths.backgrounds"), value: paths.backgrounds_dir },
        { label: t("settings.paths.settings"), value: paths.settings_dir },
        { label: t("settings.paths.logs"), value: paths.logs_dir },
        { label: t("settings.paths.temp"), value: paths.temp_dir },
        { label: t("settings.paths.projects"), value: paths.projects_dir },
      ]
    : [];

  return (
    <div className="mx-auto max-w-3xl space-y-5">
      <SectionHeader title={t("settings.title")} helpTopic="settings" helpTitle={t("settings.title")} />

      {/* FFmpeg */}
      <Panel className="p-5">
        <div className="mb-3 flex items-center gap-2">
          {ffmpeg?.available ? (
            <IconCheck size={18} className="text-emerald-400" />
          ) : (
            <IconWarning size={18} className="text-red-400" />
          )}
          <h2 className="text-base font-semibold text-neutral-100">{t("settings.ffmpeg.title")}</h2>
        </div>

        {ffmpeg ? (
          <div className="mb-3 text-sm text-neutral-400">
            {ffmpeg.available ? (
              <span>
                {t("settings.ffmpeg.available")}
                {ffmpeg.version && (
                  <span className="text-neutral-500"> · {t("settings.ffmpeg.version")} {ffmpeg.version}</span>
                )}
              </span>
            ) : (
              <span className="text-red-300">{t("settings.ffmpeg.missing")}</span>
            )}
          </div>
        ) : (
          <p className="mb-3 text-sm text-neutral-500">{t("common.loading")}</p>
        )}

        {installing && ffmpegProgress != null && (
          <div className="mb-3">
            <div className="mb-1 flex justify-between text-xs text-neutral-400">
              <span>{t("settings.ffmpeg.installing")}</span>
              <span>{Math.round(ffmpegProgress)}%</span>
            </div>
            <div className="h-2 overflow-hidden rounded-full bg-neutral-800">
              <div
                className="h-full rounded-full bg-dota-red transition-all"
                style={{ width: `${ffmpegProgress}%` }}
              />
            </div>
          </div>
        )}

        {!ffmpeg?.available && (
          <Button variant="primary" loading={installing} onClick={() => void doInstallFfmpeg()}>
            {installing ? t("settings.ffmpeg.installing") : t("settings.ffmpeg.install")}
          </Button>
        )}
      </Panel>

      {/* Language */}
      <Panel className="p-5">
        <h2 className="mb-3 text-base font-semibold text-neutral-100">
          {t("settings.language.title")}
        </h2>
        <div className="flex flex-wrap gap-2">
          {LANGUAGES.map((l) => (
            <Button
              key={l.code}
              variant={lang === l.code ? "primary" : "secondary"}
              size="sm"
              onClick={() => setLang(l.code)}
            >
              {l.label}
            </Button>
          ))}
        </div>
      </Panel>

      {/* Updates */}
      <Panel className="p-5">
        <div className="mb-3 flex items-center justify-between">
          <h2 className="text-base font-semibold text-neutral-100">{t("settings.updates.title")}</h2>
          <Button loading={checking} onClick={() => void doCheckUpdates()}>
            {checking ? t("settings.updates.checking") : t("settings.updates.check")}
          </Button>
        </div>

        <Toggle checked={autoUpdate} onChange={setAutoUpdate} label={t("settings.updates.auto")} />

        {updateStatus === "error" && (
          <div className="mt-4 space-y-1 rounded-md border border-red-500/30 bg-red-500/5 p-3.5 text-sm">
            <p className="font-medium text-red-400">{t("settings.updates.error")}</p>
            {updateError && (
              <p className="break-words text-xs text-neutral-400">{updateError}</p>
            )}
          </div>
        )}

        {(update || updateStatus === "up-to-date") && (
          <div className="mt-4 space-y-2 rounded-md border border-neutral-800 bg-neutral-900 p-3.5 text-sm">
            {update ? (
              <p className="font-medium text-dota-accent">{t("settings.updates.available")}</p>
            ) : (
              <p className="font-medium text-emerald-400">{t("settings.updates.upToDate")}</p>
            )}
            <p className="text-neutral-400">
              {t("settings.updates.current")}:{" "}
              <span className="text-neutral-200">
                {currentVersion ?? update?.currentVersion ?? "…"}
              </span>
              {update && (
                <>
                  {" · "}
                  {t("settings.updates.latest")}:{" "}
                  <span className="text-neutral-200">{update.version}</span>
                </>
              )}
            </p>
            {update?.body && (
              <div>
                <p className="text-xs uppercase tracking-wide text-neutral-500">
                  {t("settings.updates.notes")}
                </p>
                <p className="whitespace-pre-wrap text-neutral-300">{update.body}</p>
              </div>
            )}
            {update && (
              <div className="space-y-2 pt-1">
                <Button
                  size="sm"
                  variant="primary"
                  loading={installingUpdate}
                  disabled={installingUpdate}
                  onClick={() => void installUpdate()}
                >
                  <IconDownload size={14} />
                  {installingUpdate
                    ? `${t("settings.updates.downloading")}${
                        updateProgress != null ? ` ${updateProgress}%` : ""
                      }`
                    : t("settings.updates.download")}
                </Button>
                {installingUpdate && updateProgress != null && (
                  <div className="h-1.5 w-full overflow-hidden rounded bg-neutral-800">
                    <div
                      className="h-full bg-dota-accent transition-all"
                      style={{ width: `${updateProgress}%` }}
                    />
                  </div>
                )}
                <p className="text-xs text-neutral-500">
                  {t("settings.updates.installHint")}
                </p>
              </div>
            )}
          </div>
        )}
      </Panel>

      {/* App paths */}
      <Panel className="p-5">
        <div className="mb-3 flex items-center gap-2">
          <h2 className="text-base font-semibold text-neutral-100">{t("settings.paths.title")}</h2>
          <span className="rounded bg-neutral-800 px-2 py-0.5 text-[11px] text-neutral-400">
            {paths?.portable ? t("settings.paths.portable") : t("settings.paths.standard")}
          </span>
        </div>
        {pathRows.length > 0 ? (
          <ul className="space-y-1.5">
            {pathRows.map((row) => (
              <li key={row.label} className="flex flex-col gap-0.5 sm:flex-row sm:items-baseline sm:gap-3">
                <span className="w-28 shrink-0 text-xs text-neutral-500">{row.label}</span>
                <code className="break-all text-xs text-neutral-300">{row.value}</code>
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-sm text-neutral-500">{t("common.loading")}</p>
        )}
      </Panel>

      {/* Restore Dota */}
      <Panel className="p-5">
        <h2 className="mb-1 text-base font-semibold text-neutral-100">{t("settings.clean.title")}</h2>
        <p className="mb-3 text-sm text-neutral-400">{t("settings.clean.description")}</p>
        <Button variant="danger" onClick={() => void doCleanDota()}>
          {t("settings.clean.action")}
        </Button>
      </Panel>
    </div>
  );
}
