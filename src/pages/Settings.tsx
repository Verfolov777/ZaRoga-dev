import { useEffect, useState } from "react";
import { useI18n, LANGUAGES } from "../i18n";
import { toast } from "../store/toast";
import {
  checkFfmpeg,
  installFfmpeg,
  getAppPaths,
  uninstallBackground,
  checkUpdates,
  onProgress,
} from "../lib/ipc";
import type { AppPaths, FfmpegStatus, UpdateInfo } from "../types/ipc";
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
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [checking, setChecking] = useState(false);
  const [autoUpdate, setAutoUpdate] = useState(readAutoUpdate);

  useEffect(() => {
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
    setChecking(true);
    try {
      setUpdateInfo(await checkUpdates());
    } catch (e) {
      toast("error", errorMessage(e));
    } finally {
      setChecking(false);
    }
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

        {updateInfo && (
          <div className="mt-4 space-y-2 rounded-md border border-neutral-800 bg-neutral-900 p-3.5 text-sm">
            {updateInfo.update_available ? (
              <p className="font-medium text-dota-accent">{t("settings.updates.available")}</p>
            ) : (
              <p className="font-medium text-emerald-400">{t("settings.updates.upToDate")}</p>
            )}
            <p className="text-neutral-400">
              {t("settings.updates.current")}:{" "}
              <span className="text-neutral-200">{updateInfo.current_version}</span>
              {" · "}
              {t("settings.updates.latest")}:{" "}
              <span className="text-neutral-200">{updateInfo.latest_version}</span>
            </p>
            {updateInfo.notes && (
              <div>
                <p className="text-xs uppercase tracking-wide text-neutral-500">
                  {t("settings.updates.notes")}
                </p>
                <p className="whitespace-pre-wrap text-neutral-300">{updateInfo.notes}</p>
              </div>
            )}
            {updateInfo.update_available && updateInfo.download_url && (
              <Button size="sm" variant="primary" onClick={() => window.open(updateInfo.download_url!)}>
                <IconDownload size={14} />
                {t("settings.updates.download")}
              </Button>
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
