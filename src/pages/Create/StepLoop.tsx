import { useEffect, useRef, useState } from "react";
import { useI18n } from "../../i18n";
import { useWizardStore, currentSourcePath } from "../../store/wizard";
import { findBestLoop, probeVideo } from "../../lib/ipc";
import { useAsync, useToastOnError } from "../../components/useAsync";
import { toast } from "../../store/toast";
import { mediaSrc, aspectDecimal, formatSeconds } from "../../components/util";
import {
  Button,
  Panel,
  SegmentedControl,
  SectionHeader,
  Slider,
} from "../../components/ui";
import type { AspectRatio, EncodeCodec } from "../../types/ipc";
import { RESOLUTION_PRESETS } from "../../components/util";
import DotaMenuMock from "../../components/DotaMenuMock";
import Timeline from "../../components/Timeline";
import { IconPlay, IconPause } from "../../components/icons";

const ASPECT_OPTIONS: { value: AspectRatio; label: string }[] = [
  { value: "r16x9", label: "16:9" },
  { value: "r21x9", label: "21:9" },
  { value: "r32x9", label: "32:9" },
];

export default function StepLoop() {
  const { t } = useI18n();

  const sourceKind = useWizardStore((s) => s.sourceKind);
  const videoProbe = useWizardStore((s) => s.videoProbe);
  const videoPath = useWizardStore((s) => s.videoPath);
  const workshopSourcePath = useWizardStore((s) => s.workshopSourcePath);
  const aspect = useWizardStore((s) => s.aspect);
  const encodeSettings = useWizardStore((s) => s.encodeSettings);
  const loopStart = useWizardStore((s) => s.loopStart);
  const loopEnd = useWizardStore((s) => s.loopEnd);
  const loopResult = useWizardStore((s) => s.loopResult);
  const theme = useWizardStore((s) => s.theme);
  const setAspect = useWizardStore((s) => s.setAspect);
  const setEncodeSettings = useWizardStore((s) => s.setEncodeSettings);
  const setLoop = useWizardStore((s) => s.setLoop);

  const sourcePath =
    sourceKind === "video" ? videoPath : sourceKind === "workshop" ? workshopSourcePath : null;
  const isVideo = sourceKind !== "scene";

  const videoRef = useRef<HTMLVideoElement>(null);
  const [playing, setPlaying] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);

  // Resolve duration (video probe or on-demand probe for workshop sources).
  useEffect(() => {
    let cancelled = false;
    if (!isVideo) {
      setDuration(0);
      return;
    }
    const src = currentSourcePath(useWizardStore.getState());
    if (!src) {
      setDuration(0);
      return;
    }
    if (sourceKind === "video" && videoProbe) {
      setDuration(videoProbe.duration_secs);
      return;
    }
    probeVideo(src)
      .then((p) => {
        if (!cancelled) setDuration(p.duration_secs);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [isVideo, sourceKind, videoProbe, sourcePath]);

  // Default the loop to the full duration when it becomes known.
  useEffect(() => {
    if (duration > 0 && loopEnd <= 0) {
      setLoop(0, duration, null);
    }
  }, [duration, loopEnd, setLoop]);

  useEffect(() => {
    const v = videoRef.current;
    if (v) {
      v.currentTime = loopStart;
      setCurrentTime(loopStart);
    }
  }, [loopStart, sourcePath]);

  const findLoop = useAsync(async () => {
    const src = currentSourcePath(useWizardStore.getState());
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
  });

  useToastOnError(findLoop.error);

  function togglePlay() {
    const v = videoRef.current;
    if (!v) return;
    if (playing) {
      v.pause();
      setPlaying(false);
    } else {
      void v.play();
      setPlaying(true);
    }
  }

  function onTimeUpdate() {
    const v = videoRef.current;
    if (!v) return;
    setCurrentTime(v.currentTime);
    if (loopEnd > loopStart && v.currentTime >= loopEnd) {
      v.currentTime = loopStart;
    }
  }

  const loopLength = Math.max(0, loopEnd - loopStart);

  const resolutionPresets = RESOLUTION_PRESETS[aspect];
  const resolutionValue =
    encodeSettings.width >= 16 && encodeSettings.height >= 16
      ? `${encodeSettings.width}x${encodeSettings.height}`
      : "auto";
  const hasMatchingPreset = resolutionPresets.some(
    (p) => `${p.width}x${p.height}` === resolutionValue,
  );

  return (
    <div className="mx-auto max-w-4xl">
      <SectionHeader
        title={t("loop.title")}
        subtitle={t("loop.subtitle")}
        helpTopic="loop"
        helpTitle={t("loop.title")}
      />

      {isVideo ? (
        <Panel className="overflow-hidden">
          {/* Preview */}
          <div className="relative bg-black" style={{ aspectRatio: String(aspectDecimal(aspect)) }}>
            {sourcePath ? (
              <video
                ref={videoRef}
                src={mediaSrc(sourcePath)}
                muted
                playsInline
                onTimeUpdate={onTimeUpdate}
                onEnded={() => setPlaying(false)}
                onLoadedMetadata={(e) => {
                  // Fallback for sources whose ffprobe pass failed: the media
                  // element knows the duration too, so the timeline still works.
                  const d = e.currentTarget.duration;
                  if (Number.isFinite(d) && d > 0 && !(duration > 0)) setDuration(d);
                }}
                className="h-full w-full object-cover"
              />
            ) : (
              <div className="flex h-full w-full items-center justify-center text-sm text-neutral-600">
                {t("loop.noVideo")}
              </div>
            )}
            <DotaMenuMock theme={theme} />
            {/* play control */}
            <button
              type="button"
              onClick={togglePlay}
              disabled={!sourcePath}
              className="absolute bottom-3 right-3 flex h-9 w-9 items-center justify-center rounded-full bg-black/60 text-white hover:bg-black/80 disabled:opacity-40"
              aria-label={playing ? t("loop.pause") : t("loop.play")}
            >
              {playing ? <IconPause size={16} /> : <IconPlay size={16} />}
            </button>
          </div>

          {/* Timeline */}
          <div className="space-y-3 p-5">
            <div className="flex flex-wrap items-center gap-3">
              <Button loading={findLoop.loading} onClick={() => findLoop.run()}>
                {findLoop.loading ? t("loop.finding") : t("loop.findBest")}
              </Button>
              <div className="ml-auto flex items-center gap-6 text-sm">
                <span className="text-neutral-400">
                  {t("loop.start")}:{" "}
                  <span className="font-mono text-neutral-200">{formatSeconds(loopStart)}</span>
                </span>
                <span className="text-neutral-400">
                  {t("loop.end")}:{" "}
                  <span className="font-mono text-neutral-200">{formatSeconds(loopEnd)}</span>
                </span>
                <span className="text-neutral-400">
                  {t("loop.length")}:{" "}
                  <span className="font-mono text-neutral-200">{formatSeconds(loopLength)}</span>
                </span>
              </div>
            </div>

            <Timeline
              duration={duration}
              start={loopStart}
              end={loopEnd}
              currentTime={currentTime}
              onChange={(s, e) => setLoop(s, e, null)}
              disabled={duration <= 0}
            />

            <p className="text-xs text-neutral-500">{t("loop.mockHint")}</p>

            {(loopResult?.crossfade_secs ?? 0) > 0 && (
              <p className="text-xs text-neutral-400">
                {t("loop.crossfade")}: {formatSeconds(loopResult?.crossfade_secs ?? 0)}
              </p>
            )}
          </div>
        </Panel>
      ) : (
        <Panel className="p-5">
          <p className="mb-3 text-sm text-neutral-400">{t("loop.sceneNote")}</p>
        </Panel>
      )}

      {/* Aspect + encoding settings */}
      <Panel className="mt-4 space-y-5 p-5">
        <div className="flex flex-wrap items-end gap-x-8 gap-y-4">
          <div>
            <p className="mb-2 text-sm font-medium text-neutral-200">{t("loop.aspect")}</p>
            <SegmentedControl<AspectRatio>
              value={aspect}
              options={ASPECT_OPTIONS}
              onChange={(next) => {
                setAspect(next);
                // Presets are aspect-specific, so fall back to auto on change.
                setEncodeSettings({ width: 0, height: 0 });
              }}
            />
          </div>

          <div>
            <label
              htmlFor="encode-resolution"
              className="mb-2 block text-sm font-medium text-neutral-200"
            >
              {t("loop.resolution")}
            </label>
            <select
              id="encode-resolution"
              value={resolutionValue}
              onChange={(e) => {
                const value = e.target.value;
                if (value === "auto") {
                  setEncodeSettings({ width: 0, height: 0 });
                  return;
                }
                const preset = resolutionPresets.find(
                  (p) => `${p.width}x${p.height}` === value,
                );
                if (preset) setEncodeSettings({ width: preset.width, height: preset.height });
              }}
              className="rounded-md border border-neutral-700 bg-neutral-900 px-3 py-1.5 text-sm text-neutral-200"
            >
              <option value="auto">{t("loop.resolution.auto")}</option>
              {!hasMatchingPreset && resolutionValue !== "auto" && (
                <option value={resolutionValue}>
                  {encodeSettings.width} × {encodeSettings.height}
                </option>
              )}
              {resolutionPresets.map((p) => (
                <option key={`${p.width}x${p.height}`} value={`${p.width}x${p.height}`}>
                  {p.label}
                </option>
              ))}
            </select>
          </div>

          <div>
            <label
              htmlFor="encode-fps"
              className="mb-2 block text-sm font-medium text-neutral-200"
            >
              {t("loop.fps")}
            </label>
            <select
              id="encode-fps"
              value={encodeSettings.fps}
              onChange={(e) => setEncodeSettings({ fps: Number(e.target.value) })}
              className="rounded-md border border-neutral-700 bg-neutral-900 px-3 py-1.5 text-sm text-neutral-200"
            >
              <option value={0}>{t("loop.fps.source")}</option>
              <option value={24}>24</option>
              <option value={30}>30</option>
              <option value={60}>60</option>
            </select>
          </div>

          <div>
            <p className="mb-2 text-sm font-medium text-neutral-200">{t("loop.codec")}</p>
            <SegmentedControl<EncodeCodec>
              value={encodeSettings.codec}
              options={[
                { value: "vp9", label: "VP9" },
                { value: "vp8", label: "VP8" },
              ]}
              onChange={(codec) => setEncodeSettings({ codec })}
            />
          </div>
        </div>

        <div>
          <div className="mb-1 flex items-center justify-between">
            <p className="text-sm font-medium text-neutral-200">{t("loop.crf")}</p>
            <span className="font-mono text-sm text-neutral-300">
              {encodeSettings.crf || 24}
            </span>
          </div>
          <Slider
            value={encodeSettings.crf || 24}
            min={10}
            max={50}
            step={1}
            onChange={(crf) => setEncodeSettings({ crf })}
          />
          <p className="text-xs text-neutral-500">{t("loop.crfHint")}</p>
        </div>
      </Panel>
    </div>
  );
}
