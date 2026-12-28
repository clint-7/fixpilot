use crate::model::*;
use crate::util::unix_now;
use std::collections::BTreeMap;

pub struct RuleContext<'a> {
    pub hardware: &'a HardwareInfo,
    pub system: &'a SystemInfo,
    pub summary: &'a MonitoringSummary,
}

struct Builder {
    rule_id: &'static str,
    title: String,
    description: String,
    severity: &'static str,
    classification: &'static str,
    component: &'static str,
    evidence: Vec<String>,
    causes: Vec<String>,
    actions: Vec<String>,
    confidence: u8,
}

impl Builder {
    fn new(rule_id: &'static str, title: &str, description: &str, severity: &'static str, classification: &'static str, component: &'static str, confidence: u8) -> Self {
        Self {
            rule_id,
            title: title.to_string(),
            description: description.to_string(),
            severity,
            classification,
            component,
            evidence: vec![],
            causes: vec![],
            actions: vec![],
            confidence,
        }
    }
    fn evidence(mut self, s: impl Into<String>) -> Self {
        self.evidence.push(s.into());
        self
    }
    fn cause(mut self, s: impl Into<String>) -> Self {
        self.causes.push(s.into());
        self
    }
    fn action(mut self, s: impl Into<String>) -> Self {
        self.actions.push(s.into());
        self
    }
    fn build(self) -> Finding {
        Finding {
            id: format!("{}-{}", self.rule_id, uuid::Uuid::new_v4().simple()),
            rule_id: self.rule_id.to_string(),
            title: self.title,
            description: self.description,
            severity: self.severity.to_string(),
            classification: self.classification.to_string(),
            component: self.component.to_string(),
            evidence: self.evidence,
            possible_causes: self.causes,
            recommended_actions: self.actions,
            confidence: self.confidence,
            timestamp: unix_now(),
        }
    }
}

fn fmt_temp(t: f32) -> String {
    format!("{:.1} °C", t)
}

fn rule_cpu_temperature(ctx: &RuleContext) -> Option<Finding> {
    let temp = ctx
        .summary
        .cpu_temp_max_c
        .or(ctx.hardware.cpu.temperature_c)
        .or_else(|| ctx.hardware.sensors.iter().filter(|s| s.kind == "temperature" && s.name.to_lowercase().contains("cpu")).map(|s| s.value as f32).reduce(f32::max))?;
    if temp >= 95.0 {
        Some(
            Builder::new(
                "cpu-temperature",
                "CPU temperature is critically high",
                "The CPU package temperature reached the critical range. The processor may throttle or shut down to protect itself.",
                "critical",
                "confirmed",
                "CPU",
                90,
            )
            .evidence(format!("Highest CPU temperature in this session: {}", fmt_temp(temp)))
            .evidence("Threshold for a critical reading is 95 °C.")
            .cause("Dust or lint blocking the cooler fins and fans.")
            .cause("Cooling paste that is dried out or badly applied.")
            .cause("High sustained load combined with a weak cooler or poor airflow.")
            .cause("Case fans that are stopped or blocked.")
            .action("Save your work and close demanding programs.")
            .action("Clean dust from fans, vents and heatsinks after the computer is off and cool.")
            .action("Check that all fans spin and that the airflow path is not blocked.")
            .action("If the reading stays high while idle, ask a technician to check the cooler and thermal paste.")
            .build(),
        )
    } else if temp >= 85.0 {
        Some(
            Builder::new(
                "cpu-temperature",
                "CPU temperature is high",
                "The CPU temperature is above the normal sustained range under load. This can reduce speed and component life.",
                "warning",
                "warning",
                "CPU",
                80,
            )
            .evidence(format!("Highest CPU temperature in this session: {}", fmt_temp(temp)))
            .evidence("Threshold for a high reading is 85 °C.")
            .cause("Heavy sustained workload.")
            .cause("Reduced cooling from dust, blocked vents or a failing fan.")
            .action("Check that vents and fans are clear of dust.")
            .action("Close unnecessary demanding programs and compare idle temperatures.")
            .build(),
        )
    } else {
        None
    }
}

fn rule_gpu_temperature(ctx: &RuleContext) -> Option<Finding> {
    let temp = ctx
        .summary
        .gpu_temp_max_c
        .or_else(|| ctx.hardware.gpus.iter().filter_map(|g| g.temperature_c).reduce(f32::max))?;
    if temp >= 92.0 {
        Some(
            Builder::new(
                "gpu-temperature",
                "GPU temperature is critically high",
                "The graphics processor reached a temperature that can cause throttling or instability.",
                "critical",
                "confirmed",
                "GPU",
                85,
            )
            .evidence(format!("Highest GPU temperature in this session: {}", fmt_temp(temp)))
            .cause("Dust in the GPU cooler or blocked case airflow.")
            .cause("Sustained heavy graphics load.")
            .cause("Failed or slow GPU fans.")
            .action("Close games or rendering programs and let the computer cool.")
            .action("Inspect and clean the GPU fans and heatsink if you can do so safely.")
            .action("Make sure case intake and exhaust vents are clear.")
            .build(),
        )
    } else if temp >= 82.0 {
        Some(
            Builder::new(
                "gpu-temperature",
                "GPU temperature is high",
                "The graphics processor is running hot. Long sessions at this level may cause lower clock speeds.",
                "warning",
                "warning",
                "GPU",
                75,
            )
            .evidence(format!("Highest GPU temperature in this session: {}", fmt_temp(temp)))
            .cause("Heavy graphics load with limited cooling.")
            .cause("Dust build-up or weak case airflow.")
            .action("Improve case airflow and clean dust from fans and filters.")
            .action("Check GPU fan speed behavior in the card vendor's control panel.")
            .build(),
        )
    } else {
        None
    }
}

fn rule_thermal_throttling(ctx: &RuleContext) -> Option<Finding> {
    let temp = ctx.summary.cpu_temp_max_c.or(ctx.hardware.cpu.temperature_c);
    let cur = ctx.hardware.cpu.current_frequency_mhz;
    let max = ctx.hardware.cpu.max_frequency_mhz;
    let low_clock = match (cur, max) {
        (Some(c), Some(m)) if m > 0.0 => c < m * 0.70,
        _ => false,
    };
    let hot = temp.map(|t| t >= 85.0).unwrap_or(false);
    if ctx.summary.cpu_throttle_suspected || (hot && low_clock) {
        let mut b = Builder::new(
            "thermal-throttling",
            "CPU may be thermal throttling",
            "The evidence suggests the CPU lowers its clock speed to stay within temperature limits. This is a possible cause of reduced performance.",
            "warning",
            "potential",
            "CPU",
            60,
        );
        if let Some(t) = temp {
            b = b.evidence(format!("CPU temperature reached {}", fmt_temp(t)));
        }
        if let (Some(c), Some(m)) = (cur, max) {
            b = b.evidence(format!("Current CPU frequency {:.0} MHz vs. rated maximum {:.0} MHz ({:.0}% of maximum)", c, m, (c / m * 100.0).clamp(0.0, 999.0)));
        }
        Some(
            b.evidence("Throttling is inferred from temperature and clock readings, not from a hardware throttle flag.")
                .cause("The cooler cannot remove heat fast enough under load.")
                .cause("Power or temperature limits set by the firmware or the operating system.")
                .action("Compare performance while plugged in and on the highest power mode.")
                .action("Clean the cooling system and make sure the air intake is not blocked.")
                .action("Run the CPU benchmark before and after cooling maintenance to compare results.")
                .build(),
        )
    } else {
        None
    }
}

fn rule_high_cpu_usage(ctx: &RuleContext) -> Option<Finding> {
    let s = ctx.summary;
    let avg = s.cpu_avg_percent;
    let sustained = s.sample_count >= 3 && (avg >= 80.0 || s.cpu_samples_above_90 >= 3);
    if !sustained {
        return None;
    }
    let top: Vec<String> = ctx
        .system
        .processes
        .iter()
        .take(3)
        .filter(|p| p.cpu_percent >= 5.0)
        .map(|p| format!("{} (PID {}) uses {:.1}% CPU", p.name, p.pid, p.cpu_percent))
        .collect();
    let mut b = Builder::new(
        "high-cpu-usage",
        "Sustained high CPU usage",
        "The CPU was busy for most of the monitoring window. This can make the computer slow, hot and noisy.",
        if avg >= 92.0 { "warning" } else { "warning" },
        "warning",
        "CPU",
        75,
    )
    .evidence(format!("Average CPU utilization {:.1}% across {} samples in {} seconds", avg, s.sample_count, s.window_seconds))
    .evidence(format!("Peak CPU utilization {:.1}%", s.cpu_max_percent))
    .evidence(format!("{} samples were above 90%", s.cpu_samples_above_90));
    for t in top {
        b = b.evidence(t);
    }
    Some(
        b.cause("A program, update or background task is using many CPU cycles.")
            .cause("A process that is stuck in a loop.")
            .cause("Malware or unwanted software.")
            .action("Open the Task Manager (Windows), System Monitor (Linux) or Activity Monitor (macOS) and check which process stays at the top.")
            .action("Close programs you do not need.")
            .action("If usage stays high while idle, scan the computer for malware and check startup applications.")
            .build(),
    )
}

fn rule_memory_pressure(ctx: &RuleContext) -> Option<Finding> {
    let s = ctx.summary;
    let max_pct = s.mem_max_percent.max(ctx.hardware.memory.utilization_percent);
    let min_avail = s.mem_min_available_percent;
    let swap_pct = s.swap_used_percent_max;
    let critical = max_pct >= 95.0 || min_avail.map(|a| a <= 3.0).unwrap_or(false);
    let high = max_pct >= 88.0 || min_avail.map(|a| a <= 10.0).unwrap_or(false) || swap_pct.map(|w| w >= 60.0).unwrap_or(false);
    if !(critical || high) {
        return None;
    }
    let mut b = Builder::new(
        "memory-pressure",
        if critical { "Memory is almost full" } else { "High memory pressure" },
        "The computer is using most of its available memory. This forces data into swap or paging files and makes applications slow.",
        if critical { "critical" } else { "warning" },
        if critical { "confirmed" } else { "warning" },
        "RAM",
        if critical { 88 } else { 78 },
    )
    .evidence(format!("Peak memory utilization {:.1}%", max_pct));
    if let Some(a) = min_avail {
        b = b.evidence(format!("Lowest available memory: {:.1}% of total", a));
    }
    if let Some(w) = swap_pct {
        if w >= 40.0 {
            b = b.evidence(format!("Swap/page file usage reached {:.1}%", w));
        }
    }
    let top: Vec<String> = ctx
        .system
        .processes
        .iter()
        .take(3)
        .filter(|p| p.memory_bytes > 0)
        .map(|p| format!("{} (PID {}) uses {:.0} MB", p.name, p.pid, p.memory_bytes as f64 / 1_048_576.0))
        .collect();
    for t in top {
        b = b.evidence(t);
    }
    Some(
        b.cause("Many programs or browser tabs open at the same time.")
            .cause("A program with a memory leak.")
            .cause("Too little physical memory for the workload.")
            .action("Close programs and browser tabs you are not using.")
            .action("Check which process grows in memory over time.")
            .action("If this happens often, add more RAM or increase the swap/page file size.")
            .build(),
    )
}

fn rule_low_disk_space(ctx: &RuleContext) -> Option<Finding> {
    let mut findings = vec![];
    for d in &ctx.hardware.storage {
        let (Some(cap), Some(free)) = (d.capacity_bytes, d.free_bytes) else { continue };
        if cap == 0 {
            continue;
        }
        let pct = free as f64 / cap as f64 * 100.0;
        let free_gb = free as f64 / 1_073_741_824.0;
        if pct >= 15.0 {
            continue;
        }
        let (severity, classification, title, desc, confidence) = if pct < 5.0 || free_gb < 2.0 {
            ("critical", "confirmed", "Disk space is critically low", "A storage volume has almost no free space left. Updates, temporary files and applications can fail.", 92)
        } else if pct < 10.0 {
            ("warning", "warning", "Low disk space", "A storage volume is running out of free space.", 85)
        } else {
            ("info", "potential", "Disk space is getting low", "A storage volume has less than 15% free space. It is a good time to clean up.", 70)
        };
        let label = d.mount_point.clone().filter(|m| !m.is_empty()).unwrap_or_else(|| d.name.clone());
        findings.push(
            Builder::new("low-disk-space", title, desc, severity, classification, "Storage", confidence)
                .evidence(format!("Volume {} ({}) has {:.1} GB free of {:.1} GB ({:.1}% free)", label, d.name, free_gb, cap as f64 / 1_073_741_824.0, pct))
                .cause("Large downloads, videos, games or virtual machines.")
                .cause("Old temporary files, caches and system update leftovers.")
                .cause("The Recycle Bin or Trash still holding deleted files.")
                .action("Open the Storage page to see which volume is affected.")
                .action("Remove files you no longer need and empty the Recycle Bin or Trash.")
                .action("Use the built-in disk cleanup tool of your operating system.")
                .build(),
        );
    }
    if findings.is_empty() {
        None
    } else {
        let mut first = findings.remove(0);
        for extra in findings {
            first.evidence.push(extra.evidence.join("; "));
        }
        Some(first)
    }
}

fn rule_storage_health(ctx: &RuleContext) -> Option<Finding> {
    let mut out: Vec<Finding> = vec![];
    for d in &ctx.hardware.storage {
        let label = format!("{} ({})", d.model.clone().or_else(|| Some(d.name.clone())).unwrap_or_else(|| "Drive".into()), d.mount_point.clone().unwrap_or_else(|| d.name.clone()));
        let smart_fail = d.prediction_failure == Some(true) || d.smart_status.as_deref().map(|s| s.to_lowercase().contains("fail") || s.to_lowercase().contains("bad")).unwrap_or(false);
        let wear = d.percentage_used.or(d.health_percent.map(|h| 100.0 - h));
        if smart_fail {
            out.push(
                Builder::new("storage-health", "Storage drive reports a failure warning", "The drive's own health indicator reports a failure or a failing status. Back up your data now.", "critical", "confirmed", "Storage", 95)
                    .evidence(format!("Drive {} reports SMART status: {}", label, d.smart_status.clone().unwrap_or_else(|| "failure predicted".into())))
                    .cause("Worn flash cells or a failing controller on an SSD or NVMe drive.")
                    .cause("Bad sectors or mechanical wear on a hard disk.")
                    .action("Back up important files to another drive immediately.")
                    .action("Check the drive with the vendor's diagnostic tool.")
                    .action("Plan to replace the drive.")
                    .build(),
            );
        } else if wear.map(|w| w >= 90.0).unwrap_or(false) || d.media_errors.map(|e| e > 0).unwrap_or(false) {
            let mut b = Builder::new("storage-health", "Storage drive shows heavy wear or media errors", "The drive's endurance data or error counters show that it is near the end of its reliable life.", "warning", "confirmed", "Storage", 85)
                .evidence(format!("Drive {}", label));
            if let Some(w) = wear {
                b = b.evidence(format!("Estimated wear: {:.0}% used", w));
            }
            if let Some(e) = d.media_errors {
                b = b.evidence(format!("NVMe media errors: {}", e));
            }
            out.push(
                b.cause("Many write operations over the life of an SSD.")
                .cause("Bad flash blocks or a failing drive controller.")
                .action("Back up important files now.")
                .action("Check the vendor's drive tool and plan a replacement.")
                .build(),
            );
        } else if wear.map(|w| w >= 80.0).unwrap_or(false) {
            out.push(
                Builder::new("storage-health", "Storage drive wear is high", "The SSD has used most of its rated write endurance. It still works but may have a shorter remaining life.", "warning", "warning", "Storage", 75)
                    .evidence(format!("Drive {}: estimated wear {:.0}% used", label, wear.unwrap_or(0.0)))
                    .cause("Heavy long-term write activity.")
                    .action("Keep backups of important data.")
                    .action("Reduce unnecessary writes if the drive is small.")
                    .build(),
            );
        }
        if let Some(t) = d.temperature_c {
            if t >= 70.0 {
                out.push(
                    Builder::new("storage-health", "Storage drive is hot", "The drive temperature is above its safe operating range. High temperatures can cause slowdowns and shorten drive life.", "warning", "warning", "Storage", 78)
                        .evidence(format!("Drive {} reads {:.0} °C", label, t))
                        .cause("Poor airflow around the drive.")
                        .cause("Heatsink missing or loose on an NVMe drive.")
                        .cause("Sustained heavy write load.")
                        .action("Improve airflow near the drive.")
                        .action("For NVMe drives, fit the motherboard heatsink or a small heatsink if there is room.")
                        .build(),
                );
            }
        }
        if out.iter().all(|f| !f.evidence.iter().any(|e| e.contains(&label))) {
            if d.read_errors.map(|e| e > 0).unwrap_or(false) || d.write_errors.map(|e| e > 0).unwrap_or(false) {
                out.push(
                    Builder::new("storage-health", "Storage drive reported I/O errors", "The drive recorded read or write errors. A few errors can be harmless, but repeated errors can indicate a failing cable, port or drive.", "info", "potential", "Storage", 55)
                        .evidence(format!("Drive {}: read errors {:?}, write errors {:?}", label, d.read_errors, d.write_errors))
                        .cause("A loose or damaged SATA cable or port.")
                        .cause("Early drive degradation.")
                        .action("Check drive cables and connections.")
                        .action("Watch whether the error counters increase over time.")
                        .build(),
                );
            }
        }
    }
    if out.is_empty() {
        None
    } else {
        let mut first = out.remove(0);
        let existing_ids: Vec<String> = first.evidence.clone();
        for extra in out {
            if !existing_ids.iter().any(|e| e == &extra.title) {
                first.evidence.push(format!("Also found: {} — {}", extra.title, extra.evidence.join("; ")));
            }
        }
        Some(first)
    }
}

fn rule_driver_errors(ctx: &RuleContext) -> Option<Finding> {
    if ctx.system.driver_issues.is_empty() {
        return None;
    }
    let mut b = Builder::new(
        "driver-errors",
        "Device driver or device errors detected",
        "The operating system reports devices that are not working correctly. This can cause missing features, crashes or poor performance.",
        "warning",
        "confirmed",
        "System",
        85,
    )
    .evidence(format!("{} device(s) report a configuration or driver problem", ctx.system.driver_issues.len()));
    for issue in ctx.system.driver_issues.iter().take(6) {
        b = b.evidence(format!("{}: error code {}{}", issue.device, issue.error_code, issue.description.as_ref().map(|d| format!(" ({})", d)).unwrap_or_default()));
    }
    Some(
        b.cause("A driver that failed to install or was removed.")
            .cause("A device that is disconnected but still registered.")
            .cause("A hardware fault on the device or its port.")
            .action("Open Device Manager (Windows), lspci/lsusb plus dmesg (Linux) or System Information (macOS) to confirm the affected device.")
            .action("Install the latest device driver from the computer or device manufacturer.")
            .action("For a device you no longer use, uninstall or disable it in the device manager.")
            .build(),
    )
}

fn rule_repeated_system_errors(ctx: &RuleContext) -> Option<Finding> {
    let errors = &ctx.system.system_errors;
    if errors.is_empty() {
        return None;
    }
    let mut by_source: BTreeMap<&str, usize> = BTreeMap::new();
    for e in errors {
        *by_source.entry(e.source.as_str()).or_insert(0) += 1;
    }
    let (top_source, top_count) = by_source.iter().max_by_key(|(_, c)| **c).map(|(s, c)| (*s, *c))?;
    let total = errors.len();
    let critical_count = errors.iter().filter(|e| e.severity.to_lowercase().contains("critical")).count();
    if total < 3 && critical_count == 0 {
        // A single error is shown as informational context only when it is critical.
        return None;
    }
    let (severity, classification, title, confidence) = if total >= 10 && top_count >= 3 {
        ("warning", "confirmed", "Repeated system errors in the event log", 80)
    } else if top_count >= 3 {
        ("warning", "warning", "The same system error repeats", 72)
    } else {
        ("info", "potential", "Several system errors were logged recently", 55)
    };
    let mut b = Builder::new(
        "repeated-system-errors",
        title,
        "The operating system recorded several errors in the recent period. Repeated errors from the same source often point to a driver, disk or hardware problem.",
        severity,
        classification,
        "System",
        confidence,
    )
    .evidence(format!("{} error events found; the most frequent source is '{}' with {} event(s)", total, top_source, top_count));
    for e in errors.iter().take(4) {
        b = b.evidence(format!("{} — {} ({}): {}", e.timestamp, e.source, e.severity, e.message.chars().take(160).collect::<String>()));
    }
    Some(
        b.cause("A failing or outdated device driver.")
            .cause("Storage errors that the system retries and logs.")
            .cause("Software conflicts or faulty hardware.")
            .action("Note the source and event ID of the most frequent error.")
            .action("Search the event ID together with the source name for vendor guidance.")
            .action("Update drivers and the operating system, then check whether new errors appear.")
            .build(),
    )
}

fn rule_battery(ctx: &RuleContext) -> Option<Finding> {
    let health = ctx.summary.battery_health_percent.or(ctx.hardware.battery.as_ref().and_then(|b| b.health_percent));
    let cycles = ctx.summary.battery_cycle_count.or(ctx.hardware.battery.as_ref().and_then(|b| b.cycle_count));
    let b_info = ctx.hardware.battery.as_ref();
    let mut evidence = vec![];
    if let Some(h) = health {
        evidence.push(format!("Battery full-charge capacity is {:.1}% of its design capacity", h));
    }
    if let Some(c) = cycles {
        evidence.push(format!("Battery cycle count: {}", c));
    }
    if let Some(b) = b_info {
        if let (Some(full), Some(design)) = (b.full_capacity_mwh, b.design_capacity_mwh) {
            evidence.push(format!("Full charge capacity {:.0} mWh vs. design {:.0} mWh", full, design));
        }
    }
    if evidence.is_empty() {
        return None;
    }
    if health.map(|h| h < 60.0).unwrap_or(false) {
        Some(
            Builder::new("battery-degradation", "Battery has degraded significantly", "The battery stores much less charge than when it was new. Expect short run time on battery power.", "warning", "confirmed", "Battery", 88)
                .evidence(evidence.join("; "))
                .cause("Normal aging of lithium-ion cells.")
                .cause("Many full charge cycles or long periods at high temperature.")
                .action("Keep the computer plugged in when you need long sessions.")
                .action("Consider a battery replacement if run time is not enough for you.")
                .build(),
        )
    } else if health.map(|h| h < 80.0).unwrap_or(false) || cycles.map(|c| c >= 800).unwrap_or(false) {
        let mut b = Builder::new("battery-degradation", "Battery capacity has decreased", "The battery shows signs of normal wear. It is not a fault, but run time on battery is shorter than new.", "info", "potential", "Battery", 70);
        for e in evidence {
            b = b.evidence(e);
        }
        Some(
            b.cause("Normal aging of lithium-ion cells.")
                .cause("Number of charge cycles or heat exposure.")
                .action("Enable battery charge limiting in firmware or vendor software if available.")
                .action("Avoid keeping the battery very hot or fully charged for long periods.")
                .build(),
        )
    } else {
        None
    }
}

fn rule_network(ctx: &RuleContext) -> Option<Finding> {
    let net = &ctx.system.network;
    let any_up = net.interfaces.iter().any(|i| i.up != Some(false) && (!i.ip_addresses.is_empty() || i.gateway.is_some()));
    if net.gateway_reachable == Some(false) {
        let gw = net.default_gateway.clone().unwrap_or_else(|| "unknown".into());
        return Some(
            Builder::new("network-connectivity", "Default gateway is not reachable", "The computer has a network route, but the default gateway did not answer a local ping. Internet access is probably not working.", "warning", "confirmed", "Network", 82)
                .evidence(format!("Default gateway {} did not respond to a ping", gw))
                .evidence("This checks local network reachability only, not internet access.")
                .cause("The router or access point is off or restarting.")
                .cause("Wi-Fi is connected to a network without internet access.")
                .cause("A wrong IP configuration or a firewall that blocks ICMP echo.")
                .action("Check the router and modem, then reconnect Wi-Fi or the network cable.")
                .action("Renew the IP address (ipconfig /renew on Windows, or reconnect on Linux/macOS).")
                .action("Some networks block ping; if web pages still load, this warning can be ignored.")
                .build(),
        );
    }
    if net.interfaces.is_empty() && net.default_gateway.is_none() && net.gateway_reachable.is_some() {
        return Some(
            Builder::new("network-connectivity", "No active network connection", "No network interface with an IP address was found. The computer is probably offline.", "warning", "confirmed", "Network", 80)
                .evidence("No interface with an IP address and no default gateway were detected.")
                .cause("Wi-Fi or Ethernet is disconnected or disabled.")
                .cause("A missing or failed network adapter driver.")
                .action("Connect a network cable or join a Wi-Fi network.")
                .action("Check that the network adapter is enabled in system settings.")
                .build(),
        );
    }
    if !any_up && net.default_gateway.is_none() && !net.interfaces.is_empty() {
        return Some(
            Builder::new("network-connectivity", "Network interfaces exist but none is connected", "Network adapters were found, but none has an IP address or gateway.", "info", "potential", "Network", 60)
                .evidence(format!("{} network interface(s) found without an active address", net.interfaces.len()))
                .cause("The network cable is unplugged or Wi-Fi is off.")
                .cause("The adapter has no valid IP configuration (DHCP problem).")
                .action("Check cable and Wi-Fi settings, then renew the IP address.")
                .build(),
        );
    }
    None
}

fn rule_startup_apps(ctx: &RuleContext) -> Option<Finding> {
    let apps = &ctx.system.startup_apps;
    let enabled: Vec<&StartupApp> = apps.iter().filter(|a| a.enabled != Some(false)).collect();
    let n = enabled.len();
    if n > 20 {
        Some(
            Builder::new("startup-apps", "Many startup applications are enabled", "Many programs start automatically when you sign in. This slows boot time and uses memory and CPU in the background.", "warning", "warning", "Startup", 72)
                .evidence(format!("{} startup entries are enabled", n))
                .evidence(enabled.iter().take(8).map(|a| a.name.clone()).collect::<Vec<_>>().join(", "))
                .cause("Programs that enable auto-start when they are installed.")
                .cause("Updater helpers and vendor utilities that are not needed.")
                .action("Open the startup settings of your operating system.")
                .action("Disable entries you do not need and keep security software enabled.")
                .action("Restart once and compare the boot time and idle memory use.")
                .build(),
        )
    } else if n > 12 {
        Some(
            Builder::new("startup-apps", "Many startup applications are enabled", "A fairly large number of programs start automatically when you sign in.", "info", "potential", "Startup", 55)
                .evidence(format!("{} startup entries are enabled", n))
                .cause("Auto-start options enabled by installed programs.")
                .action("Review the startup list in the Operating System page and disable entries you do not need.")
                .build(),
        )
    } else {
        None
    }
}

fn rule_abnormal_readings(ctx: &RuleContext) -> Option<Finding> {
    let mut notes: Vec<String> = vec![];
    let mut causes: Vec<String> = vec![];
    let mut actions: Vec<String> = vec![];
    let mut rule_hit = false;
    let mut out: Option<Finding> = None;

    // CPU temperature that is implausibly low often means a missing or broken sensor.
    if let Some(t) = ctx.hardware.cpu.temperature_c {
        if t <= 5.0 {
            notes.push(format!("CPU temperature sensor reports an implausibly low value ({:.1} °C).", t));
            causes.push("A sensor or driver that does not expose a real reading.".into());
            actions.push("Ignore this temperature value. Other findings do not rely on it.".into());
            rule_hit = true;
        }
    }
    // Fans at 0 RPM while the CPU is hot.
    for f in &ctx.hardware.fans {
        if f.speed_rpm.map(|r| r <= 0.0).unwrap_or(false) && ctx.summary.cpu_temp_max_c.unwrap_or(0.0) >= 80.0 {
            notes.push(format!("Fan '{}' reports 0 RPM while the CPU is above 80 °C.", f.name));
            causes.push("A stopped fan, or a fan that is not connected to a readable header.".into());
            actions.push("Listen for fan noise or look at the fans when the computer is running.".into());
            actions.push("If a fan does not spin under load, have it checked.".into());
            rule_hit = true;
        }
    }
    // Memory modules that are rated differently can limit each other.
    let speeds: Vec<u32> = ctx.hardware.memory.modules.iter().filter_map(|m| m.configured_speed_mhz.or(m.speed_mhz)).collect();
    if speeds.len() >= 2 {
        let mn = *speeds.iter().min().unwrap();
        let mx = *speeds.iter().max().unwrap();
        if mx - mn >= 400 {
            notes.push(format!("Memory modules report different speeds ({} MHz to {} MHz).", mn, mx));
            causes.push("Modules of different types or speeds are installed together.".into());
            actions.push("Check in the firmware setup that the memory runs in its expected dual-channel mode and speed.".into());
            rule_hit = true;
        }
    }
    // Very long uptime is a maintenance hint, not a fault.
    if ctx.system.os.uptime_seconds >= 30 * 24 * 3600 {
        notes.push(format!("The system has been running without a restart for {} days.", ctx.system.os.uptime_seconds / 86400));
        causes.push("Fast startup or sleep instead of a full restart.".into());
        actions.push("Restart the computer to finish pending updates and clear memory.".into());
        rule_hit = true;
    }
    if rule_hit {
        let mut b = Builder::new(
            "abnormal-readings",
            "Unusual hardware or maintenance readings",
            "Some readings look unusual or suggest simple maintenance. These are observations, not confirmed faults.",
            "info",
            "potential",
            "Hardware",
            50,
        );
        for n in notes {
            b = b.evidence(n);
        }
        for c in causes {
            b = b.cause(c);
        }
        for a in actions {
            b = b.action(a);
        }
        out = Some(b.build());
    }
    out
}

type RuleFn = fn(&RuleContext) -> Option<Finding>;

const RULES: &[RuleFn] = &[
    rule_cpu_temperature,
    rule_gpu_temperature,
    rule_thermal_throttling,
    rule_high_cpu_usage,
    rule_memory_pressure,
    rule_low_disk_space,
    rule_storage_health,
    rule_driver_errors,
    rule_repeated_system_errors,
    rule_battery,
    rule_network,
    rule_startup_apps,
    rule_abnormal_readings,
];

pub fn rule_count() -> usize {
    RULES.len()
}

pub fn evaluate(hardware: &HardwareInfo, system: &SystemInfo, summary: &MonitoringSummary) -> DiagnosticReport {
    let ctx = RuleContext { hardware, system, summary };
    let mut findings: Vec<Finding> = RULES.iter().filter_map(|rule| rule(&ctx)).collect();
    // Order: critical first, then confirmed before warnings/potential.
    findings.sort_by_key(|f| {
        let sev = match f.severity.as_str() {
            "critical" => 0,
            "warning" => 1,
            _ => 2,
        };
        let cls = match f.classification.as_str() {
            "confirmed" => 0,
            "warning" => 1,
            _ => 2,
        };
        (sev, cls, 100 - f.confidence)
    });
    let mut summary_counts = DiagnosticSummary::default();
    for f in &findings {
        match f.severity.as_str() {
            "critical" => summary_counts.critical += 1,
            "warning" => summary_counts.warning += 1,
            _ => summary_counts.info += 1,
        }
        match f.classification.as_str() {
            "confirmed" => summary_counts.confirmed += 1,
            _ => summary_counts.potential += 1,
        }
    }
    let mut data_gaps: Vec<String> = hardware.data_gaps.clone();
    for g in &system.data_gaps {
        if !data_gaps.contains(g) {
            data_gaps.push(g.clone());
        }
    }
    DiagnosticReport {
        id: uuid::Uuid::new_v4().to_string(),
        generated_at: unix_now(),
        platform: hardware.platform.clone(),
        findings,
        summary: summary_counts,
        checks_run: RULES.len(),
        data_gaps,
        monitoring: summary.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_hardware() -> HardwareInfo {
        HardwareInfo {
            platform: "test".into(),
            cpu: CpuInfo { max_frequency_mhz: Some(4000.0), current_frequency_mhz: Some(3900.0), ..Default::default() },
            memory: MemoryHardware { total_bytes: 16 << 30, available_bytes: 8 << 30, utilization_percent: 50.0, ..Default::default() },
            ..Default::default()
        }
    }

    fn base_system() -> SystemInfo {
        SystemInfo { network: NetworkConfig { gateway_reachable: Some(true), default_gateway: Some("192.168.1.1".into()), interfaces: vec![NetworkInterfaceConfig { name: "eth0".into(), ip_addresses: vec!["192.168.1.5".into()], up: Some(true), ..Default::default() }], ..Default::default() }, ..Default::default() }
    }

    #[test]
    fn healthy_machine_has_no_findings() {
        let report = evaluate(&base_hardware(), &base_system(), &MonitoringSummary { sample_count: 5, cpu_avg_percent: 12.0, mem_avg_percent: 40.0, ..Default::default() });
        assert!(report.findings.is_empty(), "unexpected findings: {:?}", report.findings.iter().map(|f| &f.title).collect::<Vec<_>>());
        assert_eq!(report.checks_run, rule_count());
    }

    #[test]
    fn cpu_overheat_is_critical_and_confirmed() {
        let summary = MonitoringSummary { sample_count: 4, cpu_temp_max_c: Some(97.0), ..Default::default() };
        let report = evaluate(&base_hardware(), &base_system(), &summary);
        let f = report.findings.iter().find(|f| f.rule_id == "cpu-temperature").expect("finding");
        assert_eq!(f.severity, "critical");
        assert_eq!(f.classification, "confirmed");
        assert!(f.confidence >= 85);
        assert!(!f.evidence.is_empty() && !f.recommended_actions.is_empty());
    }

    #[test]
    fn low_disk_is_reported() {
        let mut hw = base_hardware();
        hw.storage.push(StorageDevice { name: "Disk 0".into(), capacity_bytes: Some(100 << 30), free_bytes: Some(3 << 30), mount_point: Some("C:".into()), ..Default::default() });
        let report = evaluate(&hw, &base_system(), &MonitoringSummary::default());
        let f = report.findings.iter().find(|f| f.rule_id == "low-disk-space").expect("finding");
        // 3 GiB free of 100 GiB (3%) is below the 5% critical threshold.
        assert_eq!(f.severity, "critical");
        assert_eq!(f.classification, "confirmed");
    }

    #[test]
    fn moderately_low_disk_is_a_warning() {
        let mut hw = base_hardware();
        hw.storage.push(StorageDevice { name: "Disk 0".into(), capacity_bytes: Some(100 << 30), free_bytes: Some(8 << 30), mount_point: Some("C:".into()), ..Default::default() });
        let report = evaluate(&hw, &base_system(), &MonitoringSummary::default());
        let f = report.findings.iter().find(|f| f.rule_id == "low-disk-space").expect("finding");
        assert_eq!(f.severity, "warning");
        assert_eq!(f.classification, "warning");
    }

    #[test]
    fn smart_failure_is_confirmed_critical() {
        let mut hw = base_hardware();
        hw.storage.push(StorageDevice { name: "sda".into(), smart_status: Some("FAIL".into()), prediction_failure: Some(true), capacity_bytes: Some(500 << 30), free_bytes: Some(200 << 30), ..Default::default() });
        let report = evaluate(&hw, &base_system(), &MonitoringSummary::default());
        let f = report.findings.iter().find(|f| f.rule_id == "storage-health").expect("finding");
        assert_eq!(f.severity, "critical");
        assert_eq!(f.classification, "confirmed");
    }

    #[test]
    fn memory_pressure_detected() {
        let summary = MonitoringSummary { sample_count: 5, mem_max_percent: 96.0, mem_min_available_percent: Some(4.0), ..Default::default() };
        let report = evaluate(&base_hardware(), &base_system(), &summary);
        let f = report.findings.iter().find(|f| f.rule_id == "memory-pressure").expect("finding");
        assert_eq!(f.severity, "critical");
    }

    #[test]
    fn gateway_down_and_startup_apps() {
        let mut sys = base_system();
        sys.network.gateway_reachable = Some(false);
        for i in 0..21 {
            sys.startup_apps.push(StartupApp { name: format!("App {}", i), enabled: Some(true), ..Default::default() });
        }
        let report = evaluate(&base_hardware(), &sys, &MonitoringSummary::default());
        assert!(report.findings.iter().any(|f| f.rule_id == "network-connectivity"));
        let s = report.findings.iter().find(|f| f.rule_id == "startup-apps").unwrap();
        assert_eq!(s.severity, "warning");
    }

    #[test]
    fn battery_degradation_levels() {
        let mut hw = base_hardware();
        hw.battery = Some(BatteryInfo { name: "BAT0".into(), health_percent: Some(55.0), full_capacity_mwh: Some(22000.0), design_capacity_mwh: Some(40000.0), ..Default::default() });
        let report = evaluate(&hw, &base_system(), &MonitoringSummary::default());
        let f = report.findings.iter().find(|f| f.rule_id == "battery-degradation").unwrap();
        assert_eq!(f.classification, "confirmed");
    }
}
