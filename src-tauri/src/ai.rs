//! Provider-independent AI layer.
//! FixPilot never contacts an AI provider on its own. A request is built here only after
//! the user has seen the payload and confirmed it in the UI.

use crate::model::*;
use crate::util::unix_now;
use serde_json::{json, Map, Value};
use std::time::{Duration, Instant};

pub const PROVIDERS: [&str; 5] = ["openai", "anthropic", "gemini", "openai_compatible", "ollama"];

pub fn is_local(provider: &str) -> bool {
    provider == "ollama"
}

pub fn provider_label(provider: &str) -> &'static str {
    match provider {
        "openai" => "OpenAI",
        "anthropic" => "Anthropic",
        "gemini" => "Google Gemini",
        "openai_compatible" => "OpenAI-compatible endpoint",
        "ollama" => "Ollama (local)",
        _ => "Unknown provider",
    }
}

pub fn default_base(provider: &str) -> &'static str {
    match provider {
        "openai" => "https://api.openai.com/v1",
        "anthropic" => "https://api.anthropic.com",
        "gemini" => "https://generativelanguage.googleapis.com",
        "ollama" => "http://127.0.0.1:11434",
        _ => "",
    }
}

fn is_loopback(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.starts_with("http://127.0.0.1") || lower.starts_with("http://localhost") || lower.starts_with("http://[::1]")
}

/// Validate and normalize the provider base URL. External endpoints must use HTTPS.
/// Plain HTTP is accepted only for loopback addresses (for example a local Ollama server).
pub fn effective_base(settings: &AiSettings) -> Result<String, String> {
    let provider = settings.provider.as_str();
    let raw = settings.base_url.trim().trim_end_matches('/');
    let base = if raw.is_empty() {
        default_base(provider).to_string()
    } else {
        raw.to_string()
    };
    if base.is_empty() {
        return Err("A base URL is required for an OpenAI-compatible endpoint.".into());
    }
    let lower = base.to_lowercase();
    let is_https = lower.starts_with("https://");
    let is_http = lower.starts_with("http://");
    if !is_https && !is_http {
        return Err("The base URL must start with https:// (or http:// for a local address).".into());
    }
    if is_http && !is_loopback(&base) {
        return Err("Plain HTTP is allowed only for local addresses (127.0.0.1, localhost, [::1]). Use HTTPS for remote providers so that the API key and diagnostic data stay protected.".into());
    }
    // Reject embedded credentials like https://user:pass@host.
    let after_scheme = base.split("://").nth(1).unwrap_or("");
    let host_part = after_scheme.split('/').next().unwrap_or("");
    if host_part.contains('@') {
        return Err("The base URL must not contain a user name or password.".into());
    }
    Ok(base)
}

pub fn require_model(settings: &AiSettings) -> Result<String, String> {
    let m = settings.model.trim();
    if m.is_empty() {
        Err("No model is configured. Enter a model name in Settings.".into())
    } else if m.len() > 200 || m.chars().any(|c| c.is_whitespace() || c.is_control()) {
        Err("The model name contains invalid characters.".into())
    } else {
        Ok(m.to_string())
    }
}

// ---------------------------------------------------------------------------
// Redaction
// ---------------------------------------------------------------------------

fn looks_like_secret_word(word: &str) -> bool {
    let w = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_' && c != '=' && c != ':');
    let lower = w.to_lowercase();
    // Key prefixes for common providers and source hosts.
    for prefix in ["sk-", "sk-proj-", "sk-ant-", "aiza", "ghp_", "gho_", "github_pat_", "xoxb-", "xoxp-", "akia", "hf_"] {
        if lower.starts_with(prefix) && w.len() >= prefix.len() + 10 {
            return true;
        }
    }
    for marker in ["password=", "passwd=", "pwd=", "api_key=", "apikey=", "api-key=", "token=", "access_token=", "secret=", "authorization:"] {
        if lower.contains(marker) && w.len() > marker.len() + 3 {
            return true;
        }
    }
    false
}

fn redact_word(word: &str) -> String {
    let lower = word.to_lowercase();
    if lower == "bearer" {
        return word.to_string();
    }
    if looks_like_secret_word(word) {
        // Keep the key name when it is a "name=value" pair so the text stays readable.
        for marker in ["password=", "passwd=", "pwd=", "api_key=", "apikey=", "api-key=", "token=", "access_token=", "secret="] {
            if let Some(pos) = lower.find(marker) {
                return format!("{}[redacted]", &word[..pos + marker.len()]);
            }
        }
        return "[redacted]".into();
    }
    word.to_string()
}

fn redact_user_paths(text: &str) -> String {
    let mut out = text.to_string();
    for prefix in ["C:\\Users\\", "c:\\Users\\", "/home/", "/Users/"] {
        let mut search_from = 0usize;
        while let Some(rel) = out[search_from..].find(prefix) {
            let start = search_from + rel;
            let user_start = start + prefix.len();
            let rest = &out[user_start..];
            // Only replace a real user name segment (not "[user]" already).
            let end_rel = rest.find(['\\', '/']).unwrap_or(rest.len());
            let name = &rest[..end_rel];
            if !name.is_empty() && name != "[user]" && name.len() <= 64 && !name.contains(' ') {
                out.replace_range(user_start..user_start + end_rel, "[user]");
                search_from = user_start + 6;
            } else {
                search_from = user_start;
            }
            if search_from >= out.len() {
                break;
            }
        }
    }
    out
}

/// Redact secret-like tokens, "Bearer" tokens and user names in file paths.
pub fn redact_sensitive_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let mut prev_word = String::new();
    let flush = |word: &mut String, prev: &mut String, out: &mut String| {
        if word.is_empty() {
            return;
        }
        let is_bearer_token = prev.eq_ignore_ascii_case("bearer") && word.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '.').count() >= 12;
        if is_bearer_token {
            out.push_str("[redacted]");
        } else {
            out.push_str(&redact_word(word));
        }
        *prev = word.clone();
        word.clear();
    };
    for ch in text.chars() {
        if ch.is_whitespace() {
            flush(&mut word, &mut prev_word, &mut out);
            out.push(ch);
        } else {
            word.push(ch);
        }
    }
    flush(&mut word, &mut prev_word, &mut out);
    redact_user_paths(&out)
}

fn redact_value(v: &mut Value) {
    match v {
        Value::String(s) => {
            let cleaned = redact_sensitive_text(s);
            if cleaned != *s {
                *s = cleaned;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(redact_value),
        Value::Object(map) => map.values_mut().for_each(redact_value),
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Payload building
// ---------------------------------------------------------------------------

fn mb(bytes: u64) -> f64 {
    (bytes as f64 / 1_048_576.0 * 10.0).round() / 10.0
}

/// Build the exact JSON object that will be shown to the user and sent to the provider.
/// Only whitelisted fields are copied, so new local-only fields can never leak by accident.
pub fn build_payload(hardware: &HardwareInfo, system: &SystemInfo, report: &DiagnosticReport, options: &AiShareOptions) -> (Value, Vec<String>, Vec<String>) {
    let mut included: Vec<String> = vec![];
    let mut excluded: Vec<String> = vec![];

    // Hardware: CPU, GPU, memory totals, motherboard, displays, battery, sensors.
    let mut cpu = serde_json::to_value(&hardware.cpu).unwrap_or(Value::Null);
    if !options.include_serials {
        if let Some(o) = cpu.as_object_mut() {
            o.remove("processorId");
        }
    }
    let mut motherboard = serde_json::to_value(&hardware.motherboard).unwrap_or(Value::Null);
    if !options.include_serials {
        if let Some(o) = motherboard.as_object_mut() {
            o.remove("uuid");
        }
    }
    let memory = json!({
        "totalBytes": hardware.memory.total_bytes,
        "usedBytes": hardware.memory.used_bytes,
        "availableBytes": hardware.memory.available_bytes,
        "utilizationPercent": hardware.memory.utilization_percent,
        "swapTotalBytes": hardware.memory.swap_total_bytes,
        "swapUsedBytes": hardware.memory.swap_used_bytes,
        "memoryType": hardware.memory.memory_type,
        "speedMhz": hardware.memory.speed_mhz,
        "channelConfiguration": hardware.memory.channel_configuration,
        "modulesInstalled": hardware.memory.modules.len(),
    });
    let mut memory = memory;
    if options.include_memory_modules {
        memory["modules"] = serde_json::to_value(&hardware.memory.modules).unwrap_or(Value::Null);
        included.push("Memory module details".into());
    } else {
        excluded.push("Memory module part numbers and slots".into());
    }

    let mut hardware_json = json!({
        "platform": hardware.platform,
        "cpu": cpu,
        "gpus": hardware.gpus,
        "memory": memory,
        "motherboard": motherboard,
        "displays": hardware.displays,
        "audioDevices": hardware.audio_devices,
        "battery": hardware.battery,
        "fans": hardware.fans,
        "sensors": hardware.sensors,
        "connectedDevices": hardware.connected_devices,
        "dataGaps": hardware.data_gaps,
    });
    if options.include_storage {
        hardware_json["storage"] = serde_json::to_value(&hardware.storage).unwrap_or(Value::Null);
        included.push("Storage devices and health".into());
    } else {
        excluded.push("Storage devices".into());
    }
    if options.include_network {
        hardware_json["networkAdapters"] = serde_json::to_value(&hardware.network_adapters).unwrap_or(Value::Null);
        included.push("Network adapters (MAC and IP addresses)".into());
    } else {
        excluded.push("Network adapters, MAC addresses and IP addresses".into());
    }
    if options.include_serials {
        included.push("Hardware identifiers (UUID / processor ID)".into());
    } else {
        excluded.push("Hardware identifiers (firmware UUID, processor ID)".into());
    }

    // System intelligence.
    let mut os = json!({
        "name": system.os.name,
        "version": system.os.version,
        "kernelVersion": system.os.kernel_version,
        "architecture": system.os.architecture,
        "uptimeSeconds": system.os.uptime_seconds,
        "hostname": if options.include_hostname { system.os.hostname.clone() } else { None },
    });
    if options.include_hostname {
        included.push("Computer host name".into());
    } else {
        excluded.push("Computer host name".into());
        os["hostname"] = Value::Null;
    }
    let drivers: Vec<DriverInfo> = system.drivers.iter().take(30).cloned().collect();
    let mut system_json = json!({
        "os": os,
        "driversTotal": system.drivers_total,
        "drivers": drivers,
        "driverIssues": system.driver_issues,
        "power": system.power,
        "hardwareInterfaces": system.hardware_interfaces,
        "dataGaps": system.data_gaps,
    });
    if options.include_processes {
        let procs: Vec<Value> = system.processes.iter().take(15).map(|p| json!({ "name": p.name, "pid": p.pid, "cpuPercent": p.cpu_percent, "memoryMb": mb(p.memory_bytes) })).collect();
        system_json["processes"] = Value::Array(procs);
        included.push("Top processes (name, PID, CPU, memory)".into());
    } else {
        excluded.push("Running processes".into());
    }
    if options.include_startup_apps {
        let apps: Vec<Value> = system.startup_apps.iter().take(30).map(|a| json!({ "name": a.name, "command": a.command, "location": a.location, "enabled": a.enabled })).collect();
        system_json["startupApps"] = Value::Array(apps);
        included.push("Startup applications".into());
    } else {
        excluded.push("Startup applications".into());
    }
    if options.include_services {
        let services: Vec<Value> = system.services.iter().take(40).map(|s| json!({ "name": s.name, "displayName": s.display_name, "status": s.status, "startMode": s.start_mode })).collect();
        system_json["services"] = Value::Array(services);
        included.push("Background services".into());
    } else {
        excluded.push("Background services".into());
    }
    if options.include_system_errors {
        let errs: Vec<Value> = system.system_errors.iter().take(15).map(|e| json!({ "timestamp": e.timestamp, "source": e.source, "severity": e.severity, "eventId": e.event_id, "message": e.message.chars().take(200).collect::<String>() })).collect();
        system_json["systemErrors"] = Value::Array(errs);
        included.push("Recent system errors (first 15, shortened)".into());
    } else {
        excluded.push("Recent system errors".into());
    }
    if options.include_network {
        system_json["network"] = serde_json::to_value(&system.network).unwrap_or(Value::Null);
    } else {
        excluded.push("Network configuration (gateway, DNS, IP addresses)".into());
    }

    let findings: Vec<Value> = report
        .findings
        .iter()
        .map(|f| {
            json!({
                "title": f.title, "ruleId": f.rule_id, "severity": f.severity, "classification": f.classification,
                "component": f.component, "description": f.description, "evidence": f.evidence,
                "possibleCauses": f.possible_causes, "recommendedActions": f.recommended_actions,
                "aiConfidence": f.confidence, "detectedAt": f.timestamp,
            })
        })
        .collect();

    let payload = json!({
        "app": "FixPilot",
        "schemaVersion": 1,
        "generatedAt": unix_now(),
        "important": "This payload contains only data selected by the user in FixPilot. No files, documents, credentials or API keys are included.",
        "hardware": hardware_json,
        "system": system_json,
        "diagnostics": {
            "generatedAt": report.generated_at,
            "checksRun": report.checks_run,
            "summary": report.summary,
            "findings": findings,
            "monitoring": report.monitoring,
            "dataGaps": report.data_gaps,
        },
    });
    let mut payload = payload;
    redact_value(&mut payload);
    included.insert(0, "Hardware summary (CPU, GPU, memory, motherboard, displays, battery, sensors)".into());
    included.push(format!("Diagnostic findings ({} findings)", report.findings.len()));
    included.push("Monitoring statistics from this session".into());
    (payload, included, excluded)
}

// ---------------------------------------------------------------------------
// Provider requests
// ---------------------------------------------------------------------------

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .user_agent("FixPilot/1.0 (desktop diagnostics app)")
        .build()
        .map_err(|e| format!("Could not create the network client: {}", e))
}

fn http_error_text(status: reqwest::StatusCode, body: &str) -> String {
    let snippet: String = body.chars().take(300).collect();
    match status.as_u16() {
        401 | 403 => format!("The provider rejected the credentials (HTTP {}). Check the API key and its permissions. {}", status.as_u16(), snippet),
        404 => format!("The provider returned HTTP 404. Check the model name and the base URL. {}", snippet),
        429 => format!("The provider reports a rate limit or empty quota (HTTP 429). Wait and try again, or check your plan. {}", snippet),
        500..=599 => format!("The provider had a server error (HTTP {}). Try again later. {}", status.as_u16(), snippet),
        _ => format!("The provider returned HTTP {}: {}", status.as_u16(), snippet),
    }
}

fn err_text(e: reqwest::Error) -> String {
    if e.is_timeout() {
        "The request timed out. Check the network connection or the base URL.".into()
    } else if e.is_connect() {
        "Could not connect to the provider. Check the network connection, the base URL, and that a local server is running.".into()
    } else {
        format!("Request failed: {}", e)
    }
}

struct Endpoints {
    chat: String,
    models: String,
}

fn endpoints(settings: &AiSettings) -> Result<Endpoints, String> {
    let base = effective_base(settings)?;
    let model = settings.model.trim();
    Ok(match settings.provider.as_str() {
        "openai" => Endpoints { chat: format!("{}/chat/completions", base), models: format!("{}/models", base) },
        "openai_compatible" => Endpoints { chat: format!("{}/chat/completions", base), models: format!("{}/models", base) },
        "anthropic" => Endpoints { chat: format!("{}/v1/messages", base), models: format!("{}/v1/models", base) },
        "gemini" => Endpoints { chat: format!("{}/v1beta/models/{}:generateContent", base, model), models: format!("{}/v1beta/models", base) },
        "ollama" => Endpoints { chat: format!("{}/api/chat", base), models: format!("{}/api/tags", base) },
        other => return Err(format!("Unknown AI provider: {}", other)),
    })
}

fn api_key_opt(provider: &str, key: Option<&str>) -> Result<Option<String>, String> {
    if is_local(provider) {
        return Ok(None);
    }
    match key {
        Some(k) if !k.trim().is_empty() => Ok(Some(k.trim().to_string())),
        _ => Err(format!("No API key is saved for {}. Add one in Settings.", provider_label(provider))),
    }
}

pub async fn test_connection(settings: &AiSettings, api_key: Option<&str>, model_fallback: &str) -> ConnectionStatus {
    let mut status = ConnectionStatus { ok: false, message: String::new(), models: vec![], latency_ms: None };
    let mut s = settings.clone().sanitized();
    if s.model.trim().is_empty() {
        s.model = model_fallback.trim().to_string();
    }
    let key = match api_key_opt(&s.provider, api_key) {
        Ok(k) => k,
        Err(e) => {
            status.message = e;
            return status;
        }
    };
    let eps = match endpoints(&s) {
        Ok(e) => e,
        Err(e) => {
            status.message = e;
            return status;
        }
    };
    let client = match http_client() {
        Ok(c) => c,
        Err(e) => {
            status.message = e;
            return status;
        }
    };
    let started = Instant::now();
    let mut req = client.get(&eps.models);
    req = match s.provider.as_str() {
        "openai" | "openai_compatible" => req.bearer_auth(key.unwrap_or_default()),
        "anthropic" => req.header("x-api-key", key.unwrap_or_default()).header("anthropic-version", "2023-06-01"),
        "gemini" => req.query(&[("key", key.unwrap_or_default())]),
        _ => req,
    };
    if s.provider == "gemini" {
        // The key is already in the query string; do not also send a bearer header.
    }
    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            status.message = err_text(e);
            return status;
        }
    };
    status.latency_ms = Some(started.elapsed().as_millis() as u64);
    let code = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !code.is_success() {
        status.message = http_error_text(code, &text);
        return status;
    }
    let v = serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
    let mut models: Vec<String> = vec![];
    match s.provider.as_str() {
        "openai" | "openai_compatible" => {
            if let Some(arr) = v.get("data").and_then(|d| d.as_array()) {
                for m in arr {
                    if let Some(id) = m.get("id").and_then(|i| i.as_str()) {
                        models.push(id.to_string());
                    }
                }
            }
        }
        "anthropic" => {
            if let Some(arr) = v.get("data").and_then(|d| d.as_array()) {
                for m in arr {
                    if let Some(id) = m.get("id").and_then(|i| i.as_str()) {
                        models.push(id.to_string());
                    }
                }
            }
        }
        "gemini" => {
            if let Some(arr) = v.get("models").and_then(|d| d.as_array()) {
                for m in arr {
                    if let Some(name) = m.get("name").and_then(|i| i.as_str()) {
                        models.push(name.trim_start_matches("models/").to_string());
                    }
                }
            }
        }
        "ollama" => {
            if let Some(arr) = v.get("models").and_then(|d| d.as_array()) {
                for m in arr {
                    if let Some(name) = m.get("name").and_then(|i| i.as_str()) {
                        models.push(name.to_string());
                    }
                }
            }
        }
        _ => {}
    }
    models.sort();
    models.truncate(300);
    let is_ollama = s.provider == "ollama";
    status.ok = true;
    status.models = models;
    status.message = if is_ollama {
        format!("Connected to the local Ollama server at {}. Diagnostic data stays on this computer when you use this provider.", effective_base(&s).unwrap_or_default())
    } else {
        format!("Connected to {} over a secure connection. Requests go directly from this computer to the provider.", provider_label(&s.provider))
    };
    status
}

fn system_prompt() -> &'static str {
    r#"You are the diagnostic assistant inside FixPilot, a local-first computer hardware and troubleshooting desktop app.
You receive a JSON payload that the user reviewed and chose to share. Analyze only that payload.

Strict rules:
1. Use only the data in the payload. Do NOT invent measurements, hardware models, sensor values, process names, event IDs or log lines that are not in the payload.
2. Keep facts and hypotheses separate. "facts" may contain only statements directly supported by the payload, with the numbers from the payload. "hypotheses" are possible explanations that still need confirmation.
3. Never say that a component is defective unless the payload has direct evidence (for example a SMART failure, a device error code, a critical temperature or memory pressure reading). Use confidence to show how strong the evidence is.
4. Do not give instructions that change system configuration, edit the registry, install or remove drivers, delete files, disable services, run scripts or perform automatic repairs. Recommend only safe checks and reversible steps that the user performs and controls themselves. Mention that the user should back up data before any repair.
5. If data is missing or limited, say so in "limitations" and add the tests that would confirm or reject each hypothesis in "additional_tests".
6. "documentation" may list official vendor or operating-system documentation names or stable URLs that you are confident exist. Do not invent URLs.
7. Answer in the language of the user's question, or in English when there is no question.
8. Reply with ONE JSON object and nothing else (no markdown fences, no text before or after). Use exactly these keys:
{
  "problem_identification": "string: the main problem or answer to the question",
  "severity": "info | warning | critical | unknown",
  "facts": ["string"],
  "hypotheses": ["string"],
  "evidence": ["string"],
  "possible_root_causes": ["string"],
  "confidence": 0-100 or null,
  "additional_tests": ["string"],
  "troubleshooting": ["string: safe step-by-step recommendations"],
  "documentation": ["string"],
  "limitations": ["string"]
}"#
}

fn build_messages(payload_json: &str, question: Option<&str>) -> (String, String) {
    let q = question.map(|s| s.trim()).filter(|s| !s.is_empty());
    let user = match q {
        Some(q) => format!("User question: {}\n\nDiagnostic payload (reviewed and shared by the user):\n{}", q.chars().take(2000).collect::<String>(), payload_json),
        None => format!("Please analyze this diagnostic payload:\n{}", payload_json),
    };
    (system_prompt().to_string(), user)
}

/// Check that the text the UI is about to send is a FixPilot payload and is a reasonable size.
pub fn validate_payload_json(payload_json: &str) -> Result<Value, String> {
    if payload_json.len() > 400_000 {
        return Err("The diagnostic payload is too large to send.".into());
    }
    let v: Value = serde_json::from_str(payload_json).map_err(|_| "The diagnostic payload is not valid JSON.".to_string())?;
    let obj = v.as_object().ok_or("The diagnostic payload must be a JSON object.")?;
    if obj.get("app").and_then(|a| a.as_str()) != Some("FixPilot") {
        return Err("The payload is not a FixPilot diagnostic payload.".into());
    }
    if !obj.contains_key("diagnostics") || !obj.contains_key("hardware") {
        return Err("The payload is missing the diagnostics or hardware section.".into());
    }
    Ok(v)
}

pub async fn analyze(settings: &AiSettings, api_key: Option<&str>, payload_json: &str, question: Option<&str>) -> Result<AiAnalysis, String> {
    let s = settings.clone().sanitized();
    let model = require_model(&s)?;
    let payload = validate_payload_json(payload_json)?;
    // Defense in depth: redact the payload text again right before sending.
    let cleaned_payload = redact_sensitive_text(&serde_json::to_string(&payload).map_err(|e| e.to_string())?);
    let key = api_key_opt(&s.provider, api_key)?;
    let eps = endpoints(&s)?;
    let client = http_client()?;
    let (system, user) = build_messages(&cleaned_payload, question);

    let request = match s.provider.as_str() {
        "openai" | "openai_compatible" => {
            let mut body = json!({
                "model": model,
                "messages": [{ "role": "system", "content": system }, { "role": "user", "content": user }],
                "temperature": s.temperature,
            });
            if s.provider == "openai" {
                body["response_format"] = json!({ "type": "json_object" });
            } else {
                body["max_tokens"] = json!(s.max_tokens);
            }
            client.post(&eps.chat).bearer_auth(key.unwrap_or_default()).json(&body)
        }
        "anthropic" => client
            .post(&eps.chat)
            .header("x-api-key", key.unwrap_or_default())
            .header("anthropic-version", "2023-06-01")
            .json(&json!({
                "model": model,
                "max_tokens": s.max_tokens,
                "temperature": s.temperature,
                "system": system,
                "messages": [{ "role": "user", "content": user }],
            })),
        "gemini" => client
            .post(&eps.chat)
            .query(&[("key", key.unwrap_or_default())])
            .json(&json!({
                "system_instruction": { "parts": [{ "text": system }] },
                "contents": [{ "role": "user", "parts": [{ "text": user }] }],
                "generationConfig": { "temperature": s.temperature, "maxOutputTokens": s.max_tokens, "responseMimeType": "application/json" },
            })),
        "ollama" => client.post(&eps.chat).json(&json!({
            "model": model,
            "stream": false,
            "messages": [{ "role": "system", "content": system }, { "role": "user", "content": user }],
            "format": "json",
            "options": { "temperature": s.temperature, "num_predict": s.max_tokens },
        })),
        other => return Err(format!("Unknown AI provider: {}", other)),
    };

    let resp = request.send().await.map_err(|e| err_text(e))?;
    let code = resp.status();
    let text = resp.text().await.map_err(|e| format!("Could not read the provider response: {}", e))?;
    if !code.is_success() {
        return Err(http_error_text(code, &text));
    }
    let v: Value = serde_json::from_str(&text).map_err(|_| format!("The provider returned a response that is not JSON: {}", text.chars().take(200).collect::<String>()))?;
    let raw = extract_response_text(&s.provider, &v).ok_or_else(|| "The provider response did not contain any text.".to_string())?;
    let mut analysis = parse_ai_analysis(&raw, &s.provider, &model, is_local(&s.provider));
    analysis.id = uuid::Uuid::new_v4().to_string();
    analysis.created_at = unix_now();
    Ok(analysis)
}

pub fn extract_response_text(provider: &str, v: &Value) -> Option<String> {
    match provider {
        "anthropic" => {
            let parts: Vec<String> = v.get("content")?.as_array()?.iter().filter_map(|b| b.get("text").and_then(|t| t.as_str()).map(|s| s.to_string())).collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join("\n"))
            }
        }
        "gemini" => {
            let parts = v.get("candidates")?.as_array()?.first()?.get("content")?.get("parts")?.as_array()?;
            let text: String = parts.iter().filter_map(|p| p.get("text").and_then(|t| t.as_str())).collect::<Vec<_>>().join("\n");
            if text.is_empty() {
                None
            } else {
                Some(text)
            }
        }
        "ollama" => v.get("message").and_then(|m| m.get("content")).and_then(|c| c.as_str()).map(|s| s.to_string()),
        "openai" | "openai_compatible" => v
            .get("choices")
            .and_then(|c| c.as_array())
            .and_then(|a| a.first())
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .map(|s| s.to_string()),
        _ => None,
    }
}

fn pick<'a>(obj: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    for k in keys {
        if let Some(v) = obj.get(*k) {
            if !v.is_null() {
                return Some(v);
            }
        }
    }
    None
}

fn pick_string(obj: &Map<String, Value>, keys: &[&str]) -> String {
    match pick(obj, keys) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Array(items)) => items.iter().filter_map(|i| i.as_str()).collect::<Vec<_>>().join("\n"),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn pick_list(obj: &Map<String, Value>, keys: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut push = |s: String| {
        let t = s.trim().to_string();
        if !t.is_empty() && !out.contains(&t) && out.len() < 40 {
            out.push(t.chars().take(700).collect());
        }
    };
    match pick(obj, keys) {
        Some(Value::Array(items)) => {
            for i in items {
                match i {
                    Value::String(s) => push(s.clone()),
                    Value::Number(n) => push(n.to_string()),
                    Value::Object(m) => {
                        let text = pick_string(m, &["text", "description", "title", "hypothesis", "step", "name", "url"]);
                        if !text.is_empty() {
                            push(text);
                        }
                    }
                    _ => {}
                }
            }
        }
        Some(Value::String(s)) => {
            for line in s.lines() {
                let l = line.trim().trim_start_matches(['-', '*', '•']).trim();
                if !l.is_empty() {
                    push(l.to_string());
                }
            }
        }
        _ => {}
    }
    out
}

fn normalize_severity(s: &str) -> String {
    let l = s.to_lowercase();
    if l.contains("crit") || l.contains("high") || l.contains("severe") {
        "critical".into()
    } else if l.contains("warn") || l.contains("medium") || l.contains("moderate") {
        "warning".into()
    } else if l.contains("info") || l.contains("low") || l.contains("none") || l.contains("healthy") {
        "info".into()
    } else {
        "unknown".into()
    }
}

/// Parse and validate the model's text answer into the structured analysis.
/// When the model did not return valid JSON, the raw text is kept and `parsed` is false.
pub fn parse_ai_analysis(raw: &str, provider: &str, model: &str, local: bool) -> AiAnalysis {
    let mut analysis = AiAnalysis {
        provider: provider.to_string(),
        model: model.to_string(),
        local,
        raw_text: raw.chars().take(30_000).collect(),
        ..Default::default()
    };
    let trimmed = raw.trim();
    let unfenced = trimmed.strip_prefix("```json").or_else(|| trimmed.strip_prefix("```")).unwrap_or(trimmed);
    let unfenced = unfenced.trim_start_matches("```json").trim_start_matches("```");
    let json_slice = match (unfenced.find('{'), unfenced.rfind('}')) {
        (Some(a), Some(b)) if b > a => Some(&unfenced[a..=b]),
        _ => None,
    };
    let parsed_value = json_slice.and_then(|s| serde_json::from_str::<Value>(s).ok()).and_then(|v| v.as_object().cloned());
    let Some(obj) = parsed_value else {
        analysis.problem_identification = String::new();
        analysis.severity = "unknown".into();
        analysis.limitations = vec!["The model reply was not in the expected JSON format. The raw reply is shown instead. Treat it as unverified.".into()];
        return analysis;
    };
    analysis.problem_identification = pick_string(&obj, &["problem_identification", "problemIdentification", "problem", "identification", "summary", "answer"]);
    analysis.severity = normalize_severity(&pick_string(&obj, &["severity", "severity_level"]));
    analysis.facts = pick_list(&obj, &["facts", "confirmed_facts", "observations"]);
    analysis.hypotheses = pick_list(&obj, &["hypotheses", "possible_hypotheses", "theories"]);
    analysis.evidence = pick_list(&obj, &["evidence", "supporting_evidence"]);
    analysis.possible_root_causes = pick_list(&obj, &["possible_root_causes", "possibleRootCauses", "root_causes", "causes"]);
    analysis.additional_tests = pick_list(&obj, &["additional_tests", "additionalTests", "tests", "next_tests"]);
    analysis.troubleshooting = pick_list(&obj, &["troubleshooting", "recommended_troubleshooting", "recommended_actions", "steps", "recommendations"]);
    analysis.documentation = pick_list(&obj, &["documentation", "references", "docs"]);
    analysis.limitations = pick_list(&obj, &["limitations", "limitations_and_uncertainties", "uncertainties", "caveats"]);
    analysis.confidence = match pick(&obj, &["confidence", "confidence_percent"]) {
        Some(Value::Number(n)) => n.as_f64().map(|f| {
            let v = if f <= 1.0 && f >= 0.0 { f * 100.0 } else { f };
            v.round().clamp(0.0, 100.0) as u8
        }),
        Some(Value::String(s)) => crate::platform::parse_first_number(s).map(|f| {
            let v = if f <= 1.0 && f >= 0.0 { f * 100.0 } else { f };
            v.round().clamp(0.0, 100.0) as u8
        }),
        _ => None,
    };
    analysis.parsed = true;
    if analysis.problem_identification.len() > 6000 {
        analysis.problem_identification.truncate(6000);
    }
    if analysis.limitations.is_empty() {
        analysis.limitations.push("AI analysis is based only on the shared data and can be incomplete or wrong. Confirm findings before you act.".into());
    }
    if analysis.severity == "unknown" && analysis.problem_identification.is_empty() {
        analysis.problem_identification = "The model returned an empty analysis. Try again or add more data.".into();
    }
    analysis
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn test_settings() -> AiSettings {
        AiSettings { provider: "openai".into(), model: "gpt-test".into(), base_url: String::new(), temperature: 0.2, max_tokens: 1000, save_history: false }
    }

    #[test]
    fn base_url_rules() {
        let mut s = test_settings();
        assert_eq!(effective_base(&s).unwrap(), "https://api.openai.com/v1");
        s.base_url = "http://example.com/v1".into();
        assert!(effective_base(&s).is_err(), "remote plain HTTP must be rejected");
        s.base_url = "http://127.0.0.1:11434/v1".into();
        assert!(effective_base(&s).is_ok(), "loopback HTTP is allowed");
        s.base_url = "https://user:pass@example.com/v1".into();
        assert!(effective_base(&s).is_err());
        s.base_url = "https://example.com/v1/".into();
        assert_eq!(effective_base(&s).unwrap(), "https://example.com/v1");
        s.base_url = String::new();
        s.provider = "ollama".into();
        assert_eq!(effective_base(&s).unwrap(), "http://127.0.0.1:11434");
        s.provider = "openai_compatible".into();
        assert!(effective_base(&s).is_err(), "compatible endpoint needs a base URL");
    }

    #[test]
    fn redacts_keys_tokens_and_user_paths() {
        let text = "error: Authorization: Bearer abcdefghijklmnop12345 failed; password=hunter2; key sk-proj-1234567890abcdefgh; path C:\\Users\\alice\\AppData\\file.txt and /home/bob/.config/app.conf";
        let out = redact_sensitive_text(text);
        assert!(!out.contains("abcdefghijklmnop12345"), "bearer token leaked: {}", out);
        assert!(!out.contains("hunter2"), "password leaked: {}", out);
        assert!(!out.contains("sk-proj-1234567890abcdefgh"), "api key leaked: {}", out);
        assert!(!out.contains("alice") && !out.contains("bob"), "user name leaked: {}", out);
        assert!(out.contains("password=[redacted]"), "key name should remain: {}", out);
        assert!(out.contains("C:\\Users\\[user]\\"), "path shape should remain: {}", out);
        // Normal text stays intact.
        assert_eq!(redact_sensitive_text("CPU temperature reached 91.5 °C at 14:02"), "CPU temperature reached 91.5 °C at 14:02");
    }

    fn sample_inputs() -> (HardwareInfo, SystemInfo, DiagnosticReport) {
        let mut hw = HardwareInfo { platform: "windows".into(), ..Default::default() };
        hw.cpu.model = Some("Test CPU".into());
        hw.cpu.processor_id = Some("BFEBFBFF000906EA".into());
        hw.motherboard.uuid = Some("11111111-2222-3333-4444-555555555555".into());
        hw.memory.modules.push(MemoryModule { slot: Some("DIMM_A1".into()), part_number: Some("SECRETPART".into()), capacity_bytes: Some(8 << 30), ..Default::default() });
        hw.storage.push(StorageDevice { name: "sda".into(), capacity_bytes: Some(100 << 30), free_bytes: Some(5 << 30), ..Default::default() });
        hw.network_adapters.push(NetworkAdapter { name: "eth0".into(), mac_address: Some("AA:BB:CC:DD:EE:FF".into()), ip_addresses: vec!["192.168.1.50".into()], ..Default::default() });
        let mut sys = SystemInfo::default();
        sys.os.hostname = Some("SECRET-HOSTNAME".into());
        sys.os.name = Some("Windows 11".into());
        sys.processes.push(ProcessInfo { pid: 4, name: "System".into(), cpu_percent: 1.0, memory_bytes: 1024 });
        sys.startup_apps.push(StartupApp { name: "Updater".into(), command: Some("C:\\Users\\alice\\AppData\\updater.exe /token=abcdef1234567890".into()), location: Some("HKCU Run".into()), enabled: Some(true) });
        sys.system_errors.push(SystemError { timestamp: "t".into(), source: "disk".into(), severity: "error".into(), event_id: Some("7".into()), message: "password=hunter2 repeated".into() });
        let report = DiagnosticReport { generated_at: unix_now(), platform: "windows".into(), checks_run: 13, findings: vec![], ..Default::default() };
        (hw, sys, report)
    }

    #[test]
    fn default_payload_excludes_sensitive_fields() {
        let (hw, sys, report) = sample_inputs();
        let (payload, included, excluded) = build_payload(&hw, &sys, &report, &AiShareOptions::default());
        let text = payload.to_string();
        assert!(!text.contains("SECRET-HOSTNAME"), "hostname must be excluded by default");
        assert!(!text.contains("BFEBFBFF000906EA"), "processor id must be excluded by default");
        assert!(!text.contains("11111111-2222-3333-4444-555555555555"), "uuid must be excluded");
        assert!(!text.contains("SECRETPART"), "memory module part numbers excluded by default");
        assert!(!text.contains("AA:BB:CC:DD:EE:FF"), "MAC address excluded by default");
        assert!(!text.contains("192.168.1.50"), "IP address excluded by default");
        assert!(text.contains("Test CPU"));
        // Every optional (sensitive) category is off by default: storage, processes,
        // startup apps, services, system errors and network.
        assert!(!text.contains("Updater"), "startup apps excluded by default");
        assert!(!text.contains("hunter2"), "system errors excluded by default");
        assert!(!text.contains("sda"), "storage excluded by default");
        assert!(!included.iter().any(|i| i.contains("Storage") || i.contains("Startup") || i.contains("processes") || i.contains("errors")));
        assert!(excluded.iter().any(|i| i.contains("Storage")));
        assert!(excluded.iter().any(|i| i.contains("Startup applications")));
        assert!(excluded.iter().any(|i| i.contains("Running processes")));
        assert!(excluded.iter().any(|i| i.contains("Recent system errors")));
        assert!(excluded.iter().any(|i| i.contains("host name")));
    }

    #[test]
    fn options_include_chosen_categories_and_redact_secrets() {
        let (hw, sys, report) = sample_inputs();
        let opts = AiShareOptions {
            include_hostname: true,
            include_network: true,
            include_serials: true,
            include_memory_modules: true,
            include_storage: true,
            include_processes: true,
            include_startup_apps: true,
            include_system_errors: true,
            ..Default::default()
        };
        let (payload, _, _) = build_payload(&hw, &sys, &report, &opts);
        let text = payload.to_string();
        assert!(text.contains("SECRET-HOSTNAME"));
        assert!(text.contains("AA:BB:CC:DD:EE:FF"));
        assert!(text.contains("SECRETPART"));
        assert!(text.contains("Updater"));
        assert!(text.contains("sda"));
        // Secrets inside free text are always scrubbed, even when the category is included.
        assert!(!text.contains("abcdef1234567890"), "token inside command must be redacted");
        assert!(!text.contains("hunter2"), "password inside error must be redacted");
        // User name in a startup command must be redacted.
        assert!(!text.contains("alice"), "user name leaked through startup command");
        assert!(text.contains("[user]"));
    }

    #[test]
    fn validates_payload_shape() {
        assert!(validate_payload_json("not json").is_err());
        assert!(validate_payload_json("{\"app\":\"Other\",\"diagnostics\":{},\"hardware\":{}}").is_err());
        assert!(validate_payload_json("{\"app\":\"FixPilot\",\"diagnostics\":{},\"hardware\":{}}").is_ok());
        assert!(validate_payload_json("{\"app\":\"FixPilot\",\"diagnostics\":{}}").is_err());
    }

    #[test]
    fn parses_structured_ai_reply() {
        let raw = "```json\n{\n  \"problem_identification\": \"Possible thermal throttling\",\n  \"severity\": \"High\",\n  \"facts\": [\"CPU reached 97 C\"],\n  \"hypotheses\": [\"Dust in the cooler\"],\n  \"evidence\": [\"Peak CPU temperature 97 C\"],\n  \"possible_root_causes\": [\"Blocked airflow\"],\n  \"confidence\": 72,\n  \"additional_tests\": [\"Compare idle and load temperatures\"],\n  \"troubleshooting\": [\"Clean the cooler while the computer is off\"],\n  \"documentation\": [\"Vendor thermal guide\"],\n  \"limitations\": [\"Fan speed was not available\"]\n}\n```";
        let a = parse_ai_analysis(raw, "openai", "gpt-test", false);
        assert!(a.parsed);
        assert_eq!(a.severity, "critical");
        assert_eq!(a.confidence, Some(72));
        assert_eq!(a.hypotheses, vec!["Dust in the cooler"]);
        assert_eq!(a.limitations, vec!["Fan speed was not available"]);
        assert!(!a.local);
    }

    #[test]
    fn handles_non_json_and_bad_confidence() {
        let a = parse_ai_analysis("I think your PC is hot.", "ollama", "llama3", true);
        assert!(!a.parsed);
        assert!(a.raw_text.contains("hot"));
        assert!(a.local);
        assert!(!a.limitations.is_empty());

        let b = parse_ai_analysis("{\"problem_identification\":\"x\",\"severity\":\"low\",\"confidence\":0.8,\"limitations\":[]}", "gemini", "m", false);
        assert!(b.parsed);
        assert_eq!(b.severity, "info");
        assert_eq!(b.confidence, Some(80));
        assert!(!b.limitations.is_empty(), "a default limitation is added");
    }

    #[test]
    fn extracts_provider_response_text() {
        let openai: Value = serde_json::from_str("{\"choices\":[{\"message\":{\"content\":\"hello\"}}]}").unwrap();
        assert_eq!(extract_response_text("openai", &openai).as_deref(), Some("hello"));
        let anthropic: Value = serde_json::from_str("{\"content\":[{\"type\":\"text\",\"text\":\"a\"},{\"type\":\"text\",\"text\":\"b\"}]}").unwrap();
        assert_eq!(extract_response_text("anthropic", &anthropic).as_deref(), Some("a\nb"));
        let gemini: Value = serde_json::from_str("{\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"g\"}]}}]}").unwrap();
        assert_eq!(extract_response_text("gemini", &gemini).as_deref(), Some("g"));
        let ollama: Value = serde_json::from_str("{\"message\":{\"content\":\"o\"}}").unwrap();
        assert_eq!(extract_response_text("ollama", &ollama).as_deref(), Some("o"));
        assert!(extract_response_text("openai", &json!({"error": "x"})).is_none());
    }
}
