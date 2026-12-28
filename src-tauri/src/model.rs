use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Hardware
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CpuInfo {
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub architecture: Option<String>,
    pub physical_cores: Option<u32>,
    pub logical_cores: Option<u32>,
    pub base_frequency_mhz: Option<f64>,
    pub current_frequency_mhz: Option<f64>,
    pub max_frequency_mhz: Option<f64>,
    pub utilization_percent: Option<f32>,
    pub temperature_c: Option<f32>,
    pub power_watts: Option<f32>,
    pub socket: Option<String>,
    pub cache_l2_kb: Option<u64>,
    pub cache_l3_kb: Option<u64>,
    pub processor_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GpuInfo {
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub kind: Option<String>,
    pub dedicated_memory_bytes: Option<u64>,
    pub shared_memory_bytes: Option<u64>,
    pub utilization_percent: Option<f32>,
    pub temperature_c: Option<f32>,
    pub core_clock_mhz: Option<f64>,
    pub memory_clock_mhz: Option<f64>,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    pub power_watts: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MemoryModule {
    pub slot: Option<String>,
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
    pub capacity_bytes: Option<u64>,
    pub speed_mhz: Option<u32>,
    pub configured_speed_mhz: Option<u32>,
    pub memory_type: Option<String>,
    pub form_factor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MemoryHardware {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub utilization_percent: f32,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub memory_type: Option<String>,
    pub speed_mhz: Option<u32>,
    pub channel_configuration: Option<String>,
    pub modules: Vec<MemoryModule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MotherboardInfo {
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub version: Option<String>,
    pub bios_vendor: Option<String>,
    pub bios_version: Option<String>,
    pub bios_date: Option<String>,
    pub firmware_mode: Option<String>,
    pub system_manufacturer: Option<String>,
    pub system_model: Option<String>,
    pub uuid: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct StorageDevice {
    pub name: String,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub kind: Option<String>,
    pub interface: Option<String>,
    pub capacity_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub file_system: Option<String>,
    pub mount_point: Option<String>,
    pub firmware: Option<String>,
    pub smart_status: Option<String>,
    pub temperature_c: Option<f32>,
    pub health_percent: Option<f32>,
    pub power_on_hours: Option<u64>,
    pub read_errors: Option<u64>,
    pub write_errors: Option<u64>,
    pub media_errors: Option<u64>,
    pub percentage_used: Option<f32>,
    pub prediction_failure: Option<bool>,
    pub is_removable: Option<bool>,
    pub details: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DisplayInfo {
    pub name: String,
    pub manufacturer: Option<String>,
    pub year: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub refresh_rate_hz: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SimpleDevice {
    pub name: String,
    pub manufacturer: Option<String>,
    pub status: Option<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct NetworkAdapter {
    pub name: String,
    pub manufacturer: Option<String>,
    pub mac_address: Option<String>,
    pub speed_bps: Option<u64>,
    pub adapter_type: Option<String>,
    pub ip_addresses: Vec<String>,
    pub gateways: Vec<String>,
    pub dns_servers: Vec<String>,
    pub dhcp_enabled: Option<bool>,
    pub connected: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BatteryInfo {
    pub name: String,
    pub charge_percent: Option<f32>,
    pub status: Option<String>,
    pub design_capacity_mwh: Option<f64>,
    pub full_capacity_mwh: Option<f64>,
    pub current_capacity_mwh: Option<f64>,
    pub health_percent: Option<f32>,
    pub cycle_count: Option<u32>,
    pub voltage_mv: Option<f64>,
    pub estimated_time_min: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FanInfo {
    pub name: String,
    pub speed_rpm: Option<f64>,
    pub percent: Option<f64>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SensorInfo {
    pub name: String,
    pub kind: String,
    pub value: f64,
    pub unit: String,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct HardwareInfo {
    pub cpu: CpuInfo,
    pub gpus: Vec<GpuInfo>,
    pub memory: MemoryHardware,
    pub motherboard: MotherboardInfo,
    pub storage: Vec<StorageDevice>,
    pub displays: Vec<DisplayInfo>,
    pub audio_devices: Vec<SimpleDevice>,
    pub network_adapters: Vec<NetworkAdapter>,
    pub battery: Option<BatteryInfo>,
    pub fans: Vec<FanInfo>,
    pub sensors: Vec<SensorInfo>,
    pub connected_devices: Vec<SimpleDevice>,
    pub platform: String,
    pub collected_at: String,
    pub data_gaps: Vec<String>,
}

// ---------------------------------------------------------------------------
// System intelligence
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct OsInfo {
    pub name: Option<String>,
    pub version: Option<String>,
    pub kernel_version: Option<String>,
    pub architecture: Option<String>,
    pub hostname: Option<String>,
    pub install_date: Option<String>,
    pub uptime_seconds: u64,
    pub boot_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DriverInfo {
    pub name: String,
    pub version: Option<String>,
    pub provider: Option<String>,
    pub date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DriverIssue {
    pub device: String,
    pub error_code: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct StartupApp {
    pub name: String,
    pub command: Option<String>,
    pub location: Option<String>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ServiceInfo {
    pub name: String,
    pub display_name: Option<String>,
    pub status: Option<String>,
    pub start_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SystemError {
    pub timestamp: String,
    pub source: String,
    pub severity: String,
    pub event_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PowerConfig {
    pub active_scheme: Option<String>,
    pub battery_saver: Option<bool>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct NetworkInterfaceConfig {
    pub name: String,
    pub ip_addresses: Vec<String>,
    pub gateway: Option<String>,
    pub dns_servers: Vec<String>,
    pub dhcp_enabled: Option<bool>,
    pub up: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct NetworkConfig {
    pub default_gateway: Option<String>,
    pub dns_servers: Vec<String>,
    pub interfaces: Vec<NetworkInterfaceConfig>,
    pub gateway_reachable: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SystemInfo {
    pub os: OsInfo,
    pub drivers_total: usize,
    pub drivers: Vec<DriverInfo>,
    pub driver_issues: Vec<DriverIssue>,
    pub processes: Vec<ProcessInfo>,
    pub startup_apps: Vec<StartupApp>,
    pub services: Vec<ServiceInfo>,
    pub system_errors: Vec<SystemError>,
    pub power: PowerConfig,
    pub network: NetworkConfig,
    pub hardware_interfaces: Vec<String>,
    pub collected_at: String,
    pub data_gaps: Vec<String>,
}

// ---------------------------------------------------------------------------
// Live monitoring
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SensorReading {
    pub label: String,
    pub value_c: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FanReading {
    pub label: String,
    pub rpm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GpuSample {
    pub name: String,
    pub utilization_percent: Option<f32>,
    pub temperature_c: Option<f32>,
    pub memory_used_bytes: Option<u64>,
    pub memory_total_bytes: Option<u64>,
    pub core_clock_mhz: Option<f64>,
    pub memory_clock_mhz: Option<f64>,
    pub power_watts: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ClockReading {
    pub label: String,
    pub mhz: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MonitoringSample {
    pub timestamp: String,
    pub uptime_seconds: u64,
    pub cpu_utilization_percent: f32,
    pub cpu_per_core: Vec<f32>,
    pub cpu_frequency_mhz: Option<f64>,
    pub cpu_temperature_c: Option<f32>,
    pub cpu_power_watts: Option<f32>,
    pub memory_used_bytes: u64,
    pub memory_total_bytes: u64,
    pub memory_utilization_percent: f32,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
    pub gpu: Option<GpuSample>,
    pub disk_read_bytes_per_sec: u64,
    pub disk_write_bytes_per_sec: u64,
    pub network_received_bytes_per_sec: u64,
    pub network_transmitted_bytes_per_sec: u64,
    pub temperatures: Vec<SensorReading>,
    pub fans: Vec<FanReading>,
    pub clocks: Vec<ClockReading>,
    pub battery_percent: Option<f32>,
    pub battery_status: Option<String>,
    pub battery_power_watts: Option<f32>,
    pub battery_time_remaining_min: Option<u32>,
}

/// Session summary computed by the frontend from monitoring samples.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MonitoringSummary {
    pub sample_count: u32,
    pub window_seconds: u64,
    pub cpu_avg_percent: f32,
    pub cpu_max_percent: f32,
    pub cpu_samples_above_90: u32,
    pub cpu_temp_max_c: Option<f32>,
    pub mem_avg_percent: f32,
    pub mem_max_percent: f32,
    pub mem_min_available_percent: Option<f32>,
    pub swap_used_percent_max: Option<f32>,
    pub gpu_temp_max_c: Option<f32>,
    pub gpu_util_max_percent: Option<f32>,
    pub disk_read_max_mb_s: Option<f32>,
    pub disk_write_max_mb_s: Option<f32>,
    pub disk_busy_percent_max: Option<f32>,
    pub battery_health_percent: Option<f32>,
    pub battery_cycle_count: Option<u32>,
    pub cpu_throttle_suspected: bool,
}

// ---------------------------------------------------------------------------
// Diagnostics
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Finding {
    pub id: String,
    pub rule_id: String,
    pub title: String,
    pub description: String,
    /// "critical" | "warning" | "info"
    pub severity: String,
    /// "confirmed" | "warning" | "potential"
    pub classification: String,
    pub component: String,
    pub evidence: Vec<String>,
    pub possible_causes: Vec<String>,
    pub recommended_actions: Vec<String>,
    pub confidence: u8,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DiagnosticSummary {
    pub critical: u32,
    pub warning: u32,
    pub info: u32,
    pub confirmed: u32,
    pub potential: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DiagnosticReport {
    pub id: String,
    pub generated_at: String,
    pub platform: String,
    pub findings: Vec<Finding>,
    pub summary: DiagnosticSummary,
    pub checks_run: usize,
    pub data_gaps: Vec<String>,
    pub monitoring: MonitoringSummary,
}

// ---------------------------------------------------------------------------
// Reports / history
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedReport {
    pub id: String,
    pub generated_at: String,
    pub platform: String,
    pub report: DiagnosticReport,
    pub machine: Option<String>,
}

// ---------------------------------------------------------------------------
// AI
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AiSettings {
    /// "openai" | "anthropic" | "gemini" | "openai_compatible" | "ollama"
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub temperature: f32,
    pub max_tokens: u32,
    pub save_history: bool,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: "openai".into(),
            model: "gpt-4o-mini".into(),
            base_url: String::new(),
            temperature: 0.2,
            max_tokens: 1500,
            save_history: false,
        }
    }
}

impl AiSettings {
    pub fn sanitized(mut self) -> Self {
        let p = self.provider.trim().to_lowercase();
        self.provider = match p.as_str() {
            "openai" | "anthropic" | "gemini" | "openai_compatible" | "ollama" => p,
            _ => "openai".into(),
        };
        self.model = self.model.trim().to_string();
        self.base_url = self.base_url.trim().trim_end_matches('/').to_string();
        self.temperature = if self.temperature.is_finite() {
            self.temperature.clamp(0.0, 2.0)
        } else {
            0.2
        };
        self.max_tokens = self.max_tokens.clamp(128, 8192);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    /// "dark" | "light" | "system"
    pub theme: String,
    pub sampling_interval_ms: u64,
    pub ai: AiSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            sampling_interval_ms: 2000,
            ai: AiSettings::default(),
        }
    }
}

impl AppSettings {
    pub fn sanitized(mut self) -> Self {
        if !matches!(self.theme.as_str(), "dark" | "light" | "system") {
            self.theme = "dark".into();
        }
        self.sampling_interval_ms = self.sampling_interval_ms.clamp(1000, 10000);
        self.ai = self.ai.sanitized();
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AiShareOptions {
    pub include_hardware: bool,
    pub include_memory_modules: bool,
    pub include_storage: bool,
    pub include_network: bool,
    pub include_processes: bool,
    pub include_startup_apps: bool,
    pub include_services: bool,
    pub include_system_errors: bool,
    pub include_hostname: bool,
    pub include_serials: bool,
}

impl Default for AiShareOptions {
    fn default() -> Self {
        // Only hardware summary, findings and monitoring statistics are shared unless the
        // user turns on a sensitive category. This matches the UI text and privacy document.
        Self {
            include_hardware: true,
            include_memory_modules: false,
            include_storage: false,
            include_network: false,
            include_processes: false,
            include_startup_apps: false,
            include_services: false,
            include_system_errors: false,
            include_hostname: false,
            include_serials: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AiPayloadPreview {
    pub payload_json: String,
    pub size_bytes: usize,
    pub summary: Vec<String>,
    pub excluded_categories: Vec<String>,
    pub local: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AiAnalysis {
    pub id: String,
    pub created_at: String,
    pub provider: String,
    pub model: String,
    pub local: bool,
    pub parsed: bool,
    pub problem_identification: String,
    pub severity: String,
    pub facts: Vec<String>,
    pub hypotheses: Vec<String>,
    pub evidence: Vec<String>,
    pub possible_root_causes: Vec<String>,
    pub confidence: Option<u8>,
    pub additional_tests: Vec<String>,
    pub troubleshooting: Vec<String>,
    pub documentation: Vec<String>,
    pub limitations: Vec<String>,
    pub raw_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ConnectionStatus {
    pub ok: bool,
    pub message: String,
    pub models: Vec<String>,
    pub latency_ms: Option<u64>,
}

// ---------------------------------------------------------------------------
// Benchmarks
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BenchmarkResult {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub score: f64,
    pub score_unit: String,
    pub duration_ms: u64,
    pub stopped: bool,
    pub metrics: Vec<BenchmarkMetric>,
    pub conditions: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BenchmarkMetric {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppInfo {
    pub name: String,
    pub tagline: String,
    pub version: String,
    pub platform: String,
    pub data_dir: String,
    pub config_dir: String,
    pub log_dir: String,
}
