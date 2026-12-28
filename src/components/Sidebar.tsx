import {
  Activity,
  Bot,
  Cpu,
  FileText,
  Gauge,
  HardDrive,
  LayoutDashboard,
  MonitorCog,
  Settings as SettingsIcon,
  Stethoscope,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { PageId } from "../types";
import { cx } from "./ui";

export interface NavItem {
  id: PageId;
  label: string;
  icon: LucideIcon;
}

export const NAV_ITEMS: NavItem[] = [
  { id: "overview", label: "Overview", icon: LayoutDashboard },
  { id: "hardware", label: "Hardware", icon: Cpu },
  { id: "monitoring", label: "Monitoring", icon: Activity },
  { id: "diagnostics", label: "Diagnostics", icon: Stethoscope },
  { id: "performance", label: "Performance", icon: Gauge },
  { id: "storage", label: "Storage", icon: HardDrive },
  { id: "os", label: "Operating System", icon: MonitorCog },
  { id: "ai", label: "AI Assistant", icon: Bot },
  { id: "reports", label: "Reports", icon: FileText },
];

export const PAGE_TITLES: Record<PageId, string> = {
  overview: "Overview",
  hardware: "Hardware",
  monitoring: "Live Monitoring",
  diagnostics: "Diagnostics",
  performance: "Performance",
  storage: "Storage",
  os: "Operating System",
  ai: "AI Assistant",
  reports: "Reports",
  settings: "Settings",
};

export function BrandMark({ size = 30 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <defs>
        <linearGradient id="fp-brand" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#0ea5e9" />
          <stop offset="100%" stopColor="#0d9488" />
        </linearGradient>
      </defs>
      <rect x="2" y="2" width="60" height="60" rx="16" fill="url(#fp-brand)" />
      <path d="M10 34h11l5-11 7 22 6-17 4 6h11" fill="none" stroke="#f8fafc" strokeWidth="4.2" strokeLinecap="round" strokeLinejoin="round" />
      <circle cx="51" cy="25" r="3.2" fill="#7dd3fc" />
    </svg>
  );
}

export function Sidebar({
  page,
  onNavigate,
  compact,
  version,
  attentionCount,
}: {
  page: PageId;
  onNavigate: (p: PageId) => void;
  compact: boolean;
  version?: string;
  attentionCount: number;
}) {
  const Item = ({ item, badge }: { item: NavItem; badge?: number }) => {
    const Icon = item.icon;
    const active = page === item.id;
    return (
      <button
        type="button"
        onClick={() => onNavigate(item.id)}
        title={compact ? item.label : undefined}
        className={cx(
          "group relative flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left text-[13px] font-medium transition",
          compact && "justify-center px-0",
          active ? "bg-accent/15 text-accent" : "text-slate-400 hover:bg-white/5 hover:text-slate-100",
        )}
      >
        {active && <span className="absolute left-0 top-1/2 h-5 w-[3px] -translate-y-1/2 rounded-r-full bg-accent" />}
        <Icon size={18} strokeWidth={2} />
        {!compact && <span className="flex-1 truncate">{item.label}</span>}
        {!compact && badge !== undefined && badge > 0 && (
          <span className="rounded-full bg-danger/20 px-1.5 py-0.5 text-[10px] font-semibold text-danger">{badge}</span>
        )}
      </button>
    );
  };

  return (
    <aside className={cx("flex h-full shrink-0 flex-col border-r border-white/5 bg-[#0a1120] text-slate-200 transition-[width] duration-200", compact ? "w-[68px]" : "w-[232px]")}>
      <div className={cx("flex items-center gap-2.5 px-4 pb-5 pt-5", compact && "justify-center px-2")}>
        <BrandMark size={30} />
        {!compact && (
          <div className="min-w-0">
            <div className="text-[15px] font-semibold tracking-tight text-white">FixPilot</div>
            <div className="truncate text-[10px] text-slate-400">Your computer. Fully understood.</div>
          </div>
        )}
      </div>
      <nav className="flex-1 space-y-1 overflow-y-auto px-2.5 pb-3">
        {!compact && <div className="px-3 pb-1.5 pt-1 text-[10px] font-semibold uppercase tracking-widest text-slate-500">Workspace</div>}
        {NAV_ITEMS.map((item) => (
          <Item key={item.id} item={item} badge={item.id === "diagnostics" ? attentionCount : undefined} />
        ))}
      </nav>
      <div className="space-y-1 border-t border-white/5 px-2.5 py-3">
        <Item item={{ id: "settings", label: "Settings", icon: SettingsIcon }} />
        {!compact && (
          <div className="px-3 pt-2 text-[10px] text-slate-500">
            v{version ?? "1.0.0"} · Local-first · Offline ready
          </div>
        )}
      </div>
    </aside>
  );
}
