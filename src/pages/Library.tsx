import { useEffect, useState } from "react";
import { useI18n } from "../i18n";
import { useNavStore } from "../store/nav";
import { useWizardStore } from "../store/wizard";
import type { AspectRatio, BackgroundItem } from "../types/ipc";
import {
  listBackgrounds,
  installBackground,
  uninstallBackground,
  exportRecipe,
  deleteBackground,
  pickSavePath,
} from "../lib/ipc";
import { useAsync, useToastOnError } from "../components/useAsync";
import { toast } from "../store/toast";
import { errorMessage, isDotaRunningError, mediaSrc } from "../components/util";
import { Button, Panel, SectionHeader, EmptyState } from "../components/ui";
import { IconLibrary, IconShare, IconEdit, IconTrash, IconCheck } from "../components/icons";

export default function Library() {
  const { t } = useI18n();
  const setPage = useNavStore((s) => s.setPage);
  const loadRecipe = useWizardStore((s) => s.loadRecipe);

  const [entries, setEntries] = useState<BackgroundItem[]>([]);
  const [confirmingId, setConfirmingId] = useState<string | null>(null);

  const load = useAsync(async () => {
    setEntries(await listBackgrounds());
  });

  useToastOnError(load.error);

  useEffect(() => {
    void load.run();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function handleInstall(entry: BackgroundItem) {
    try {
      await installBackground({
        background_id: entry.id,
        vpk_path: entry.vpk_path,
        target_lang: null,
      });
      toast("success", t("build.installSuccess"));
      void load.run();
    } catch (e) {
      if (isDotaRunningError(e)) toast("error", t("build.dotaRunning"));
      else toast("error", errorMessage(e));
    }
  }

  async function handleRemove() {
    try {
      await uninstallBackground();
      toast("success", t("settings.clean.done"));
      void load.run();
    } catch (e) {
      if (isDotaRunningError(e)) toast("error", t("build.dotaRunning"));
      else toast("error", errorMessage(e));
    }
  }

  async function handleShare(entry: BackgroundItem) {
    if (!entry.recipe) return;
    try {
      const path = await pickSavePath(`${entry.name}.zrbg`);
      if (!path) return;
      await exportRecipe(entry.recipe, path);
      toast("success", t("common.done"));
    } catch (e) {
      toast("error", errorMessage(e));
    }
  }

  function handleEdit(entry: BackgroundItem) {
    if (!entry.recipe) return;
    loadRecipe(entry.recipe);
    setPage("create");
  }

  async function handleDelete(entry: BackgroundItem) {
    try {
      await deleteBackground(entry.id);
      setConfirmingId(null);
      toast("success", t("common.done"));
      void load.run();
    } catch (e) {
      toast("error", errorMessage(e));
    }
  }

  const aspectLabel = (a: AspectRatio) => (a === "r21x9" ? "21:9" : a === "r32x9" ? "32:9" : "16:9");

  return (
    <div className="mx-auto max-w-6xl">
      <SectionHeader
        title={t("library.title")}
        helpTopic="library"
        helpTitle={t("library.title")}
      />

      {load.loading ? (
        <p className="py-16 text-center text-sm text-neutral-500">{t("common.loading")}</p>
      ) : entries.length === 0 ? (
        <EmptyState message={t("library.empty")} icon={<IconLibrary size={40} />} />
      ) : (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {entries.map((entry) => (
            <Panel key={entry.id} className="overflow-hidden">
              <div
                className="relative aspect-video bg-neutral-900"
                onMouseEnter={(e) => {
                  const v = e.currentTarget.querySelector("video");
                  if (v) void v.play();
                }}
                onMouseLeave={(e) => {
                  const v = e.currentTarget.querySelector("video");
                  if (v) {
                    v.pause();
                    v.currentTime = 0;
                  }
                }}
              >
                {entry.preview_path ? (
                  <video
                    src={mediaSrc(entry.preview_path)}
                    muted
                    loop
                    playsInline
                    preload="metadata"
                    className="h-full w-full object-cover"
                  />
                ) : (
                  <div className="flex h-full w-full items-center justify-center text-neutral-600">
                    {t("common.none")}
                  </div>
                )}
                {entry.installed && (
                  <span className="absolute left-2 top-2 inline-flex items-center gap-1 rounded bg-emerald-600/90 px-1.5 py-0.5 text-[11px] text-white">
                    <IconCheck size={11} />
                    {t("library.install")}
                  </span>
                )}
              </div>

              <div className="space-y-3 p-3.5">
                <div>
                  <p className="truncate text-sm font-medium text-neutral-100">{entry.name}</p>
                  <p className="mt-0.5 text-xs text-neutral-500">
                    {t("library.aspect")} {aspectLabel(entry.aspect)} · {t("library.quality")}{" "}
                    {entry.quality === "high" ? t("loop.quality.high") : t("loop.quality.balanced")}
                  </p>
                </div>

                <div className="flex flex-wrap gap-1.5">
                  {entry.installed ? (
                    <Button size="sm" onClick={() => void handleRemove()}>
                      {t("library.remove")}
                    </Button>
                  ) : (
                    <Button size="sm" variant="primary" onClick={() => void handleInstall(entry)}>
                      {t("library.install")}
                    </Button>
                  )}
                  <Button size="sm" onClick={() => void handleShare(entry)}>
                    <IconShare size={14} />
                    {t("library.share")}
                  </Button>
                  <Button size="sm" onClick={() => handleEdit(entry)}>
                    <IconEdit size={14} />
                    {t("library.edit")}
                  </Button>
                  <Button
                    size="sm"
                    variant="danger"
                    onClick={() => {
                      if (confirmingId === entry.id) void handleDelete(entry);
                      else setConfirmingId(entry.id);
                    }}
                    onMouseLeave={() => {
                      if (confirmingId === entry.id) setConfirmingId(null);
                    }}
                  >
                    <IconTrash size={14} />
                    {confirmingId === entry.id ? t("common.confirm") : t("library.delete")}
                  </Button>
                </div>
              </div>
            </Panel>
          ))}
        </div>
      )}
    </div>
  );
}
