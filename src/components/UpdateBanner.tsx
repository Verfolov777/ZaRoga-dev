import { useI18n } from "../i18n";
import { useUpdaterStore } from "../store/updater";
import { IconDownload } from "./icons";
import { Button } from "./ui";

export default function UpdateBanner() {
  const { t } = useI18n();

  const status = useUpdaterStore((s) => s.status);
  const update = useUpdaterStore((s) => s.update);
  const progress = useUpdaterStore((s) => s.progress);
  const error = useUpdaterStore((s) => s.error);
  const dismissed = useUpdaterStore((s) => s.bannerDismissed);
  const install = useUpdaterStore((s) => s.install);
  const dismiss = useUpdaterStore((s) => s.dismissBanner);

  if (!update || dismissed) return null;
  if (
    status !== "available" &&
    status !== "downloading" &&
    status !== "installing" &&
    status !== "error"
  ) {
    return null;
  }

  const busy = status === "downloading" || status === "installing";

  return (
    <div className="flex flex-wrap items-center gap-3 border-b border-dota-accent/30 bg-dota-accent/10 px-8 py-2.5 text-sm">
      <span className="font-medium text-dota-accent">
        {status === "error"
          ? t("settings.updates.error")
          : t("updates.banner.available", { version: update.version })}
      </span>
      <span className="min-w-0 flex-1 truncate text-neutral-400">
        {busy
          ? `${t("settings.updates.downloading")}${
              progress != null ? ` ${progress}%` : ""
            }`
          : status === "error"
            ? (error ?? "")
            : (update.body ?? "")}
      </span>
      {!busy && status !== "error" && (
        <Button size="sm" variant="primary" onClick={() => void install()}>
          <IconDownload size={14} />
          {t("settings.updates.download")}
        </Button>
      )}
      <button
        type="button"
        onClick={dismiss}
        className="text-xs text-neutral-400 hover:text-neutral-200"
      >
        {t("common.cancel")}
      </button>
    </div>
  );
}
