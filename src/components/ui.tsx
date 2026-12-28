import type { ButtonHTMLAttributes, ReactNode } from "react";
import { AlertTriangle, CheckCircle2, ChevronRight, Info, Loader2, X, XCircle } from "lucide-react";
import type { Classification, Severity } from "../types";

export function cx(...parts: (string | false | null | undefined)[]): string {
  return parts.filter(Boolean).join(" ");
}

export const inputCls =
  "w-full rounded-lg border border-line bg-raised px-3 py-2 text-sm text-ink placeholder:text-muted/70 outline-none transition focus:border-accent focus:ring-2 focus:ring-accent/25 disabled:opacity-60";

type ButtonVariant = "primary" | "secondary" | "ghost" | "danger" | "outline";
type ButtonSize = "sm" | "md";

export function Button({
  variant = "secondary",
  size = "md",
  icon,
  children,
  className,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: ButtonVariant; size?: ButtonSize; icon?: ReactNode }) {
  const base = "inline-flex items-center justify-center gap-2 rounded-lg font-medium transition disabled:cursor-not-allowed disabled:opacity-50 focus:outline-none focus-visible:ring-2 focus-visible:ring-accent/50";
  const sizes = size === "sm" ? "px-2.5 py-1.5 text-xs" : "px-3.5 py-2 text-sm";
  const variants: Record<ButtonVariant, string> = {
    primary: "bg-accent text-accent-ink hover:brightness-110 shadow-sm",
    secondary: "border border-line bg-raised text-ink hover:border-accent/50 hover:bg-surface",
    outline: "border border-accent/40 text-accent hover:bg-accent/10",
    ghost: "text-muted hover:bg-raised hover:text-ink",
    danger: "border border-danger/40 bg-danger/10 text-danger hover:bg-danger/20",
  };
  return (
    <button type="button" className={cx(base, sizes, variants[variant], className)} {...rest}>
      {icon}
      {children}
    </button>
  );
}

export function Card({ children, className, padded = true }: { children: ReactNode; className?: string; padded?: boolean }) {
  return <div className={cx("rounded-2xl border border-line bg-surface shadow-card", padded && "p-5", className)}>{children}</div>;
}

export function SectionTitle({ title, subtitle, right }: { title: string; subtitle?: string; right?: ReactNode }) {
  return (
    <div className="mb-4 flex items-start justify-between gap-3">
      <div className="min-w-0">
        <h2 className="text-[15px] font-semibold tracking-tight text-ink">{title}</h2>
        {subtitle && <p className="mt-0.5 text-xs text-muted">{subtitle}</p>}
      </div>
      {right}
    </div>
  );
}

export function PageHeader({ title, subtitle, actions }: { title: string; subtitle?: string; actions?: ReactNode }) {
  return (
    <div className="mb-6 flex flex-wrap items-end justify-between gap-3">
      <div className="min-w-0">
        <h1 className="text-2xl font-semibold tracking-tight text-ink">{title}</h1>
        {subtitle && <p className="mt-1 max-w-3xl text-sm text-muted">{subtitle}</p>}
      </div>
      {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
    </div>
  );
}

export type Tone = "accent" | "ok" | "warn" | "danger" | "info" | "muted";

const toneText: Record<Tone, string> = {
  accent: "text-accent",
  ok: "text-ok",
  warn: "text-warn",
  danger: "text-danger",
  info: "text-info",
  muted: "text-muted",
};

const toneBgSoft: Record<Tone, string> = {
  accent: "bg-accent/10 text-accent border-accent/25",
  ok: "bg-ok/10 text-ok border-ok/25",
  warn: "bg-warn/10 text-warn border-warn/25",
  danger: "bg-danger/10 text-danger border-danger/25",
  info: "bg-info/10 text-info border-info/25",
  muted: "bg-raised text-muted border-line",
};

export function Badge({ tone = "muted", children, className, title }: { tone?: Tone; children: ReactNode; className?: string; title?: string }) {
  return (
    <span title={title} className={cx("inline-flex shrink-0 items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-semibold leading-4", toneBgSoft[tone], className)}>
      {children}
    </span>
  );
}

export function StatTile({ label, value, sub, icon, tone = "accent", onClick }: { label: string; value: string; sub?: string; icon?: ReactNode; tone?: Tone; onClick?: () => void }) {
  return (
    <div
      onClick={onClick}
      className={cx("rounded-2xl border border-line bg-surface p-4 shadow-card transition", onClick && "cursor-pointer hover:border-accent/40")}
    >
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-medium uppercase tracking-wide text-muted">{label}</span>
        {icon && <span className={cx("rounded-lg border border-line bg-raised p-1.5", toneText[tone])}>{icon}</span>}
      </div>
      <div className="mt-2 truncate text-xl font-semibold tabular-nums text-ink">{value}</div>
      {sub && <div className="mt-0.5 truncate text-xs text-muted">{sub}</div>}
    </div>
  );
}

export function ProgressBar({ value, tone = "accent", className }: { value: number; tone?: Tone; className?: string }) {
  const bg: Record<Tone, string> = {
    accent: "bg-accent",
    ok: "bg-ok",
    warn: "bg-warn",
    danger: "bg-danger",
    info: "bg-info",
    muted: "bg-muted",
  };
  return (
    <div className={cx("h-1.5 w-full overflow-hidden rounded-full bg-line", className)}>
      <div className={cx("h-full rounded-full transition-[width] duration-500", bg[tone])} style={{ width: `${Math.max(0, Math.min(100, value))}%` }} />
    </div>
  );
}

export function levelTone(percent: number): Tone {
  if (percent >= 90) return "danger";
  if (percent >= 75) return "warn";
  return "accent";
}

export function Toggle({ checked, onChange, label, description, disabled }: { checked: boolean; onChange: (v: boolean) => void; label: string; description?: string; disabled?: boolean }) {
  return (
    <label className={cx("flex cursor-pointer items-start justify-between gap-4 py-2", disabled && "cursor-not-allowed opacity-60")}>
      <span className="min-w-0">
        <span className="block text-sm font-medium text-ink">{label}</span>
        {description && <span className="mt-0.5 block text-xs text-muted">{description}</span>}
      </span>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cx("relative mt-0.5 h-5 w-9 shrink-0 rounded-full border transition", checked ? "border-accent bg-accent" : "border-line bg-raised")}
      >
        <span className={cx("absolute top-0.5 h-3.5 w-3.5 rounded-full bg-white shadow transition-all", checked ? "left-[18px]" : "left-0.5")} />
      </button>
    </label>
  );
}

export function Field({ label, hint, children, className }: { label: string; hint?: string; children: ReactNode; className?: string }) {
  return (
    <label className={cx("block", className)}>
      <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-muted">{label}</span>
      {children}
      {hint && <span className="mt-1 block text-xs text-muted">{hint}</span>}
    </label>
  );
}

export function InfoNote({ children, tone = "info", className }: { children: ReactNode; tone?: Tone; className?: string }) {
  const icon = tone === "warn" || tone === "danger" ? <AlertTriangle size={15} /> : <Info size={15} />;
  return (
    <div className={cx("flex items-start gap-2.5 rounded-xl border px-3.5 py-2.5 text-xs leading-relaxed", toneBgSoft[tone], className)}>
      <span className="mt-0.5 shrink-0">{icon}</span>
      <div className="min-w-0 text-ink/90">{children}</div>
    </div>
  );
}

export function EmptyState({ icon, title, text, action }: { icon?: ReactNode; title: string; text?: string; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center rounded-2xl border border-dashed border-line bg-raised/40 px-6 py-10 text-center">
      {icon && <div className="mb-3 rounded-xl border border-line bg-surface p-2.5 text-muted">{icon}</div>}
      <div className="text-sm font-semibold text-ink">{title}</div>
      {text && <p className="mt-1 max-w-md text-xs leading-relaxed text-muted">{text}</p>}
      {action && <div className="mt-4">{action}</div>}
    </div>
  );
}

export function Spinner({ className }: { className?: string }) {
  return <Loader2 size={16} className={cx("fp-spin", className)} />;
}

export function Modal({ open, title, children, footer, onClose, width = "max-w-lg" }: { open: boolean; title: string; children: ReactNode; footer?: ReactNode; onClose: () => void; width?: string }) {
  if (!open) return null;
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-sm" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className={cx("fp-fade w-full overflow-hidden rounded-2xl border border-line bg-surface shadow-2xl", width)} role="dialog" aria-modal="true" aria-label={title}>
        <div className="flex items-center justify-between border-b border-line px-5 py-3.5">
          <h3 className="text-base font-semibold text-ink">{title}</h3>
          <button type="button" onClick={onClose} className="rounded-lg p-1 text-muted hover:bg-raised hover:text-ink" aria-label="Close">
            <X size={16} />
          </button>
        </div>
        <div className="max-h-[65vh] overflow-y-auto px-5 py-4">{children}</div>
        {footer && <div className="flex flex-wrap justify-end gap-2 border-t border-line bg-raised/60 px-5 py-3">{footer}</div>}
      </div>
    </div>
  );
}

export function Tabs({ tabs, active, onChange }: { tabs: { id: string; label: string; count?: number }[]; active: string; onChange: (id: string) => void }) {
  return (
    <div className="flex flex-wrap gap-1.5 rounded-xl border border-line bg-surface p-1.5">
      {tabs.map((t) => (
        <button
          key={t.id}
          type="button"
          onClick={() => onChange(t.id)}
          className={cx(
            "rounded-lg px-3 py-1.5 text-xs font-medium transition",
            active === t.id ? "bg-accent text-accent-ink shadow-sm" : "text-muted hover:bg-raised hover:text-ink",
          )}
        >
          {t.label}
          {t.count !== undefined && <span className="ml-1.5 opacity-70">{t.count}</span>}
        </button>
      ))}
    </div>
  );
}

export function KV({ label, value, mono }: { label: string; value: ReactNode; mono?: boolean }) {
  const empty = value === null || value === undefined || value === "" || value === "Not available" || value === "—";
  return (
    <div className="flex items-baseline justify-between gap-4 border-b border-line/60 py-2 last:border-0">
      <dt className="shrink-0 text-xs text-muted">{label}</dt>
      <dd className={cx("min-w-0 break-words text-right text-sm", mono && "font-mono text-[13px]", empty ? "text-muted" : "text-ink")}>{empty ? "Not available" : value}</dd>
    </div>
  );
}

export function SeverityBadge({ severity }: { severity: Severity | string }) {
  if (severity === "critical") {
    return (
      <Badge tone="danger">
        <XCircle size={12} /> Critical
      </Badge>
    );
  }
  if (severity === "warning") {
    return (
      <Badge tone="warn">
        <AlertTriangle size={12} /> Warning
      </Badge>
    );
  }
  return (
    <Badge tone="info">
      <Info size={12} /> Info
    </Badge>
  );
}

export function ClassificationBadge({ classification }: { classification: Classification | string }) {
  if (classification === "confirmed") {
    return (
      <Badge tone="danger" title="Direct evidence from a measurement, status flag or error code">
        <CheckCircle2 size={12} /> Confirmed problem
      </Badge>
    );
  }
  if (classification === "warning") {
    return (
      <Badge tone="warn" title="A threshold was crossed; evidence is strong but not a definitive failure">
        <AlertTriangle size={12} /> Warning
      </Badge>
    );
  }
  return (
    <Badge tone="muted" title="Indirect or weak evidence; this is a possible problem">
      <Info size={12} /> Potential problem
    </Badge>
  );
}

export function ArrowLink({ children, onClick }: { children: ReactNode; onClick: () => void }) {
  return (
    <button type="button" onClick={onClick} className="inline-flex items-center gap-1 text-xs font-medium text-accent hover:underline">
      {children}
      <ChevronRight size={13} />
    </button>
  );
}

export function Table({ head, children, className }: { head: string[]; children: ReactNode; className?: string }) {
  return (
    <div className={cx("overflow-x-auto rounded-xl border border-line", className)}>
      <table className="w-full min-w-[560px] border-collapse text-left text-sm">
        <thead>
          <tr className="border-b border-line bg-raised/70">
            {head.map((h, i) => (
              <th key={i} className={cx("px-3 py-2 text-[11px] font-semibold uppercase tracking-wide text-muted", i > 0 && "text-right")}>
                {h}
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="divide-y divide-line/60">{children}</tbody>
      </table>
    </div>
  );
}
