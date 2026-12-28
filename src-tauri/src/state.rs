use crate::diagnostics;
use crate::model::*;
use crate::monitor::MonitorEngine;
use crate::platform;
use crate::storage;
use crate::util::unix_now;
use crate::ai;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub struct Inner {
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    pub settings: Mutex<AppSettings>,
    pub hardware_cache: Mutex<Option<(Instant, HardwareInfo)>>,
    pub system_cache: Mutex<Option<(Instant, SystemInfo)>>,
    pub latest_report: Mutex<Option<DiagnosticReport>>,
    pub reports: Mutex<Vec<SavedReport>>,
    pub ai_history: Mutex<Vec<AiAnalysis>>,
    pub benchmarks: Mutex<Vec<BenchmarkResult>>,
    pub monitor: Mutex<MonitorEngine>,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct AppState {
    pub inner: Arc<Inner>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ResetOptions {
    pub reports: bool,
    pub ai_history: bool,
    pub benchmarks: bool,
    pub settings: bool,
    pub credentials: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ResetOutcome {
    pub removed: Vec<String>,
    pub deleted_keys: Vec<String>,
    pub messages: Vec<String>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Inner {
    pub fn load(data_dir: PathBuf, config_dir: PathBuf) -> Arc<Inner> {
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(&config_dir);
        let settings: AppSettings = storage::read_json(&config_dir.join("settings.json")).unwrap_or_else(AppSettings::default).sanitized();
        let reports: Vec<SavedReport> = storage::read_json(&data_dir.join("reports.json")).unwrap_or_default();
        let ai_history: Vec<AiAnalysis> = storage::read_json(&data_dir.join("ai_history.json")).unwrap_or_default();
        let benchmarks: Vec<BenchmarkResult> = storage::read_json(&data_dir.join("benchmarks.json")).unwrap_or_default();
        Arc::new(Inner {
            data_dir,
            config_dir,
            settings: Mutex::new(settings),
            hardware_cache: Mutex::new(None),
            system_cache: Mutex::new(None),
            latest_report: Mutex::new(None),
            reports: Mutex::new(reports),
            ai_history: Mutex::new(ai_history),
            benchmarks: Mutex::new(benchmarks),
            monitor: Mutex::new(MonitorEngine::new()),
            cancel: Arc::new(AtomicBool::new(false)),
        })
    }

    fn settings_path(&self) -> PathBuf {
        self.config_dir.join("settings.json")
    }
    fn reports_path(&self) -> PathBuf {
        self.data_dir.join("reports.json")
    }
    fn ai_history_path(&self) -> PathBuf {
        self.data_dir.join("ai_history.json")
    }
    fn benchmarks_path(&self) -> PathBuf {
        self.data_dir.join("benchmarks.json")
    }

    pub fn persist_settings(&self) -> Result<(), String> {
        let s = lock(&self.settings).clone();
        storage::write_json(&self.settings_path(), &s)
    }
    pub fn persist_reports(&self) -> Result<(), String> {
        let r = lock(&self.reports).clone();
        storage::write_json(&self.reports_path(), &r)
    }
    pub fn persist_ai_history(&self) -> Result<(), String> {
        let h = lock(&self.ai_history).clone();
        storage::write_json(&self.ai_history_path(), &h)
    }
    pub fn persist_benchmarks(&self) -> Result<(), String> {
        let b = lock(&self.benchmarks).clone();
        storage::write_json(&self.benchmarks_path(), &b)
    }

    /// Cached hardware snapshot. `force` always runs a fresh platform scan.
    pub fn hardware(&self, force: bool) -> Result<HardwareInfo, String> {
        if !force {
            if let Some((at, hw)) = lock(&self.hardware_cache).as_ref() {
                if at.elapsed() < Duration::from_secs(30) {
                    return Ok(hw.clone());
                }
            }
        }
        let base = lock(&self.monitor).base_metrics();
        let hw = platform::collect_hardware(&base);
        *lock(&self.hardware_cache) = Some((Instant::now(), hw.clone()));
        Ok(hw)
    }

    pub fn system(&self, force: bool) -> Result<SystemInfo, String> {
        if !force {
            if let Some((at, sys)) = lock(&self.system_cache).as_ref() {
                if at.elapsed() < Duration::from_secs(60) {
                    return Ok(sys.clone());
                }
            }
        }
        let (os, processes) = {
            let mut engine = lock(&self.monitor);
            engine.refresh_base();
            (engine.os_info(), engine.processes())
        };
        let sys = platform::collect_system(os, processes);
        *lock(&self.system_cache) = Some((Instant::now(), sys.clone()));
        Ok(sys)
    }

    pub fn sample_monitoring(&self) -> MonitoringSample {
        lock(&self.monitor).sample()
    }

    pub fn current_report(&self, summary: &MonitoringSummary, save: bool) -> Result<DiagnosticReport, String> {
        let hw = self.hardware(false)?;
        let sys = self.system(false)?;
        let report = diagnostics::evaluate(&hw, &sys, summary);
        *lock(&self.latest_report) = Some(report.clone());
        if save {
            let saved = SavedReport {
                id: report.id.clone(),
                generated_at: report.generated_at.clone(),
                platform: report.platform.clone(),
                report: report.clone(),
                machine: sys.os.hostname.clone(),
            };
            {
                let mut reports = lock(&self.reports);
                reports.insert(0, saved);
                reports.truncate(100);
            }
            self.persist_reports()?;
        }
        Ok(report)
    }

    pub fn push_ai_history(&self, analysis: &AiAnalysis) -> Result<(), String> {
        {
            let mut h = lock(&self.ai_history);
            h.insert(0, analysis.clone());
            h.truncate(60);
        }
        self.persist_ai_history()
    }

    pub fn push_benchmark(&self, result: &BenchmarkResult) -> Result<(), String> {
        {
            let mut b = lock(&self.benchmarks);
            b.insert(0, result.clone());
            b.truncate(60);
        }
        self.persist_benchmarks()
    }

    pub fn prepare_payload(&self, options: &AiShareOptions) -> Result<(AiPayloadPreview, (HardwareInfo, SystemInfo, DiagnosticReport)), String> {
        let hw = self.hardware(false)?;
        let sys = self.system(false)?;
        let report = lock(&self.latest_report)
            .clone()
            .unwrap_or_else(|| diagnostics::evaluate(&hw, &sys, &MonitoringSummary::default()));
        let (payload, included, excluded) = ai::build_payload(&hw, &sys, &report, options);
        let payload_json = serde_json::to_string_pretty(&payload).map_err(|e| format!("Could not prepare the payload: {}", e))?;
        let provider = lock(&self.settings).ai.provider.clone();
        let preview = AiPayloadPreview { size_bytes: payload_json.len(), payload_json, summary: included, excluded_categories: excluded, local: ai::is_local(&provider) };
        Ok((preview, (hw, sys, report)))
    }

    pub fn reset(&self, options: &ResetOptions) -> Result<ResetOutcome, String> {
        let mut outcome = ResetOutcome::default();
        if options.reports {
            lock(&self.reports).clear();
            self.persist_reports()?;
            outcome.removed.push("Diagnostic reports and scan history".into());
        }
        if options.ai_history {
            lock(&self.ai_history).clear();
            self.persist_ai_history()?;
            outcome.removed.push("AI analysis history".into());
        }
        if options.benchmarks {
            lock(&self.benchmarks).clear();
            self.persist_benchmarks()?;
            outcome.removed.push("Benchmark results".into());
        }
        if options.settings {
            let ai_save = lock(&self.settings).ai.save_history;
            let mut s = AppSettings::default();
            s.ai.save_history = ai_save;
            *lock(&self.settings) = s;
            self.persist_settings()?;
            outcome.removed.push("Settings reset to defaults".into());
        }
        if options.credentials {
            for p in ai::PROVIDERS {
                match crate::credentials::delete_key(p) {
                    Ok(true) => outcome.deleted_keys.push(p.to_string()),
                    Ok(false) => {}
                    Err(e) => outcome.messages.push(format!("{}: {}", p, e)),
                }
            }
            if outcome.deleted_keys.is_empty() && outcome.messages.is_empty() {
                outcome.messages.push("No saved API keys were found.".into());
            }
        }
        outcome.messages.push("No files outside the FixPilot data folders were touched.".into());
        Ok(outcome)
    }
}

pub fn exports_dir(inner: &Inner) -> PathBuf {
    inner.data_dir.join("exports")
}

pub fn data_file_exists(inner: &Inner) -> Vec<String> {
    let paths: [(&str, PathBuf); 4] = [
        ("settings.json", inner.settings_path()),
        ("reports.json", inner.reports_path()),
        ("ai_history.json", inner.ai_history_path()),
        ("benchmarks.json", inner.benchmarks_path()),
    ];
    paths.iter().filter(|(_, p)| Path::new(p).exists()).map(|(n, _)| (*n).to_string()).collect()
}

pub fn now_stamp() -> String {
    unix_now()
}

pub fn keep_cancel_clear(cancel: &AtomicBool) {
    cancel.store(false, Ordering::SeqCst);
}
