import { useToastStore, type ToastKind } from "../store/toast";
import { IconClose, IconCheck, IconWarning } from "./icons";

const KIND_STYLES: Record<ToastKind, string> = {
  info: "border-dota-accent/40",
  success: "border-emerald-500/40",
  error: "border-red-500/50",
};

const KIND_ICON: Record<ToastKind, typeof IconCheck> = {
  info: IconWarning,
  success: IconCheck,
  error: IconWarning,
};

function ToastItem({
  id,
  kind,
  message,
}: {
  id: number;
  kind: ToastKind;
  message: string;
}) {
  const dismiss = useToastStore((s) => s.dismiss);
  const Icon = KIND_ICON[kind];
  return (
    <div
      className={`pointer-events-auto flex items-start gap-2 rounded-md border bg-dota-panel px-3.5 py-2.5 shadow-lg ${KIND_STYLES[kind]}`}
    >
      <Icon
        size={16}
        className={
          kind === "error"
            ? "mt-0.5 shrink-0 text-red-400"
            : kind === "success"
              ? "mt-0.5 shrink-0 text-emerald-400"
              : "mt-0.5 shrink-0 text-dota-accent"
        }
      />
      <p className="flex-1 text-sm text-neutral-200">{message}</p>
      <button
        type="button"
        onClick={() => dismiss(id)}
        className="text-neutral-500 hover:text-neutral-300"
        aria-label="close"
      >
        <IconClose size={14} />
      </button>
    </div>
  );
}

export default function ToastHost() {
  const toasts = useToastStore((s) => s.toasts);
  if (toasts.length === 0) return null;
  return (
    <div className="pointer-events-none fixed bottom-4 right-4 z-[60] flex w-80 flex-col gap-2">
      {toasts.map((t) => (
        <ToastItem key={t.id} id={t.id} kind={t.kind} message={t.message} />
      ))}
    </div>
  );
}
