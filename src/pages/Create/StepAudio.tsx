import { useState } from "react";
import { useI18n } from "../../i18n";
import { useWizardStore, GAME_EVENTS, eventTracks } from "../../store/wizard";
import type { AudioEventMix, AudioMixMode, GameAudioEvent } from "../../types/ipc";
import { pickAudioFiles } from "../../lib/ipc";
import { useAsync, useToastOnError } from "../../components/useAsync";
import { basename, formatSeconds } from "../../components/util";
import {
  Button,
  Panel,
  SectionHeader,
  SegmentedControl,
  Slider,
  Toggle,
  ColorInput,
} from "../../components/ui";
import DotaMenuMock from "../../components/DotaMenuMock";
import { IconClose, IconChevronRight } from "../../components/icons";

type ModeKey = "single" | "random" | "playlist";

function EventEditor({
  event,
  mix,
  onModeChange,
  onAddTracks,
  onRemoveTrack,
  onPatch,
}: {
  event: GameAudioEvent;
  mix: AudioEventMix;
  onModeChange: (mode: AudioMixMode) => void;
  onAddTracks: () => void;
  onRemoveTrack: (index: number) => void;
  onPatch: (patch: Partial<AudioEventMix>) => void;
}) {
  const { t } = useI18n();
  const [open, setOpen] = useState(true);
  const tracks = eventTracks(mix);
  const modeKey: ModeKey = mix.mode.mode;

  return (
    <Panel className="overflow-hidden">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        className="flex w-full items-center gap-2 px-4 py-3 text-left hover:bg-neutral-800/40"
      >
        <span
          className={`transition-transform ${open ? "rotate-90" : ""}`}
        >
          <IconChevronRight size={16} />
        </span>
        <span className="flex-1 text-sm font-medium text-neutral-100">
          {t(`audio.events.${event}`)}
        </span>
        <span className="text-xs text-neutral-500">{t("audio.trackCount", { count: tracks.length })}</span>
      </button>

      {open && (
        <div className="space-y-4 border-t border-neutral-800 p-4">
          {/* Mode */}
          <div className="flex flex-wrap items-center gap-3">
            <SegmentedControl<ModeKey>
              value={modeKey}
              onChange={(m) =>
                onModeChange(
                  m === "single"
                    ? { mode: "single", track: tracks[0] ?? "" }
                    : m === "random"
                      ? { mode: "random", tracks }
                      : { mode: "playlist", tracks, crossfade: 2 },
                )
              }
              options={[
                { value: "single", label: t("audio.mode.single") },
                { value: "random", label: t("audio.mode.random") },
                { value: "playlist", label: t("audio.mode.playlist") },
              ]}
            />
            <Button size="sm" onClick={onAddTracks}>
              {t("audio.addTracks")}
            </Button>
          </div>

          {/* Tracks */}
          {tracks.length === 0 ? (
            <p className="text-xs text-neutral-500">{t("audio.noTracks")}</p>
          ) : (
            <ul className="space-y-1">
              {tracks.map((track, i) => (
                <li
                  key={`${track}-${i}`}
                  className="flex items-center gap-2 rounded bg-neutral-900 px-2.5 py-1.5 text-xs text-neutral-300"
                >
                  <span className="truncate">{basename(track)}</span>
                  <button
                    type="button"
                    onClick={() => onRemoveTrack(i)}
                    className="ml-auto text-neutral-500 hover:text-red-400"
                    aria-label={t("common.close")}
                  >
                    <IconClose size={13} />
                  </button>
                </li>
              ))}
            </ul>
          )}

          {/* Volume + fades */}
          <div className="grid grid-cols-1 gap-x-6 gap-y-4 sm:grid-cols-3">
            <div>
              <p className="mb-1 text-xs text-neutral-400">
                {t("audio.volume")}: <span className="text-neutral-200">{Math.round(mix.volume * 100)}%</span>
              </p>
              <Slider value={mix.volume} min={0} max={2} step={0.05} onChange={(v) => onPatch({ volume: v })} />
            </div>
            <div>
              <p className="mb-1 text-xs text-neutral-400">
                {t("audio.fadeIn")}: <span className="text-neutral-200">{formatSeconds(mix.fade_in)}</span>
              </p>
              <Slider value={mix.fade_in} min={0} max={10} step={0.5} onChange={(v) => onPatch({ fade_in: v })} />
            </div>
            <div>
              <p className="mb-1 text-xs text-neutral-400">
                {t("audio.fadeOut")}: <span className="text-neutral-200">{formatSeconds(mix.fade_out)}</span>
              </p>
              <Slider value={mix.fade_out} min={0} max={10} step={0.5} onChange={(v) => onPatch({ fade_out: v })} />
            </div>
          </div>

          {/* Playlist crossfade */}
          {modeKey === "playlist" && (
            <div className="max-w-xs">
              <p className="mb-1 text-xs text-neutral-400">
                {t("audio.crossfade")}:{" "}
                <span className="text-neutral-200">
                  {formatSeconds(mix.mode.mode === "playlist" ? mix.mode.crossfade : 0)}
                </span>
              </p>
              <Slider
                value={mix.mode.mode === "playlist" ? mix.mode.crossfade : 0}
                min={0}
                max={15}
                step={0.5}
                onChange={(v) => onModeChange({ mode: "playlist", tracks, crossfade: v })}
              />
            </div>
          )}
        </div>
      )}
    </Panel>
  );
}

export default function StepAudio() {
  const { t } = useI18n();

  const audio = useWizardStore((s) => s.audio);
  const theme = useWizardStore((s) => s.theme);
  const updateAudioEvent = useWizardStore((s) => s.updateAudioEvent);
  const setNormalize = useWizardStore((s) => s.setNormalize);
  const setThemeColor = useWizardStore((s) => s.setThemeColor);
  const setThemeEnabled = useWizardStore((s) => s.setThemeEnabled);

  const addTracks = useAsync(async (event: GameAudioEvent) => {
    const files = await pickAudioFiles();
    if (!files.length) return;
    const mix = audio.events.find((e) => e.event === event);
    if (!mix) return;
    if (mix.mode.mode === "single") {
      updateAudioEvent(event, { mode: { mode: "single", track: files[0] } });
    } else if (mix.mode.mode === "random") {
      updateAudioEvent(event, { mode: { mode: "random", tracks: [...mix.mode.tracks, ...files] } });
    } else {
      updateAudioEvent(event, {
        mode: { mode: "playlist", tracks: [...mix.mode.tracks, ...files], crossfade: mix.mode.crossfade },
      });
    }
  });

  useToastOnError(addTracks.error);

  function findMix(event: GameAudioEvent): AudioEventMix {
    return audio.events.find((e) => e.event === event) ?? {
      event,
      mode: { mode: "single", track: "" },
      volume: 1,
      fade_in: 0,
      fade_out: 0,
    };
  }

  function removeTrack(event: GameAudioEvent, index: number) {
    const mix = findMix(event);
    if (mix.mode.mode === "single") {
      updateAudioEvent(event, { mode: { mode: "single", track: "" } });
      return;
    }
    const tracks = mix.mode.tracks.filter((_, i) => i !== index);
    updateAudioEvent(event, {
      mode:
        mix.mode.mode === "random"
          ? { mode: "random", tracks }
          : { mode: "playlist", tracks, crossfade: mix.mode.crossfade },
    });
  }

  return (
    <div className="mx-auto max-w-4xl">
      <SectionHeader
        title={t("audio.title")}
        subtitle={t("audio.subtitle")}
        helpTopic="audio"
        helpTitle={t("audio.title")}
      />

      {/* Audio events */}
      <div className="space-y-3">
        {GAME_EVENTS.map((event) => (
          <EventEditor
            key={event}
            event={event}
            mix={findMix(event)}
            onModeChange={(mode) => updateAudioEvent(event, { mode })}
            onAddTracks={() => void addTracks.run(event)}
            onRemoveTrack={(i) => removeTrack(event, i)}
            onPatch={(patch) => updateAudioEvent(event, patch)}
          />
        ))}
      </div>

      <div className="mt-4 flex items-center">
        <Toggle checked={audio.normalize} onChange={setNormalize} label={t("audio.normalize")} />
      </div>

      {/* Theme */}
      <div className="mt-8">
        <SectionHeader
          title={t("theme.title")}
          helpTopic="theme"
          helpTitle={t("theme.title")}
        />

        <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
          <Panel className="space-y-5 p-5">
            <Toggle checked={theme.enabled} onChange={setThemeEnabled} label={t("theme.enabled")} />

            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <span className="text-sm text-neutral-300">{t("theme.playButton")}</span>
                <ColorInput
                  value={theme.play_button}
                  disabled={!theme.enabled}
                  onChange={(v) => setThemeColor("play_button", v)}
                />
              </div>
              <div className="flex items-center justify-between">
                <span className="text-sm text-neutral-300">{t("theme.topBar")}</span>
                <ColorInput
                  value={theme.top_bar}
                  disabled={!theme.enabled}
                  onChange={(v) => setThemeColor("top_bar", v)}
                />
              </div>
              <div className="flex items-center justify-between">
                <span className="text-sm text-neutral-300">{t("theme.matchPanel")}</span>
                <ColorInput
                  value={theme.match_panel}
                  disabled={!theme.enabled}
                  onChange={(v) => setThemeColor("match_panel", v)}
                />
              </div>
            </div>

            {!theme.enabled && (
              <p className="text-xs text-neutral-500">{t("theme.disabledHint")}</p>
            )}
          </Panel>

          <Panel className="overflow-hidden">
            <div className="border-b border-neutral-800 px-4 py-2.5 text-xs text-neutral-400">
              {t("theme.preview")}
            </div>
            <div className="relative aspect-video bg-neutral-900">
              <DotaMenuMock theme={theme} />
            </div>
          </Panel>
        </div>
      </div>
    </div>
  );
}
