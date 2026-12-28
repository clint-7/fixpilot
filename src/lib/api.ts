import { invoke } from "@tauri-apps/api/core";
import type {
  AiAnalysis,
  AiPayloadPreview,
  AiSettings,
  AiShareOptions,
  AppInfo,
  AppSettings,
  BenchmarkResult,
  ConnectionStatus,
  DiagnosticReport,
  HardwareInfo,
  MonitoringSample,
  MonitoringSummary,
  ResetOptions,
  ResetOutcome,
  SavedReport,
  SystemInfo,
} from "../types";

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(cmd, args);
}

export const api = {
  getAppInfo: () => call<AppInfo>("get_app_info"),
  collectHardware: (force = false) => call<HardwareInfo>("collect_hardware", { force }),
  collectSystem: (force = false) => call<SystemInfo>("collect_system", { force }),
  getMonitoringSample: () => call<MonitoringSample>("get_monitoring_sample"),
  runDiagnostics: (summary: MonitoringSummary) => call<DiagnosticReport>("run_diagnostics", { summary }),

  getReports: () => call<SavedReport[]>("get_reports"),
  deleteReport: (id: string) => call<void>("delete_report", { id }),
  exportReport: (id: string, format: "json" | "markdown" | "html", destPath?: string | null) => call<string>("export_report", { id, format, destPath: destPath ?? null }),

  getAiHistory: () => call<AiAnalysis[]>("get_ai_history"),
  deleteAiEntry: (id: string) => call<void>("delete_ai_entry", { id }),

  getBenchmarks: () => call<BenchmarkResult[]>("get_benchmarks"),
  deleteBenchmark: (id: string) => call<void>("delete_benchmark", { id }),
  saveBenchmarkResult: (result: BenchmarkResult) => call<BenchmarkResult>("save_benchmark_result", { result }),
  runBenchmark: (kind: "cpu" | "ram" | "storage") => call<BenchmarkResult>("run_benchmark", { kind }),
  stopBenchmark: () => call<void>("stop_benchmark"),

  getSettings: () => call<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) => call<AppSettings>("save_settings", { settings }),
  resetApp: (options: ResetOptions) => call<ResetOutcome>("reset_app", { options }),

  saveAiKey: (provider: string, key: string) => call<void>("save_ai_key", { provider, key }),
  deleteAiKey: (provider: string) => call<boolean>("delete_ai_key", { provider }),
  aiKeyStatus: () => call<Record<string, boolean>>("ai_key_status"),
  testAiConnection: (aiSettings: AiSettings) => call<ConnectionStatus>("test_ai_connection", { aiSettings }),
  prepareAiPayload: (options: AiShareOptions) => call<AiPayloadPreview>("prepare_ai_payload", { options }),
  aiAnalyze: (payloadJson: string, question?: string | null) => call<AiAnalysis>("ai_analyze", { payloadJson, question: question ?? null }),
};

/** Native save dialog (returns null when the user cancels). */
export async function pickSavePath(defaultPath: string): Promise<string | null> {
  if (!isTauri()) return null;
  const { save } = await import("@tauri-apps/plugin-dialog");
  const ext = defaultPath.split(".").pop() ?? "json";
  const filterName = ext === "html" ? "HTML report" : ext === "md" ? "Markdown report" : "JSON report";
  const result = await save({ defaultPath, filters: [{ name: filterName, extensions: [ext] }] });
  return typeof result === "string" ? result : null;
}
