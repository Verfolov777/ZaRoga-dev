// Small, reusable UI primitives. Strictly typed, Tailwind-styled.

import type {
  ButtonHTMLAttributes,
  ReactNode,
} from "react";
import { IconHelp } from "./icons";
import { useI18n } from "../i18n";
import { useState } from "react";
import HelpDrawer from "./HelpDrawer";

// --- Button -----------------------------------------------------------------

type ButtonVariant = "primary" | "secondary" | "ghost" | "danger";

const BUTTON_VARIANTS: Record<ButtonVariant, string> = {
  primary:
    "bg-dota-red hover:bg-red-700 text-white border border-transparent shadow-sm",
  secondary:
    "bg-neutral-800 hover:bg-neutral-700 text-neutral-100 border border-neutral-700",
  ghost: "bg-transparent hover:bg-neutral-800 text-neutral-300 border border-transparent",
  danger: "bg-transparent hover:bg-red-950 text-red-400 border border-red-900/60",
};

const BUTTON_SIZES = {
  sm: "px-2.5 py-1.5 text-xs",
  md: "px-3.5 py-2 text-sm",
  lg: "px-5 py-2.5 text-base",
} as const;

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: keyof typeof BUTTON_SIZES;
  loading?: boolean;
}

export function Button({
  variant = "secondary",
  size = "md",
  loading = false,
  className = "",
  disabled,
  children,
  ...rest
}: ButtonProps) {
  return (
    <button
      {...rest}
      disabled={disabled || loading}
      className={`inline-flex items-center justify-center gap-2 rounded-md font-medium transition-colors
        disabled:cursor-not-allowed disabled:opacity-50 focus:outline-none focus-visible:ring-2 focus-visible:ring-dota-accent/60
        ${BUTTON_VARIANTS[variant]} ${BUTTON_SIZES[size]} ${className}`}
    >
      {loading && <Spinner className="h-4 w-4" />}
      {children}
    </button>
  );
}

// --- Panel ------------------------------------------------------------------

export function Panel({
  className = "",
  children,
}: {
  className?: string;
  children: ReactNode;
}) {
  return (
    <div className={`rounded-lg border border-neutral-800 bg-dota-panel ${className}`}>
      {children}
    </div>
  );
}

// --- Segmented control ------------------------------------------------------

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
}

export function SegmentedControl<T extends string>({
  value,
  options,
  onChange,
  className = "",
}: {
  value: T;
  options: SegmentedOption<T>[];
  onChange: (value: T) => void;
  className?: string;
}) {
  return (
    <div className={`inline-flex rounded-md bg-neutral-900 p-0.5 ${className}`}>
      {options.map((opt) => (
        <button
          key={opt.value}
          type="button"
          onClick={() => onChange(opt.value)}
          className={`rounded px-3 py-1.5 text-sm font-medium transition-colors ${
            value === opt.value
              ? "bg-dota-red text-white"
              : "text-neutral-400 hover:text-neutral-200"
          }`}
        >
          {opt.label}
        </button>
      ))}
    </div>
  );
}

// --- Toggle -----------------------------------------------------------------

export function Toggle({
  checked,
  onChange,
  label,
  disabled = false,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label?: string;
  disabled?: boolean;
}) {
  return (
    <label
      className={`inline-flex items-center gap-2 ${disabled ? "opacity-50" : "cursor-pointer"}`}
    >
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        style={{ width: 36, height: 20 }}
        className={`relative shrink-0 rounded-full transition-colors ${
          checked ? "bg-dota-red" : "bg-neutral-700"
        }`}
      >
        <span
          style={{
            width: 16,
            height: 16,
            top: 2,
            left: checked ? 18 : 2,
          }}
          className="absolute rounded-full bg-white shadow transition-all"
        />
      </button>
      {label && <span className="text-sm text-neutral-300">{label}</span>}
    </label>
  );
}

// --- Slider -----------------------------------------------------------------

export function Slider({
  value,
  min,
  max,
  step,
  onChange,
  disabled = false,
  className = "",
}: {
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (v: number) => void;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <input
      type="range"
      min={min}
      max={max}
      step={step}
      value={value}
      disabled={disabled}
      onChange={(e) => onChange(Number(e.target.value))}
      className={`w-full accent-dota-red ${className}`}
    />
  );
}

// --- Color input ------------------------------------------------------------

export function ColorInput({
  value,
  onChange,
  disabled = false,
}: {
  value: string;
  onChange: (v: string) => void;
  disabled?: boolean;
}) {
  return (
    <span className="inline-flex items-center gap-2">
      <input
        type="color"
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
        className="h-8 w-10 cursor-pointer rounded border border-neutral-700 bg-transparent p-0.5 disabled:cursor-not-allowed disabled:opacity-50"
      />
      <code className="text-xs text-neutral-400">{value.toUpperCase()}</code>
    </span>
  );
}

// --- Spinner ----------------------------------------------------------------

export function Spinner({ className = "" }: { className?: string }) {
  return (
    <svg
      className={`animate-spin text-current ${className}`}
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
    >
      <circle
        className="opacity-25"
        cx="12"
        cy="12"
        r="10"
        stroke="currentColor"
        strokeWidth="4"
      />
      <path
        className="opacity-90"
        fill="currentColor"
        d="M4 12a8 8 0 0 1 8-8V0C5.373 0 0 5.373 0 12h4z"
      />
    </svg>
  );
}

// --- Section header with contextual help ------------------------------------

export function SectionHeader({
  title,
  subtitle,
  helpTopic,
  helpTitle,
}: {
  title: string;
  subtitle?: string;
  /** i18n key suffix for the help body, e.g. "source" -> `help.source`. */
  helpTopic?: string;
  helpTitle?: string;
}) {
  return (
    <div className="mb-5">
      <div className="flex items-center gap-2">
        <h1 className="text-xl font-semibold text-neutral-100">{title}</h1>
        {helpTopic && <HelpButton topic={helpTopic} title={helpTitle ?? title} />}
      </div>
      {subtitle && <p className="mt-1 text-sm text-neutral-400">{subtitle}</p>}
    </div>
  );
}

// --- Help button ------------------------------------------------------------

export function HelpButton({ topic, title }: { topic: string; title: string }) {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="inline-flex h-6 w-6 items-center justify-center rounded-full border border-neutral-700 text-neutral-400 transition-colors hover:border-dota-accent hover:text-dota-accent"
        aria-label={t("help.title")}
        title={t("help.title")}
      >
        <IconHelp size={14} />
      </button>
      <HelpDrawer open={open} title={title} content={t(`help.${topic}`)} onClose={() => setOpen(false)} />
    </>
  );
}

// --- Empty state ------------------------------------------------------------

export function EmptyState({
  message,
  icon,
}: {
  message: string;
  icon?: ReactNode;
}) {
  return (
    <div className="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed border-neutral-800 py-16 text-center">
      {icon && <div className="text-neutral-600">{icon}</div>}
      <p className="max-w-sm text-sm text-neutral-500">{message}</p>
    </div>
  );
}
