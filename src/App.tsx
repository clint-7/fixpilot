import { useEffect, useState } from "react";
import { Activity, Moon, Pause, Play, Sun } from "lucide-react";
import { AppProvider, useApp } from "./state/AppContext";
import { BrandMark, PAGE_TITLES, Sidebar } from "./components/Sidebar";
import { Spinner, cx } from "./components/ui";
import Overview from "./pages/Overview";
import Hardware from "./pages/Hardware";
import Monitoring from "./pages/Monitoring";
import Diagnostics from "./pages/Diagnostics";
import Performance from "./pages/Performance";
import Storage from "./pages/Storage";
import OperatingSystem from "./pages/OperatingSystem";
import AiAssistant from "./pages/AiAssistant";
import Reports from "./pages/Reports";
import Settings from "./pages/Settings";

function Toasts() {
  const { toasts } = useApp();
  if (!toasts.length) return null;
  return (
    <div className="pointer-events-none fixed bottom-4 right-4 z-[70] flex w-[min(360px,90vw)] flex-col gap-2">
      {toasts.map((t) => (
        <div
          key={t.id}
          className={cx(
            "fp-fade pointer-events-auto rounded-xl border px-3.5 py-2.5 text-[13px] shadow-xl backdrop-blur",
            t.tone === "danger"
              ? "border-danger/40 bg-danger/15 text-danger"
              : t.tone === "ok"
                ? "border-ok/40 bg-ok/15 text-ok"
                : "border-line bg-surface/95 text-ink",
          )}
          role="status"
        >
          {t.message}
        </div>
      ))}
    </div>
  );
}

function Shell() {
  const app = useApp();
  const { tauri, ready, fatal, appInfo, updateSettings, system, latest, page, setPage, report, monitoringPaused, setMonitoringPaused } = app;
  const [compact, setCompact] = useState(false);

  useEffect(() => {
    const onResize = () => setCompact(window.innerWidth < 1120);
    onResize();
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  if (!tauri) {
    return (
      <div className="flex h-full items-center justify-center bg-bg p-6">
        <div className="max-w-lg rounded-2xl border border-line bg-surface p-8 text-center shadow-card">
          <div className="mb-4 flex justify-center">
            <BrandMark size={52} />
          </div>
          <h1 className="text-xl font-semibold text-ink">FixPilot desktop runtime required</h1>
          <p className="mt-2 text-sm leading-relaxed text-muted">
            FixPilot is a standalone desktop app. It needs the native backend to read real hardware and system data. This browser page has no access to your computer.
          </p>
          <pre className="mt-4 overflow-x-auto rounded-xl border border-line bg-raised p-3 text-left font-mono text-xs text-ink">cd fixpilot{"\n"}npm install{"\n"}npm run tauri dev</pre>
        </div>
      </div>
    );
  }

  if (fatal) {
    return (
      <div className="flex h-full items-center justify-center bg-bg p-6">
        <div className="max-w-lg rounded-2xl border border-danger/40 bg-surface p-8 text-center shadow-card">
          <div className="mb-4 flex justify-center">
            <BrandMark size={48} />
          </div>
          <h1 className="text-lg font-semibold text-ink">FixPilot could not start</h1>
          <p className="mt-2 break-words text-sm text-muted">{fatal}</p>
        </div>
      </div>
    );
  }

  if (!ready) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-4 bg-bg">
        <BrandMark size={54} />
        <div className="text-sm font-medium text-muted">Starting FixPilot…</div>
        <Spinner className="text-accent" />
      </div>
    );
  }

  const dark = document.documentElement.classList.contains("dark");
  const attention = report ? report.summary.critical + report.summary.warning : 0;

  return (
    <div className="flex h-full overflow-hidden bg-bg">
      <Sidebar page={page} onNavigate={setPage} compact={compact} version={appInfo?.version} attentionCount={attention} />
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-line bg-surface/70 px-5 backdrop-blur">
          <div className="flex min-w-0 items-center gap-2.5">
            <span className="truncate text-sm font-semibold text-ink">{PAGE_TITLES[page]}</span>
            {system?.os.hostname && !compact && (
              <span className="truncate rounded-full border border-line bg-raised px-2 py-0.5 text-[11px] text-muted">{system.os.hostname}</span>
            )}
          </div>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => setMonitoringPaused(!monitoringPaused)}
              title={monitoringPaused ? "Resume live monitoring" : "Pause live monitoring to reduce background work"}
              className="flex items-center gap-2 rounded-lg border border-line bg-raised px-2.5 py-1.5 text-xs text-muted transition hover:text-ink"
            >
              {monitoringPaused ? <Play size={13} /> : latest ? <span className="fp-pulse-dot h-2 w-2 rounded-full bg-ok" /> : <Activity size={13} />}
              <span className="tabular-nums">
                {monitoringPaused ? "Monitoring paused" : latest ? `Live · CPU ${latest.cpuUtilizationPercent.toFixed(0)}% · RAM ${latest.memoryUtilizationPercent.toFixed(0)}%` : "Starting monitor…"}
              </span>
              {monitoringPaused && <Pause size={12} className="opacity-0" />}
            </button>
            <button
              type="button"
              onClick={() => void updateSettings({ theme: dark ? "light" : "dark" })}
              title="Switch light / dark theme"
              aria-label="Switch light or dark theme"
              className="rounded-lg border border-line bg-raised p-2 text-muted transition hover:text-ink"
            >
              {dark ? <Sun size={15} /> : <Moon size={15} />}
            </button>
          </div>
        </header>
        <main className="min-h-0 flex-1 overflow-y-auto">
          <div className="mx-auto w-full max-w-[1440px] px-5 py-6 lg:px-7" key={page}>
            <div className="fp-fade">
              {page === "overview" && <Overview />}
              {page === "hardware" && <Hardware />}
              {page === "monitoring" && <Monitoring />}
              {page === "diagnostics" && <Diagnostics />}
              {page === "performance" && <Performance />}
              {page === "storage" && <Storage />}
              {page === "os" && <OperatingSystem />}
              {page === "ai" && <AiAssistant />}
              {page === "reports" && <Reports />}
              {page === "settings" && <Settings />}
            </div>
          </div>
        </main>
      </div>
      <Toasts />
    </div>
  );
}

export default function App() {
  return (
    <AppProvider>
      <Shell />
    </AppProvider>
  );
}
