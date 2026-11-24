import { useState } from "react";
import { useI18n } from "../../i18n";
import {
  useWizardStore,
  currentSourcePath,
  type SourceKind,
} from "../../store/wizard";
import type { WorkshopItem } from "../../types/ipc";
import { SCENE_PRESETS } from "../../types/scene";
import {
  pickVideoFile,
  probeVideo,
  scanWorkshop,
  getWorkshopSource,
  findBestLoop,
} from "../../lib/ipc";
import { useAsync, useToastOnError } from "../../components/useAsync";
import { toast } from "../../store/toast";
import { mediaSrc, formatDuration, basename } from "../../components/util";
import {
  Button,
  Panel,
  SegmentedControl,
  SectionHeader,
  EmptyState,
} from "../../components/ui";
import ScenePreview from "../../components/ScenePreview";

export default function StepSource() {
  const { t } = useI18n();

  const sourceKind = useWizardStore((s) => s.sourceKind);
  const setSourceKind = useWizardStore((s) => s.setSourceKind);
  const videoPath = useWizardStore((s) => s.videoPath);
  const videoProbe = useWizardStore((s) => s.videoProbe);
  const setVideo = useWizardStore((s) => s.setVideo);
  const workshopItems = useWizardStore((s) => s.workshopItems);
  const setWorkshopItems = useWizardStore((s) => s.setWorkshopItems);
  const workshopItem = useWizardStore((s) => s.workshopItem);
  const selectWorkshop = useWizardStore((s) => s.selectWorkshop);
  const scene = useWizardStore((s) => s.scene);
  const setScenePreset = useWizardStore((s) => s.setScenePreset);
  const setAspect = useWizardStore((s) => s.setAspect);
  const setQuality = useWizardStore((s) => s.setQuality);
  const setLoop = useWizardStore((s) => s.setLoop);
  const setStep = useWizardStore((s) => s.setStep);

  const [selectedWorkshopId, setSelectedWorkshopId] = useState<string | null>(null);

  const pick = useAsync(async () => {
    const path = await pickVideoFile();
    if (!path) return;
    const probe = await probeVideo(path);
    setVideo(path, probe);
  });

  const scan = useAsync(async () => {
    const items = await scanWorkshop();
    setWorkshopItems(items);
  });

  const resolve = useAsync(async (item: WorkshopItem) => {
    setSelectedWorkshopId(item.id);
    const resolved = await getWorkshopSource(item.id);
    selectWorkshop(resolved, resolved.source_path);
  });

  const buildNow = useAsync(async () => {
    const state = useWizardStore.getState();
    setAspect("r16x9");
    setQuality("balanced");
    if (state.sourceKind === "scene") {
      setLoop(0, state.scene.period, null);
      setStep(4);
      return;
    }
    const src = currentSourcePath(state);
    if (!src) {
      toast("error", t("loop.noVideo"));
      return;
    }
    const result = await findBestLoop({
      video_path: src,
      min_loop_len: 6,
      max_loop_len: 30,
      fps: 4,
      sample_width: 320,
    });
    setLoop(result.start, result.end, result);
    setStep(4);
  });

  useToastOnError(pick.error);
  useToastOnError(scan.error);
  useToastOnError(resolve.error);
  useToastOnError(buildNow.error);

  const hasSource =
    sourceKind === "scene" ||
    (sourceKind === "video" && videoPath != null) ||
    (sourceKind === "workshop" && workshopItem != null);

  return (
    <div className="mx-auto max-w-4xl">
      <SectionHeader
        title={t("source.title")}
        subtitle={t("source.subtitle")}
        helpTopic="source"
        helpTitle={t("source.title")}
      />

      <div className="mb-5">
        <SegmentedControl<SourceKind>
          value={sourceKind}
          onChange={setSourceKind}
          options={[
            { value: "video", label: t("source.tab.video") },
            { value: "workshop", label: t("source.tab.workshop") },
            { value: "scene", label: t("source.tab.scene") },
          ]}
        />
      </div>

      {sourceKind === "video" && (
        <Panel className="p-5">
          {!videoPath ? (
            <div className="flex flex-col items-center gap-4 py-8">
              <p className="text-sm text-neutral-500">{t("source.video.noSelection")}</p>
              <Button variant="primary" loading={pick.loading} onClick={() => pick.run()}>
                {t("source.video.pick")}
              </Button>
            </div>
          ) : (
            <div className="flex flex-col gap-4">
              <div className="flex items-center justify-between">
                <div className="min-w-0">
                  <p className="truncate text-sm font-medium text-neutral-100">
                    {basename(videoPath)}
                  </p>
                  <p className="truncate text-xs text-neutral-500">{videoPath}</p>
                </div>
                <Button loading={pick.loading} onClick={() => pick.run()}>
                  {t("source.video.change")}
                </Button>
              </div>
              {videoProbe && (
                <dl className="grid grid-cols-2 gap-x-6 gap-y-2 text-sm sm:grid-cols-4">
                  <div>
                    <dt className="text-xs text-neutral-500">{t("source.video.resolution")}</dt>
                    <dd className="text-neutral-200">
                      {videoProbe.width}×{videoProbe.height}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-xs text-neutral-500">{t("source.video.duration")}</dt>
                    <dd className="text-neutral-200">{formatDuration(videoProbe.duration_secs)}</dd>
                  </div>
                  <div>
                    <dt className="text-xs text-neutral-500">{t("source.video.fps")}</dt>
                    <dd className="text-neutral-200">{Math.round(videoProbe.fps)}</dd>
                  </div>
                  <div>
                    <dt className="text-xs text-neutral-500">{t("source.video.audio")}</dt>
                    <dd className="text-neutral-200">
                      {videoProbe.has_audio ? t("source.video.audio.yes") : t("source.video.audio.no")}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-xs text-neutral-500">{t("source.video.codec")}</dt>
                    <dd className="text-neutral-200">{videoProbe.codec || t("common.unknown")}</dd>
                  </div>
                </dl>
              )}
            </div>
          )}
        </Panel>
      )}

      {sourceKind === "workshop" && (
        <Panel className="p-5">
          <div className="mb-4 flex items-center justify-between">
            <p className="text-sm text-neutral-400">{t("source.workshop.scan")}</p>
            <Button variant="primary" loading={scan.loading} onClick={() => scan.run()}>
              {scan.loading ? t("source.workshop.scanning") : t("source.workshop.scan")}
            </Button>
          </div>

          {workshopItems.length === 0 ? (
            <EmptyState message={t("source.workshop.empty")} />
          ) : (
            <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4">
              {workshopItems.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => resolve.run(item)}
                  className={`group overflow-hidden rounded-md border text-left transition-colors ${
                    workshopItem?.id === item.id
                      ? "border-dota-red"
                      : "border-neutral-800 hover:border-neutral-600"
                  }`}
                >
                  <div className="relative aspect-video bg-neutral-900">
                    {item.preview_path ? (
                      <img
                        src={mediaSrc(item.preview_path)}
                        alt={item.title}
                        className="h-full w-full object-cover"
                      />
                    ) : (
                      <div className="flex h-full w-full items-center justify-center text-neutral-600">
                        {t("common.none")}
                      </div>
                    )}
                    {resolve.loading && selectedWorkshopId === item.id && (
                      <div className="absolute inset-0 flex items-center justify-center bg-black/50" />
                    )}
                  </div>
                  <div className="p-2">
                    <p className="truncate text-xs font-medium text-neutral-200">{item.title}</p>
                    <p className="truncate text-[11px] text-neutral-500">{item.workshop_type}</p>
                  </div>
                </button>
              ))}
            </div>
          )}
        </Panel>
      )}

      {sourceKind === "scene" && (
        <Panel className="p-5">
          <div className="mb-4">
            <p className="mb-2 text-sm font-medium text-neutral-200">{t("source.scene.preset")}</p>
            <div className="flex flex-wrap gap-2">
              {SCENE_PRESETS.map((preset) => (
                <Button
                  key={preset}
                  variant={scene.shader === preset ? "primary" : "secondary"}
                  size="sm"
                  onClick={() => setScenePreset(preset)}
                >
                  {t(`source.scene.preset.${preset}`)}
                </Button>
              ))}
            </div>
          </div>
          <p className="mb-3 text-xs text-neutral-500">{t("source.scene.hint")}</p>
          <div className="aspect-video overflow-hidden rounded-md border border-neutral-800 bg-black">
            <ScenePreview scene={scene} />
          </div>
        </Panel>
      )}

      <div className="mt-6 flex items-center justify-center gap-3">
        <Button
          variant="primary"
          size="lg"
          disabled={!hasSource}
          loading={buildNow.loading}
          onClick={() => buildNow.run()}
        >
          {t("wizard.buildNow")}
        </Button>
      </div>
    </div>
  );
}
