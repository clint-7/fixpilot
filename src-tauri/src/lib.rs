//! FixPilot backend: Tauri 2 commands, local storage and platform diagnostics.

pub mod ai;
pub mod benchmark;
pub mod credentials;
pub mod diagnostics;
pub mod model;
pub mod monitor;
pub mod platform;
pub mod state;
pub mod storage;
pub mod util;

use model::*;
use state::{exports_dir, AppState, Inner, ResetOptions, ResetOutcome};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use tauri::Manager;

type CmdResult<T> = Result<T, String>;

#[tauri::command]
fn get_app_info(state: tauri::State<'_, AppState>) -> AppInfo {
    AppInfo {
        name: "FixPilot".into(),
        tagline: "Your computer. Fully understood.".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        platform: platform::platform_name().into(),
        data_dir: state.inner.data_dir.to_string_lossy().to_string(),
        config_dir: state.inner.config_dir.to_string_lossy().to_string(),
        log_dir: exports_dir(&state.inner).to_string_lossy().to_string(),
    }
}

#[tauri::command]
async fn collect_hardware(state: tauri::State<'_, AppState>, force: Option<bool>) -> CmdResult<HardwareInfo> {
    let inner = state.inner.clone();
    tauri::async_runtime::spawn_blocking(move || inner.hardware(force.unwrap_or(false)))
        .await
        .map_err(|e| format!("Hardware scan failed: {}", e))?
}

#[tauri::command]
async fn collect_system(state: tauri::State<'_, AppState>, force: Option<bool>) -> CmdResult<SystemInfo> {
    let inner = state.inner.clone();
    tauri::async_runtime::spawn_blocking(move || inner.system(force.unwrap_or(false)))
        .await
        .map_err(|e| format!("System scan failed: {}", e))?
}

#[tauri::command]
async fn get_monitoring_sample(state: tauri::State<'_, AppState>) -> CmdResult<MonitoringSample> {
    let inner = state.inner.clone();
    tauri::async_runtime::spawn_blocking(move || inner.sample_monitoring())
        .await
        .map_err(|e| format!("Monitoring sample failed: {}", e))
}

#[tauri::command]
async fn run_diagnostics(state: tauri::State<'_, AppState>, summary: MonitoringSummary) -> CmdResult<DiagnosticReport> {
    let inner = state.inner.clone();
    tauri::async_runtime::spawn_blocking(move || inner.current_report(&summary, true))
        .await
        .map_err(|e| format!("Diagnostics failed: {}", e))?
}

// ---------------------------------------------------------------------------
// Reports, history and benchmarks
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_reports(state: tauri::State<'_, AppState>) -> Vec<SavedReport> {
    state.inner.reports.lock().map(|r| r.clone()).unwrap_or_default()
}

#[tauri::command]
fn delete_report(state: tauri::State<'_, AppState>, id: String) -> CmdResult<()> {
    {
        let mut reports = state.inner.reports.lock().map_err(|_| "Report store is busy.".to_string())?;
        reports.retain(|r| r.id != id);
    }
    state.inner.persist_reports()
}

#[tauri::command]
fn export_report(state: tauri::State<'_, AppState>, id: String, format: String, dest_path: Option<String>) -> CmdResult<String> {
    let saved = {
        let reports = state.inner.reports.lock().map_err(|_| "Report store is busy.".to_string())?;
        reports.iter().find(|r| r.id == id).cloned().ok_or_else(|| "The report was not found.".to_string())?
    };
    storage::export_report_file(&saved, &format, dest_path.as_deref(), &exports_dir(&state.inner))
}

#[tauri::command]
fn get_ai_history(state: tauri::State<'_, AppState>) -> Vec<AiAnalysis> {
    state.inner.ai_history.lock().map(|h| h.clone()).unwrap_or_default()
}

#[tauri::command]
fn delete_ai_entry(state: tauri::State<'_, AppState>, id: String) -> CmdResult<()> {
    {
        let mut h = state.inner.ai_history.lock().map_err(|_| "AI history is busy.".to_string())?;
        h.retain(|a| a.id != id);
    }
    state.inner.persist_ai_history()
}

#[tauri::command]
fn get_benchmarks(state: tauri::State<'_, AppState>) -> Vec<BenchmarkResult> {
    state.inner.benchmarks.lock().map(|b| b.clone()).unwrap_or_default()
}

#[tauri::command]
fn delete_benchmark(state: tauri::State<'_, AppState>, id: String) -> CmdResult<()> {
    {
        let mut b = state.inner.benchmarks.lock().map_err(|_| "Benchmark store is busy.".to_string())?;
        b.retain(|x| x.id != id);
    }
    state.inner.persist_benchmarks()
}

/// Save a result produced on the frontend (the GPU benchmark runs in the WebView with WebGL).
#[tauri::command]
fn save_benchmark_result(state: tauri::State<'_, AppState>, mut result: BenchmarkResult) -> CmdResult<BenchmarkResult> {
    if result.kind.is_empty() || result.kind.len() > 32 {
        return Err("Invalid benchmark result.".into());
    }
    if result.id.trim().is_empty() {
        result.id = uuid::Uuid::new_v4().to_string();
    }
    if result.created_at.trim().is_empty() {
        result.created_at = util::unix_now();
    }
    state.inner.push_benchmark(&result)?;
    Ok(result)
}

#[tauri::command]
async fn run_benchmark(state: tauri::State<'_, AppState>, kind: String) -> CmdResult<BenchmarkResult> {
    let inner: std::sync::Arc<Inner> = state.inner.clone();
    let k = kind.trim().to_lowercase();
    if !matches!(k.as_str(), "cpu" | "ram" | "storage") {
        return Err(format!("Unknown benchmark: {}", kind));
    }
    inner.cancel.store(false, Ordering::SeqCst);
    let cancel = inner.cancel.clone();
    let result = tauri::async_runtime::spawn_blocking(move || benchmark::run(&k, cancel))
        .await
        .map_err(|e| format!("Benchmark failed: {}", e))??;
    inner.push_benchmark(&result)?;
    Ok(result)
}

#[tauri::command]
fn stop_benchmark(state: tauri::State<'_, AppState>) {
    state.inner.cancel.store(true, Ordering::SeqCst);
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_settings(state: tauri::State<'_, AppState>) -> AppSettings {
    state.inner.settings.lock().map(|s| s.clone()).unwrap_or_default().sanitized()
}

#[tauri::command]
fn save_settings(state: tauri::State<'_, AppState>, settings: AppSettings) -> CmdResult<AppSettings> {
    let clean = settings.sanitized();
    {
        let mut s = state.inner.settings.lock().map_err(|_| "Settings are busy.".to_string())?;
        *s = clean.clone();
    }
    state.inner.persist_settings()?;
    Ok(clean)
}

#[tauri::command]
fn reset_app(state: tauri::State<'_, AppState>, options: ResetOptions) -> CmdResult<ResetOutcome> {
    state.inner.reset(&options)
}

// ---------------------------------------------------------------------------
// AI configuration and analysis
// ---------------------------------------------------------------------------

#[tauri::command]
fn save_ai_key(provider: String, key: String) -> CmdResult<()> {
    credentials::save_key(&provider, &key)
}

#[tauri::command]
fn delete_ai_key(provider: String) -> CmdResult<bool> {
    credentials::delete_key(&provider)
}

#[tauri::command]
fn ai_key_status() -> BTreeMap<String, bool> {
    let mut map = BTreeMap::new();
    for p in ai::PROVIDERS {
        map.insert(p.to_string(), credentials::has_key(p));
    }
    map
}

#[tauri::command]
async fn test_ai_connection(ai_settings: AiSettings) -> CmdResult<ConnectionStatus> {
    let s = ai_settings.clone().sanitized();
    let key = if ai::is_local(&s.provider) { None } else { credentials::get_key(&s.provider)? };
    Ok(ai::test_connection(&s, key.as_deref(), &ai_settings.model).await)
}

#[tauri::command]
async fn prepare_ai_payload(state: tauri::State<'_, AppState>, options: AiShareOptions) -> CmdResult<AiPayloadPreview> {
    let inner = state.inner.clone();
    let prepared = tauri::async_runtime::spawn_blocking(move || inner.prepare_payload(&options))
        .await
        .map_err(|e| format!("Could not prepare the payload: {}", e))??;
    Ok(prepared.0)
}

#[tauri::command]
async fn ai_analyze(state: tauri::State<'_, AppState>, payload_json: String, question: Option<String>) -> CmdResult<AiAnalysis> {
    let inner = state.inner.clone();
    let settings = inner.settings.lock().map(|s| s.ai.clone()).map_err(|_| "Settings are busy.".to_string())?.sanitized();
    let key = if ai::is_local(&settings.provider) { None } else { credentials::get_key(&settings.provider)? };
    let analysis = ai::analyze(&settings, key.as_deref(), &payload_json, question.as_deref()).await?;
    if settings.save_history {
        // Saving is best effort; a storage problem must not hide the analysis.
        let _ = inner.push_ai_history(&analysis);
    }
    Ok(analysis)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir().unwrap_or_else(|_| std::path::PathBuf::from("fixpilot-config"));
            let data_dir = app.path().app_data_dir().unwrap_or_else(|_| std::path::PathBuf::from("fixpilot-data"));
            app.manage(AppState { inner: Inner::load(data_dir, config_dir) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            collect_hardware,
            collect_system,
            get_monitoring_sample,
            run_diagnostics,
            get_reports,
            delete_report,
            export_report,
            get_ai_history,
            delete_ai_entry,
            get_benchmarks,
            delete_benchmark,
            save_benchmark_result,
            run_benchmark,
            stop_benchmark,
            get_settings,
            save_settings,
            reset_app,
            save_ai_key,
            delete_ai_key,
            ai_key_status,
            test_ai_connection,
            prepare_ai_payload,
            ai_analyze
        ])
        .run(tauri::generate_context!())
        .expect("error while running FixPilot");
}
