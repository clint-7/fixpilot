//! Fallback for operating systems that FixPilot does not officially support.
//! Basic values come from the shared cross-platform layer; platform details are not available.

use super::{BaseMetrics, PlatformSample};
use crate::model::*;
use crate::util::unix_now;

pub fn platform_name() -> &'static str {
    "unsupported"
}

pub fn collect_hardware(base: &BaseMetrics) -> HardwareInfo {
    HardwareInfo {
        cpu: CpuInfo {
            model: base.cpu_brand.clone(),
            architecture: base.architecture.clone(),
            physical_cores: base.physical_cores,
            logical_cores: base.logical_cores,
            utilization_percent: base.cpu_utilization_percent,
            current_frequency_mhz: base.cpu_frequency_mhz,
            ..Default::default()
        },
        memory: MemoryHardware {
            total_bytes: base.memory_total_bytes,
            used_bytes: base.memory_used_bytes,
            available_bytes: base.memory_available_bytes,
            utilization_percent: base.memory_utilization_percent,
            swap_total_bytes: base.swap_total_bytes,
            swap_used_bytes: base.swap_used_bytes,
            ..Default::default()
        },
        platform: platform_name().into(),
        collected_at: unix_now(),
        data_gaps: vec!["This operating system is not supported by the platform diagnostic modules. Only basic values are shown.".into()],
        ..Default::default()
    }
}

pub fn collect_system(os: OsInfo, processes: Vec<ProcessInfo>) -> SystemInfo {
    SystemInfo {
        os,
        processes,
        collected_at: unix_now(),
        data_gaps: vec!["This operating system is not supported by the platform diagnostic modules.".into()],
        ..Default::default()
    }
}

pub fn sample_platform() -> PlatformSample {
    PlatformSample::default()
}
