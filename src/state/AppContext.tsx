import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, isTauri } from "../lib/api";
import { summarizeSamples } from "../lib/summary";
import type {
  AiAnalysis,
  AiSettings,
  AppInfo,
  AppSettings,
  BenchmarkResult,
  DiagnosticReport,
  HardwareInfo,
  MonitoringSample,
  PageId,
  SavedReport,
  SystemInfo,
} from "../types";

const MAX_SAMPLES = 720;

export const DEFAULT_SETTINGS: AppSettings = {
  theme: "dark",
  samplingIntervalMs: 2000,
  ai: { provider: "openai", model: "gpt-4o-mini", baseUrl: "", temperature: 0.2, maxTokens: 1500, saveHistory: false },
};

interface ToastItem {
  id: number;
  message: string;
  tone: "ok" | "danger" | "info";
}

interface AppContextValue {
  tauri: boolean;
  ready: boolean;
  fatal: string | null;
  appInfo: AppInfo | null;
  settings: AppSettings;
  updateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  updateAiSettings: (patch: Partial<AiSettings>) => Promise<void>;
  hardware: HardwareInfo | null;
  hardwareLoading: boolean;
  hardwareError: string | null;
  refreshHardware: (force?: boolean) => Promise<void>;
  system: SystemInfo | null;
  systemLoading: boolean;
  systemError: string | null;
  refreshSystem: (force?: boolean) => Promise<void>;
  samples: MonitoringSample[];
  latest: MonitoringSample | null;
  monitoringPaused: boolean;
  setMonitoringPaused: (v: boolean) => void;
  clearSamples: () => void;
  monitoringError: string | null;
  report: DiagnosticReport | null;
  diagnosticsRunning: boolean;
  diagnosticsError: string | null;
  runDiagnostics: () => Promise<DiagnosticReport | null>;
  reports: SavedReport[];
  reloadReports: () => Promise<void>;
  deleteReport: (id: string) => Promise<void>;
  aiHistory: AiAnalysis[];
  reloadAiHistory: () => Promise<void>;
  deleteAiEntry: (id: string) => Promise<void>;
  benchmarks: BenchmarkResult[];
  reloadBenchmarks: () => Promise<void>;
  keyStatus: Record<string, boolean>;
  refreshKeyStatus: () => Promise<void>;
  toasts: ToastItem[];
  toast: (message: string, tone?: ToastItem["tone"]) => void;
  page: PageId;
  setPage: (p: PageId) => void;
}

const AppContext = createContext<AppContextValue | null>(null);

export function useApp(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error("useApp must be used inside AppProvider");
  return ctx;
}

function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}

export function AppProvider({ children }: { children: ReactNode }) {
  const tauri = isTauri();
  const [ready, setReady] = useState(false);
  const [fatal, setFatal] = useState<string | null>(null);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [hardware, setHardware] = useState<HardwareInfo | null>(null);
  const [hardwareLoading, setHardwareLoading] = useState(false);
  const [hardwareError, setHardwareError] = useState<string | null>(null);
  const [system, setSystem] = useState<SystemInfo | null>(null);
  const [systemLoading, setSystemLoading] = useState(false);
  const [systemError, setSystemError] = useState<string | null>(null);
  const [samples, setSamples] = useState<MonitoringSample[]>([]);
  const [monitoringPaused, setMonitoringPaused] = useState(false);
  const [monitoringError, setMonitoringError] = useState<string | null>(null);
  const [report, setReport] = useState<DiagnosticReport | null>(null);
  const [diagnosticsRunning, setDiagnosticsRunning] = useState(false);
  const [diagnosticsError, setDiagnosticsError] = useState<string | null>(null);
  const [reports, setReports] = useState<SavedReport[]>([]);
  const [aiHistory, setAiHistory] = useState<AiAnalysis[]>([]);
  const [benchmarks, setBenchmarks] = useState<BenchmarkResult[]>([]);
  const [keyStatus, setKeyStatus] = useState<Record<string, boolean>>({});
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [page, setPage] = useState<PageId>("overview");

  const samplesRef = useRef<MonitoringSample[]>([]);
  const hardwareRef = useRef<HardwareInfo | null>(null);
  const settingsRef = useRef<AppSettings>(DEFAULT_SETTINGS);
  const toastId = useRef(0);
  samplesRef.current = samples;
  hardwareRef.current = hardware;
  settingsRef.current = settings;

  const toast = useCallback((message: string, tone: ToastItem["tone"] = "info") => {
    const id = ++toastId.current;
    setToasts((prev) => [...prev.slice(-3), { id, message, tone }]);
    window.setTimeout(() => setToasts((prev) => prev.filter((t) => t.id !== id)), 4500);
  }, []);

  // ---- Initial load ----
  useEffect(() => {
    if (!tauri) {
      setFatal("FixPilot is a desktop application. Start it with `npm run tauri dev` or install the FixPilot app. The browser preview has no access to hardware.");
      return;
    }
    (async () => {
      try {
        const [s, info, keys] = await Promise.all([api.getSettings(), api.getAppInfo(), api.aiKeyStatus()]);
        setSettings({ ...DEFAULT_SETTINGS, ...s, ai: { ...DEFAULT_SETTINGS.ai, ...s.ai } });
        setAppInfo(info);
        setKeyStatus(keys);
        setReady(true);
      } catch (e) {
        setFatal(`FixPilot could not start: ${errorText(e)}`);
      }
    })();
  }, [tauri]);

  const refreshHardware = useCallback(
    async (force = false) => {
      setHardwareLoading(true);
      setHardwareError(null);
      try {
        const hw = await api.collectHardware(force);
        setHardware(hw);
      } catch (e) {
        setHardwareError(errorText(e));
      } finally {
        setHardwareLoading(false);
      }
    },
    [],
  );

  const refreshSystem = useCallback(async (force = false) => {
    setSystemLoading(true);
    setSystemError(null);
    try {
      const sys = await api.collectSystem(force);
      setSystem(sys);
    } catch (e) {
      setSystemError(errorText(e));
    } finally {
      setSystemLoading(false);
    }
  }, []);

  const reloadReports = useCallback(async () => {
    try {
      setReports(await api.getReports());
    } catch {
      /* non-fatal */
    }
  }, []);
  const reloadAiHistory = useCallback(async () => {
    try {
      setAiHistory(await api.getAiHistory());
    } catch {
      /* non-fatal */
    }
  }, []);
  const reloadBenchmarks = useCallback(async () => {
    try {
      setBenchmarks(await api.getBenchmarks());
    } catch {
      /* non-fatal */
    }
  }, []);
  const refreshKeyStatus = useCallback(async () => {
    try {
      setKeyStatus(await api.aiKeyStatus());
    } catch {
      /* non-fatal */
    }
  }, []);

  useEffect(() => {
    if (!ready) return;
    void refreshHardware(false);
    void refreshSystem(false);
    void reloadReports();
    void reloadAiHistory();
    void reloadBenchmarks();
  }, [ready, refreshHardware, refreshSystem, reloadReports, reloadAiHistory, reloadBenchmarks]);

  // ---- Theme ----
  useEffect(() => {
    const apply = () => {
      const prefersDark = window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true;
      const dark = settings.theme === "dark" || (settings.theme === "system" && prefersDark);
      document.documentElement.classList.toggle("dark", dark);
    };
    apply();
    const mq = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (settings.theme === "system" && mq?.addEventListener) {
      mq.addEventListener("change", apply);
      return () => mq.removeEventListener("change", apply);
    }
  }, [settings.theme]);

  // ---- Live monitoring loop (session history, paused while the window is hidden) ----
  useEffect(() => {
    if (!ready || monitoringPaused) return;
    const interval = Math.max(1000, Math.min(10000, settings.samplingIntervalMs || 2000));
    let cancelled = false;
    let timer: number | undefined;
    const tick = async () => {
      if (cancelled) return;
      if (document.hidden) {
        timer = window.setTimeout(tick, interval);
        return;
      }
      try {
        const s = await api.getMonitoringSample();
        if (!cancelled) {
          setSamples((prev) => {
            const next = [...prev, s];
            return next.length > MAX_SAMPLES ? next.slice(next.length - MAX_SAMPLES) : next;
          });
          setMonitoringError(null);
        }
      } catch (e) {
        if (!cancelled) setMonitoringError(errorText(e));
      }
      if (!cancelled) timer = window.setTimeout(tick, interval);
    };
    timer = window.setTimeout(tick, 120);
    return () => {
      cancelled = true;
      if (timer !== undefined) window.clearTimeout(timer);
    };
  }, [ready, monitoringPaused, settings.samplingIntervalMs]);

  const clearSamples = useCallback(() => setSamples([]), []);

  const runDiagnostics = useCallback(async (): Promise<DiagnosticReport | null> => {
    setDiagnosticsRunning(true);
    setDiagnosticsError(null);
    try {
      const summary = summarizeSamples(samplesRef.current, hardwareRef.current);
      const r = await api.runDiagnostics(summary);
      setReport(r);
      await reloadReports();
      return r;
    } catch (e) {
      const msg = errorText(e);
      setDiagnosticsError(msg);
      toast(`Diagnostics failed: ${msg}`, "danger");
      return null;
    } finally {
      setDiagnosticsRunning(false);
    }
  }, [reloadReports, toast]);

  const persist = useCallback(
    async (next: AppSettings, previous: AppSettings) => {
      try {
        const saved = await api.saveSettings(next);
        const merged = { ...DEFAULT_SETTINGS, ...saved, ai: { ...DEFAULT_SETTINGS.ai, ...saved.ai } };
        settingsRef.current = merged;
        setSettings(merged);
      } catch (e) {
        settingsRef.current = previous;
        setSettings(previous);
        toast(`Could not save settings: ${errorText(e)}`, "danger");
      }
    },
    [toast],
  );

  // The ref always holds the newest settings so quick successive updates cannot overwrite each other.
  const updateSettings = useCallback(
    async (patch: Partial<AppSettings>) => {
      const previous = settingsRef.current;
      const next: AppSettings = { ...previous, ...patch };
      settingsRef.current = next;
      setSettings(next);
      await persist(next, previous);
    },
    [persist],
  );

  const updateAiSettings = useCallback(
    async (patch: Partial<AiSettings>) => {
      const previous = settingsRef.current;
      const next: AppSettings = { ...previous, ai: { ...previous.ai, ...patch } };
      settingsRef.current = next;
      setSettings(next);
      await persist(next, previous);
    },
    [persist],
  );

  const deleteReport = useCallback(
    async (id: string) => {
      try {
        await api.deleteReport(id);
        await reloadReports();
        toast("Report deleted.", "ok");
      } catch (e) {
        toast(`Could not delete report: ${errorText(e)}`, "danger");
      }
    },
    [reloadReports, toast],
  );

  const deleteAiEntry = useCallback(
    async (id: string) => {
      try {
        await api.deleteAiEntry(id);
        await reloadAiHistory();
        toast("AI analysis deleted.", "ok");
      } catch (e) {
        toast(`Could not delete analysis: ${errorText(e)}`, "danger");
      }
    },
    [reloadAiHistory, toast],
  );

  const value = useMemo<AppContextValue>(
    () => ({
      tauri,
      ready,
      fatal,
      appInfo,
      settings,
      updateSettings,
      updateAiSettings,
      hardware,
      hardwareLoading,
      hardwareError,
      refreshHardware,
      system,
      systemLoading,
      systemError,
      refreshSystem,
      samples,
      latest: samples.length ? samples[samples.length - 1] : null,
      monitoringPaused,
      setMonitoringPaused,
      clearSamples,
      monitoringError,
      report,
      diagnosticsRunning,
      diagnosticsError,
      runDiagnostics,
      reports,
      reloadReports,
      deleteReport,
      aiHistory,
      reloadAiHistory,
      deleteAiEntry,
      benchmarks,
      reloadBenchmarks,
      keyStatus,
      refreshKeyStatus,
      toasts,
      toast,
      page,
      setPage,
    }),
    [
      tauri, ready, fatal, appInfo, settings, updateSettings, updateAiSettings, hardware, hardwareLoading, hardwareError, refreshHardware,
      system, systemLoading, systemError, refreshSystem, samples, monitoringPaused, clearSamples, monitoringError, report, diagnosticsRunning,
      diagnosticsError, runDiagnostics, reports, reloadReports, deleteReport, aiHistory, reloadAiHistory, deleteAiEntry, benchmarks,
      reloadBenchmarks, keyStatus, refreshKeyStatus, toasts, toast, page,
    ],
  );

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}
