use crate::model::*;
use crate::platform::{self, BaseMetrics, PlatformSample};
use crate::util::unix_now;
use std::time::Instant;
use sysinfo::{Disks, Networks, System};

/// Shared live-sampling engine. Holds the sysinfo state so deltas (disk I/O, network)
/// are computed between consecutive samples.
pub struct MonitorEngine {
    sys: System,
    disks: Disks,
    networks: Networks,
    last_cpu_refresh: Instant,
}

impl MonitorEngine {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        let disks = Disks::new_with_refreshed_list();
        let networks = Networks::new_with_refreshed_list();
        Self { sys, disks, networks, last_cpu_refresh: Instant::now() }
    }

    fn wait_cpu_window(&mut self) {
        let min = sysinfo::MINIMUM_CPU_UPDATE_INTERVAL;
        let elapsed = self.last_cpu_refresh.elapsed();
        if elapsed < min {
            std::thread::sleep(min - elapsed);
        }
    }

    /// Refresh CPU and memory values. Waits only when the previous refresh is too recent.
    pub fn refresh_base(&mut self) {
        self.wait_cpu_window();
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.last_cpu_refresh = Instant::now();
    }

    pub fn os_info(&self) -> OsInfo {
        let uptime = System::uptime();
        let boot = chrono::Local::now() - chrono::Duration::seconds(uptime as i64);
        OsInfo {
            name: System::long_os_version().or_else(System::name),
            version: System::os_version(),
            kernel_version: System::kernel_version().map(|k| {
                if cfg!(target_os = "windows") {
                    format!("Windows NT {}", k)
                } else if cfg!(target_os = "macos") && !k.starts_with("Darwin") {
                    format!("Darwin {}", k)
                } else if cfg!(target_os = "linux") && !k.starts_with("Linux") {
                    format!("Linux {}", k)
                } else {
                    k
                }
            }),
            architecture: Some(System::cpu_arch()),
            hostname: System::host_name(),
            install_date: None,
            uptime_seconds: uptime,
            boot_time: Some(boot.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
        }
    }

    pub fn base_metrics(&mut self) -> BaseMetrics {
        self.refresh_base();
        let cpus = self.sys.cpus();
        let cpu = cpus.first();
        let total = self.sys.total_memory();
        let used = self.sys.used_memory();
        let available = self.sys.available_memory();
        let freq = cpu.map(|c| c.frequency()).filter(|f| *f > 0).map(|f| f as f64);
        BaseMetrics {
            cpu_brand: cpu.map(|c| c.brand().trim().to_string()).filter(|b| !b.is_empty()),
            architecture: Some(System::cpu_arch()),
            physical_cores: self.sys.physical_core_count().map(|c| c as u32),
            logical_cores: Some(cpus.len() as u32),
            cpu_utilization_percent: Some(self.sys.global_cpu_usage()),
            cpu_frequency_mhz: freq,
            memory_total_bytes: total,
            memory_used_bytes: used,
            memory_available_bytes: available,
            memory_utilization_percent: if total > 0 { (used as f64 / total as f64 * 100.0) as f32 } else { 0.0 },
            swap_total_bytes: self.sys.total_swap(),
            swap_used_bytes: self.sys.used_swap(),
        }
    }

    /// Processes sorted by CPU use (highest first).
    pub fn processes(&mut self) -> Vec<ProcessInfo> {
        use sysinfo::ProcessesToUpdate;
        self.sys.refresh_processes(ProcessesToUpdate::All, true);
        let mut list: Vec<ProcessInfo> = self
            .sys
            .processes()
            .values()
            .map(|p| ProcessInfo { pid: p.pid().as_u32(), name: p.name().to_string_lossy().to_string(), cpu_percent: (p.cpu_usage() * 10.0).round() / 10.0, memory_bytes: p.memory() })
            .collect();
        list.sort_by(|a, b| b.cpu_percent.partial_cmp(&a.cpu_percent).unwrap_or(std::cmp::Ordering::Equal).then_with(|| b.memory_bytes.cmp(&a.memory_bytes)));
        list.truncate(25);
        list
    }

    /// One live sample: shared sysinfo values merged with native platform sensor readings.
    pub fn sample(&mut self) -> MonitoringSample {
        use sysinfo::ProcessesToUpdate;
        self.refresh_base();
        let total = self.sys.total_memory();
        let used = self.sys.used_memory();
        let swap_total = self.sys.total_swap();
        let swap_used = self.sys.used_swap();
        let per_core: Vec<f32> = self.sys.cpus().iter().map(|c| (c.cpu_usage() * 10.0).round() / 10.0).collect();
        let freqs: Vec<f64> = self.sys.cpus().iter().map(|c| c.frequency() as f64).filter(|f| *f > 0.0).collect();
        let avg_freq = if freqs.is_empty() { None } else { Some(freqs.iter().sum::<f64>() / freqs.len() as f64) };
        let cpu_util = ((self.sys.global_cpu_usage()) * 10.0).round() / 10.0;

        // Disk and network activity since the last sample.
        self.disks.refresh(true);
        let (mut rd, mut wr) = (0u64, 0u64);
        for d in self.disks.list() {
            let usage = d.usage();
            rd = rd.saturating_add(usage.read_bytes);
            wr = wr.saturating_add(usage.written_bytes);
        }
        self.networks.refresh(true);
        let (mut rx, mut tx) = (0u64, 0u64);
        // received()/transmitted() are the bytes since the previous refresh, so they
        // are already the rate per sample interval. total_received() is since boot.
        for (_, n) in self.networks.iter() {
            rx = rx.saturating_add(n.received());
            tx = tx.saturating_add(n.transmitted());
        }
        // Keep sysinfo process statistics fresh without a separate timer.
        self.sys.refresh_processes(ProcessesToUpdate::All, true);

        let PlatformSample { cpu_temperature_c, cpu_power_watts, temperatures, fans, clocks, gpu, battery_percent, battery_status, battery_power_watts, battery_time_remaining_min } = platform::sample_platform();

        MonitoringSample {
            timestamp: unix_now(),
            uptime_seconds: System::uptime(),
            cpu_utilization_percent: cpu_util,
            cpu_per_core: per_core,
            cpu_frequency_mhz: avg_freq,
            cpu_temperature_c,
            cpu_power_watts,
            memory_used_bytes: used,
            memory_total_bytes: total,
            memory_utilization_percent: if total > 0 { ((used as f64 / total as f64 * 1000.0).round() / 10.0) as f32 } else { 0.0 },
            swap_used_bytes: swap_used,
            swap_total_bytes: swap_total,
            gpu,
            disk_read_bytes_per_sec: rd,
            disk_write_bytes_per_sec: wr,
            network_received_bytes_per_sec: rx,
            network_transmitted_bytes_per_sec: tx,
            temperatures,
            fans,
            clocks,
            battery_percent,
            battery_status,
            battery_power_watts,
            battery_time_remaining_min,
        }
    }
}

impl Default for MonitorEngine {
    fn default() -> Self {
        Self::new()
    }
}
