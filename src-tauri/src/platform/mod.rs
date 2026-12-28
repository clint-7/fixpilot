use crate::model::*;

#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod imp;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
#[path = "unsupported.rs"]
mod imp;

/// Basic values that come from the shared cross-platform layer (sysinfo).
#[derive(Debug, Clone, Default)]
pub struct BaseMetrics {
    pub cpu_brand: Option<String>,
    pub architecture: Option<String>,
    pub physical_cores: Option<u32>,
    pub logical_cores: Option<u32>,
    pub cpu_utilization_percent: Option<f32>,
    pub cpu_frequency_mhz: Option<f64>,
    pub memory_total_bytes: u64,
    pub memory_used_bytes: u64,
    pub memory_available_bytes: u64,
    pub memory_utilization_percent: f32,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
}

/// Native sensor values collected for one live monitoring sample.
#[derive(Debug, Clone, Default)]
pub struct PlatformSample {
    pub cpu_temperature_c: Option<f32>,
    pub cpu_power_watts: Option<f32>,
    pub temperatures: Vec<SensorReading>,
    pub fans: Vec<FanReading>,
    pub clocks: Vec<ClockReading>,
    pub gpu: Option<GpuSample>,
    pub battery_percent: Option<f32>,
    pub battery_status: Option<String>,
    pub battery_power_watts: Option<f32>,
    pub battery_time_remaining_min: Option<u32>,
}

pub fn platform_name() -> &'static str {
    imp::platform_name()
}

pub fn collect_hardware(base: &BaseMetrics) -> HardwareInfo {
    imp::collect_hardware(base)
}

pub fn collect_system(os: OsInfo, processes: Vec<ProcessInfo>) -> SystemInfo {
    imp::collect_system(os, processes)
}

pub fn sample_platform() -> PlatformSample {
    imp::sample_platform()
}

/// Small helper shared by platform modules: run Python-free arithmetic on optional strings.
pub fn parse_first_number(text: &str) -> Option<f64> {
    let mut buf = String::new();
    let mut started = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() || ch == '.' {
            if ch == '.' && buf.contains('.') {
                break;
            }
            buf.push(ch);
            started = true;
        } else if started {
            break;
        } else if ch == '-' {
            buf.push(ch);
        }
    }
    buf.trim_end_matches('.').parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numbers_from_strings() {
        assert_eq!(parse_first_number("1 Gbps"), Some(1.0));
        assert_eq!(parse_first_number("2.5 Gbps"), Some(2.5));
        assert_eq!(parse_first_number("no digits"), None);
    }
}
