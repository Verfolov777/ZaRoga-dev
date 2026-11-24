import { useEffect, useState } from "react";
import { useI18n } from "../../i18n";
import { useWizardStore, currentSourcePath, eventTracks } from "../../store/wizard";
import type {
  AppPaths,
  MenuMode,
  ProgressEvent,
  Recipe,
  SaveBackgroundRequest,
} from "../../types/ipc";
import {
  getAppPaths,
  encodeBackground,
  mixAudio,
  buildVpk,
  saveBackground,
  installBackground,
  startFramePipe,
  writeFrames,
  finishFramePipe,
  onProgress,
} from "../../lib/ipc";
import { captureSceneFrames } from "../../scenes";
import {
  joinPath,
  slugify,
  stemName,
  errorMessage,
  isDotaRunningError,
  formatSeconds,
  encodeResolutionFor,
} from "../../components/util";
import { Button, Panel, SegmentedControl, SectionHeader, Toggle } from "../../components/ui";
import { IconCheck, IconWarning } from "../../components/icons";

type Phase = "idle" | "building" | "done" | "error";

const STAGE_KEYS: Record<string, string> = {
  encode: "build.stage.encode",
  loop_search: "build.stage.loop_search",
  vpk: "build.stage.vpk",
  install: "build.stage.install",
  render: "build.stage.render",
  ffmpeg_install: "build.stage.ffmpeg_install",
  audio_mix: "build.stage.audio_mix",
};

export default function StepBuild() {
  const { t } = useI18n();

  const name = useWizardStore((s) => s.name);
  const setName = useWizardStore((s) => s.setName);
  const sourceKind = useWizardStore((s) => s.sourceKind);
  const scene = useWizardStore((s) => s.scene);
  const aspect = useWizardStore((s) => s.aspect);
  const quality = useWizardStore((s) => s.quality);
  const encodeSettings = useWizardStore((s) => s.encodeSettings);
  const menuMode = useWizardStore((s) => s.menuMode);
  const setMenuMode = useWizardStore((s) => s.setMenuMode);
  const loopStart = useWizardStore((s) => s.loopStart);
  const loopEnd = useWizardStore((s) => s.loopEnd);
  const loopResult = useWizardStore((s) => s.loopResult);
  const audio = useWizardStore((s) => s.audio);
  const theme = useWizardStore((s) => s.theme);

  const [install, setInstall] = useState(true);
  const [phase, setPhase] = useState<Phase>("idle");
  const [progress, setProgress] = useState<ProgressEvent | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dotaRunning, setDotaRunning] = useState(false);
  const [vpkPath, setVpkPath] = useState<string | null>(null);

  // Prefill a default name from the selected source.
  useEffect(() => {
    if (name) return;
    if (sourceKind === "scene") {
      setName(scene.name);
      return;
    }
    const src = currentSourcePath(useWizardStore.getState());
    if (src) setName(stemName(src));
  }, [name, sourceKind, scene.name, setName]);

  // Subscribe to backend progress events for the duration of this step.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void onProgress((e) => {
      if (!cancelled) setProgress(e);
    }).then((fn) => {
      if (cancelled) fn();
      else unlisten = fn;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  async function renderScene(paths: AppPaths): Promise<string> {
    const [width, height] = encodeResolutionFor(aspect, quality, encodeSettings);
    const outputPath = joinPath(paths.temp_dir, "zaroga-scene.webm");
    const fps = encodeSettings.fps > 0 ? encodeSettings.fps : 30;
    const duration = scene.period;
    const pipeId = await startFramePipe({
      scene,
      fps,
      duration_secs: duration,
      width,
      height,
      output_path: outputPath,
    });
    await captureSceneFrames(scene, {
      fps,
      duration_secs: duration,
      width,
      height,
      onFrame: async (rgba) => {
        await writeFrames(pipeId, rgba);
      },
    });
    const result = await finishFramePipe(pipeId);
    return result || outputPath;
  }

  async function runBuild() {
    setPhase("building");
    setError(null);
    setDotaRunning(false);
    setProgress(null);
    setVpkPath(null);
    try {
      const paths = await getAppPaths();
      const slug = slugify(name || "background");
      const state = useWizardStore.getState();

      let videoFile: string;
      if (sourceKind === "scene") {
        videoFile = await renderScene(paths);
      } else {
        const src = currentSourcePath(state);
        if (!src) throw new Error(t("loop.noVideo"));
        const output = joinPath(paths.temp_dir, "zaroga-bg.webm");
        await encodeBackground({
          input_path: src,
          output_path: output,
          aspect,
          quality,
          start: loopStart,
          end: loopEnd,
          crossfade_secs: loopResult?.crossfade_secs ?? 0,
          strip_audio: true,
          settings: encodeSettings,
        });
        videoFile = output;
      }

      // Mix audio per game event (honors volume / fades / normalize / crossfade).
      const hasAudio = audio.events.some((e) => eventTracks(e).length > 0);
      const audioFiles = hasAudio
        ? await mixAudio(audio, joinPath(paths.temp_dir, "audio"))
        : [];

      const outputDir = joinPath(paths.backgrounds_dir, slug);
      const built = await buildVpk({
        output_dir: outputDir,
        video_file: videoFile,
        theme,
        audio_files: audioFiles,
        menu_mode: menuMode,
      });
      setVpkPath(built.vpk_path);

      // Persist a library record (recipe + preview) for the Library screen.
      const recipe: Recipe = {
        version: 1,
        name,
        source:
          sourceKind === "scene"
            ? { kind: "scene" }
            : sourceKind === "workshop"
              ? {
                  kind: "workshop",
                  workshop_id: state.workshopItem?.id ?? "",
                  file: state.workshopSourcePath,
                  sha256: null,
                }
              : {
                  kind: "local_file",
                  path: state.videoPath,
                  sha256: null,
                  size: null,
                },
        loop_range:
          sourceKind === "scene"
            ? null
            : (loopResult ?? {
                start: loopStart,
                end: loopEnd,
                score: 0,
                seamless: false,
                crossfade_secs: 0,
              }),
        aspect,
        quality,
        settings: encodeSettings,
        menu_mode: menuMode,
        theme,
        audio,
        scene: sourceKind === "scene" ? scene : null,
      };

      const saveReq: SaveBackgroundRequest = {
        id: slug,
        name,
        vpk_path: built.vpk_path,
        preview_path: videoFile,
        aspect,
        quality,
        recipe,
      };
      await saveBackground(saveReq);

      if (install) {
        await installBackground({
          background_id: slug,
          vpk_path: built.vpk_path,
          target_lang: null,
        });
      }

      setPhase("done");
    } catch (e) {
      setError(errorMessage(e));
      setDotaRunning(isDotaRunningError(e));
      setPhase("error");
    }
  }

  const sourceLabel =
    sourceKind === "scene"
      ? t("build.source.scene")
      : sourceKind === "workshop"
        ? t("build.source.workshop")
        : t("build.source.video");

  const aspectLabel = aspect === "r21x9" ? "21:9" : aspect === "r32x9" ? "32:9" : "16:9";
  const qualityLabel =
    quality === "high" ? t("loop.quality.high") : t("loop.quality.balanced");
  const trackCount = audio.events.reduce((n, e) => n + eventTracks(e).length, 0);

  function stageLabel(stage: string): string {
    const key = STAGE_KEYS[stage];
    if (key) {
      const s = t(key);
      if (s !== key) return s;
    }
    return stage;
  }

  return (
    <div className="mx-auto max-w-3xl">
      <SectionHeader
        title={t("build.title")}
        subtitle={t("build.subtitle")}
        helpTopic="build"
        helpTitle={t("build.title")}
      />

      {dotaRunning && (
        <div className="mb-4 flex items-start gap-3 rounded-md border border-red-500/50 bg-red-950/40 p-3.5">
          <IconWarning size={18} className="mt-0.5 shrink-0 text-red-400" />
          <p className="text-sm text-red-200">{t("build.dotaRunning")}</p>
        </div>
      )}

      <Panel className="space-y-5 p-5">
        {/* Name */}
        <div>
          <label className="mb-1.5 block text-sm font-medium text-neutral-200">
            {t("build.name")}
          </label>
          <input
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            disabled={phase === "building"}
            className="w-full rounded-md border border-neutral-700 bg-neutral-900 px-3 py-2 text-sm text-neutral-100 focus:border-dota-accent focus:outline-none disabled:opacity-50"
          />
        </div>

        {/* Summary */}
        <dl className="grid grid-cols-2 gap-x-6 gap-y-2 text-sm">
          <div className="flex justify-between border-b border-neutral-800 py-1.5">
            <dt className="text-neutral-500">{t("build.source")}</dt>
            <dd className="text-neutral-200">{sourceLabel}</dd>
          </div>
          <div className="flex justify-between border-b border-neutral-800 py-1.5">
            <dt className="text-neutral-500">{t("build.aspect")}</dt>
            <dd className="text-neutral-200">{aspectLabel}</dd>
          </div>
          <div className="flex justify-between border-b border-neutral-800 py-1.5">
            <dt className="text-neutral-500">{t("build.quality")}</dt>
            <dd className="text-neutral-200">{qualityLabel}</dd>
          </div>
          <div className="flex justify-between border-b border-neutral-800 py-1.5">
            <dt className="text-neutral-500">{t("build.theme")}</dt>
            <dd className="text-neutral-200">
              {theme.enabled ? t("build.theme.on") : t("build.theme.off")}
            </dd>
          </div>
          {sourceKind !== "scene" && (
            <div className="flex justify-between border-b border-neutral-800 py-1.5">
              <dt className="text-neutral-500">{t("build.loop")}</dt>
              <dd className="text-neutral-200">
                {formatSeconds(loopStart)} – {formatSeconds(loopEnd)}
              </dd>
            </div>
          )}
          <div className="flex justify-between border-b border-neutral-800 py-1.5">
            <dt className="text-neutral-500">{t("build.audio")}</dt>
            <dd className="text-neutral-200">{t("audio.trackCount", { count: trackCount })}</dd>
          </div>
        </dl>

        <div>
          <p className="mb-2 text-sm font-medium text-neutral-200">{t("build.menu")}</p>
          <SegmentedControl<MenuMode>
            value={menuMode}
            options={[
              { value: "events", label: t("build.menu.events") },
              { value: "without_events", label: t("build.menu.without_events") },
              { value: "cinema", label: t("build.menu.cinema") },
            ]}
            onChange={setMenuMode}
          />
          <p className="mt-1.5 max-w-md text-xs text-neutral-500">{t("build.menu.hint")}</p>
        </div>

        <Toggle
          checked={install}
          onChange={setInstall}
          label={t("build.install")}
          disabled={phase === "building"}
        />

        {/* Progress */}
        {phase === "building" && (
          <div>
            <div className="mb-1.5 flex items-center justify-between text-xs">
              <span className="text-neutral-300">
                {progress ? stageLabel(progress.stage) : t("build.building")}
              </span>
              <span className="text-neutral-400">
                {progress ? Math.round(progress.percent) : 0}%
              </span>
            </div>
            <div className="h-2 overflow-hidden rounded-full bg-neutral-800">
              <div
                className="h-full rounded-full bg-dota-red transition-all"
                style={{ width: `${progress ? Math.min(100, progress.percent) : 0}%` }}
              />
            </div>
            {progress?.message && (
              <p className="mt-1 truncate text-xs text-neutral-500">{progress.message}</p>
            )}
          </div>
        )}

        {/* Result states */}
        {phase === "done" && (
          <div className="flex items-start gap-3 rounded-md border border-emerald-500/40 bg-emerald-950/30 p-3.5">
            <IconCheck size={18} className="mt-0.5 shrink-0 text-emerald-400" />
            <div>
              <p className="text-sm font-medium text-emerald-200">{t("build.done")}</p>
              {install && <p className="text-xs text-emerald-300/80">{t("build.installSuccess")}</p>}
              {vpkPath && (
                <p className="mt-1 break-all font-mono text-[11px] text-neutral-500">{vpkPath}</p>
              )}
            </div>
          </div>
        )}
        {phase === "error" && !dotaRunning && (
          <div className="flex items-start gap-3 rounded-md border border-red-500/50 bg-red-950/40 p-3.5">
            <IconWarning size={18} className="mt-0.5 shrink-0 text-red-400" />
            <div>
              <p className="text-sm font-medium text-red-200">{t("build.failed")}</p>
              <p className="mt-1 break-words text-xs text-red-300/80">{error}</p>
            </div>
          </div>
        )}

        <div className="flex justify-end">
          <Button
            variant="primary"
            size="lg"
            loading={phase === "building"}
            onClick={() => void runBuild()}
          >
            {phase === "building" ? t("build.building") : t("build.start")}
          </Button>
        </div>
      </Panel>
    </div>
  );
}
