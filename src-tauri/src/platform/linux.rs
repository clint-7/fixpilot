//! Linux diagnostic module.
//! Reads /proc, /sys (hwmon, thermal, DRM, power_supply, nvme, DMI), and optional
//! user-space tools (lspci, lsblk, df, ip, nvidia-smi, smartctl, nvme-cli, journalctl).
//! Normal monitoring never requires root.

use super::{parse_first_number, BaseMetrics, PlatformSample};
use crate::model::*;
use crate::util::*;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub fn platform_name() -> &'static str {
    "linux"
}

fn rf(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path.as_ref()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn rf_f64(path: impl AsRef<Path>) -> Option<f64> {
    rf(path)?.parse::<f64>().ok()
}

fn rf_u64(path: impl AsRef<Path>) -> Option<u64> {
    rf(path)?.parse::<u64>().ok()
}

fn list_dir(path: impl AsRef<Path>) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(path.as_ref()) {
        for e in rd.flatten() {
            if let Some(n) = e.file_name().to_str() {
                out.push(n.to_string());
            }
        }
    }
    out.sort();
    out
}

fn cmd(program: &str, args: &[&str], timeout_secs: u64) -> Option<String> {
    run_cmd(program, args, Duration::from_secs(timeout_secs))
}

fn read_meminfo() -> BTreeMap<String, u64> {
    let mut map = BTreeMap::new();
    if let Some(text) = rf("/proc/meminfo") {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once(':') {
                let num = v.trim().split_whitespace().next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
                map.insert(k.trim().to_string(), num);
            }
        }
    }
    map
}

fn memory_from_base(base: &BaseMetrics, swap: Option<(u64, u64)>) -> MemoryHardware {
    MemoryHardware {
        total_bytes: base.memory_total_bytes,
        used_bytes: base.memory_used_bytes,
        available_bytes: base.memory_available_bytes,
        utilization_percent: base.memory_utilization_percent,
        swap_total_bytes: swap.map(|s| s.0).unwrap_or(base.swap_total_bytes),
        swap_used_bytes: swap.map(|s| s.1).unwrap_or(base.swap_used_bytes),
        ..Default::default()
    }
}

fn swap_from_meminfo() -> Option<(u64, u64)> {
    let m = read_meminfo();
    let total = m.get("SwapTotal").copied()? * 1024;
    let free = m.get("SwapFree").copied().unwrap_or(0) * 1024;
    if total == 0 {
        return None;
    }
    Some((total, total.saturating_sub(free)))
}

// ---------------------------------------------------------------------------
// hwmon helpers
// ---------------------------------------------------------------------------

struct HwmonChip {
    chip: String,
    dir: PathBuf,
}

fn hwmon_chips() -> Vec<HwmonChip> {
    let mut chips = vec![];
    for entry in list_dir("/sys/class/hwmon") {
        let dir = PathBuf::from("/sys/class/hwmon").join(&entry);
        let chip = rf(dir.join("name")).unwrap_or_else(|| entry.clone());
        chips.push(HwmonChip { chip, dir });
    }
    chips
}

fn read_hwmon_temps(chip: &HwmonChip) -> Vec<(String, f32)> {
    let mut out = vec![];
    for f in list_dir(&chip.dir) {
        if let Some(rest) = f.strip_prefix("temp") {
            if let Some(idx) = rest.strip_suffix("_input") {
                if let Some(raw) = rf_f64(chip.dir.join(&f)) {
                    let c = (raw / 1000.0) as f32;
                    if (0.0..=130.0).contains(&c) {
                        let label = rf(chip.dir.join(format!("temp{}_label", idx))).unwrap_or_else(|| format!("{} temp{}", chip.chip, idx));
                        out.push((label, c));
                    }
                }
            }
        }
    }
    out
}

fn read_hwmon_fans(chip: &HwmonChip) -> Vec<(String, f64)> {
    let mut out = vec![];
    for f in list_dir(&chip.dir) {
        if let Some(rest) = f.strip_prefix("fan") {
            if let Some(idx) = rest.strip_suffix("_input") {
                if let Some(rpm) = rf_f64(chip.dir.join(&f)) {
                    let label = rf(chip.dir.join(format!("fan{}_label", idx))).unwrap_or_else(|| format!("{} fan{}", chip.chip, idx));
                    out.push((label, rpm));
                }
            }
        }
    }
    out
}

fn is_cpu_temp_chip(chip: &str) -> bool {
    matches!(chip, "coretemp" | "k10temp" | "zenpower" | "cpu_thermal" | "soc_thermal" | "acpitz" | "x86_pkg_temp" | "via_cputemp" | "it87" | "nct6775" | "nct6776" | "nct6779" | "nct6791" | "nct6792" | "nct6793" | "nct6795" | "nct6796" | "nct6797" | "nct6798" | "f71882fg" | "asus" | "asusec")
}

fn is_package_label(label: &str) -> bool {
    let l = label.to_lowercase();
    l.contains("package") || l.contains("tctl") || l.contains("tdie") || l.contains("cpu") || l == "acpitz temp1"
}

fn read_cpu_power_rapl() -> Option<f32> {
    static PREV: Mutex<Option<(Instant, u64)>> = Mutex::new(None);
    let energy = rf_u64("/sys/class/powercap/intel-rapl:0/energy_uj")?;
    let now = Instant::now();
    let mut guard = PREV.lock().ok()?;
    let watts = match *guard {
        Some((at, prev)) if now.duration_since(at).as_secs_f64() > 0.2 && energy >= prev => {
            let dt = now.duration_since(at).as_secs_f64();
            Some(((energy - prev) as f64 / dt / 1_000_000.0) as f32)
        }
        _ => None,
    };
    *guard = Some((now, energy));
    watts.filter(|w| *w >= 0.0 && *w < 2000.0)
}

fn thermal_zones() -> Vec<(String, f32)> {
    let mut out = vec![];
    for z in list_dir("/sys/class/thermal") {
        if !z.starts_with("thermal_zone") {
            continue;
        }
        let dir = PathBuf::from("/sys/class/thermal").join(&z);
        if let Some(raw) = rf_f64(dir.join("temp")) {
            let c = (raw / 1000.0) as f32;
            if (0.0..=130.0).contains(&c) {
                let kind = rf(dir.join("type")).unwrap_or_else(|| z.clone());
                out.push((kind, c));
            }
        }
    }
    out
}

fn cpu_temperature_now(chips: &[HwmonChip]) -> (Option<f32>, Vec<SensorReading>) {
    let mut readings: Vec<SensorReading> = vec![];
    let mut best: Option<f32> = None;
    for chip in chips {
        if !is_cpu_temp_chip(&chip.chip) {
            continue;
        }
        for (label, c) in read_hwmon_temps(chip) {
            if is_package_label(&label) || chip.chip == "coretemp" || chip.chip == "k10temp" {
                best = Some(best.map_or(c, |b: f32| b.max(c)));
            }
            readings.push(SensorReading { label, value_c: c });
        }
    }
    if best.is_none() {
        let zones = thermal_zones();
        for (kind, c) in &zones {
            if kind.contains("x86_pkg") || kind.contains("cpu") || kind.contains("soc") || kind == "acpitz" {
                best = Some(best.map_or(*c, |b| b.max(*c)));
            }
        }
        for (kind, c) in zones {
            if !readings.iter().any(|r| r.label == kind) {
                readings.push(SensorReading { label: kind, value_c: c });
            }
        }
    }
    (best, readings)
}

// ---------------------------------------------------------------------------
// Hardware collection
// ---------------------------------------------------------------------------

struct CpuFreqs {
    current_mhz: Option<f64>,
    max_mhz: Option<f64>,
    base_mhz: Option<f64>,
}

fn cpu_freqs() -> CpuFreqs {
    let base = Path::new("/sys/devices/system/cpu/cpu0/cpufreq");
    let cur = rf_f64(base.join("scaling_cur_freq")).map(|k| k / 1000.0);
    let max = rf_f64(base.join("cpuinfo_max_freq")).map(|k| k / 1000.0);
    let basef = rf_f64(base.join("base_frequency")).map(|k| k / 1000.0);
    CpuFreqs { current_mhz: cur, max_mhz: max, base_mhz: basef }
}

fn cpu_from_cpuinfo(base: &BaseMetrics) -> CpuInfo {
    let mut info = CpuInfo {
        model: base.cpu_brand.clone(),
        architecture: base.architecture.clone(),
        physical_cores: base.physical_cores,
        logical_cores: base.logical_cores,
        utilization_percent: base.cpu_utilization_percent,
        ..Default::default()
    };
    if let Some(text) = rf("/proc/cpuinfo") {
        let mut vendor = None;
        let mut model = None;
        let mut cores = None;
        let mut mhz = None;
        let mut cache_kb = None;
        let mut physical_ids = std::collections::BTreeSet::new();
        for line in text.lines() {
            let Some((k, v)) = line.split_once(':') else { continue };
            let k = k.trim();
            let v = v.trim();
            match k {
                "vendor_id" => {
                    vendor.get_or_insert_with(|| v.to_string());
                }
                "model name" => {
                    model.get_or_insert_with(|| v.to_string());
                }
                "cpu cores" => {
                    cores.get_or_insert_with(|| v.parse::<u32>().unwrap_or(0));
                }
                "cpu MHz" => {
                    mhz.get_or_insert_with(|| v.parse::<f64>().unwrap_or(0.0));
                }
                "cache size" => {
                    if let Some(num) = parse_first_number(v) {
                        if v.to_uppercase().contains("KB") {
                            cache_kb = Some(num as u64);
                        }
                    }
                }
                "physical id" => {
                    physical_ids.insert(v.to_string());
                }
                _ => {}
            }
        }
        if let Some(m) = model {
            if !m.is_empty() {
                info.model = Some(m);
            }
        }
        if let Some(v) = vendor {
            info.manufacturer = Some(match v.as_str() {
                "GenuineIntel" => "Intel".to_string(),
                "AuthenticAMD" => "AMD".to_string(),
                "ARM" => "ARM".to_string(),
                other => other.to_string(),
            });
        }
        if let Some(c) = cores {
            if c > 0 {
                let sockets = physical_ids.len().max(1) as u32;
                info.physical_cores = Some(c * sockets);
            }
        }
        if let Some(m) = mhz {
            info.current_frequency_mhz = Some(m);
        }
        info.cache_l2_kb = cache_kb;
    }
    let f = cpu_freqs();
    if f.current_mhz.is_some() {
        info.current_frequency_mhz = f.current_mhz.or(info.current_frequency_mhz);
    }
    info.max_frequency_mhz = f.max_mhz;
    info.base_frequency_mhz = f.base_mhz;
    info
}

fn vendor_name(vendor_id: &str) -> &'static str {
    match vendor_id.to_lowercase().as_str() {
        "0x10de" => "NVIDIA",
        "0x1002" | "0x1022" => "AMD",
        "0x8086" => "Intel",
        "0x1af4" => "Red Hat (virtio)",
        _ => "Unknown",
    }
}

struct LspciGpu {
    model: String,
    vendor: String,
    driver: Option<String>,
}

fn lspci_gpus() -> Vec<LspciGpu> {
    let Some(out) = cmd("lspci", &["-nnk"], 6) else { return vec![] };
    let mut gpus = vec![];
    for block in out.split("\n\n") {
        let mut lines = block.lines();
        let Some(head) = lines.next() else { continue };
        if !(head.contains("VGA compatible controller") || head.contains("3D controller") || head.contains("Display controller")) {
            continue;
        }
        let desc = head.split_once(": ").map(|(_, d)| d).unwrap_or(head);
        let model = desc.split(" [").next().unwrap_or(desc).trim().to_string();
        let vendor = if head.contains("NVIDIA") {
            "NVIDIA"
        } else if head.contains("AMD") || head.contains("ATI") || head.contains("Advanced Micro Devices") {
            "AMD"
        } else if head.contains("Intel") {
            "Intel"
        } else {
            "Unknown"
        };
        let driver = lines.find_map(|l| l.trim().strip_prefix("Kernel driver in use:").map(|d| d.trim().to_string()));
        gpus.push(LspciGpu { model, vendor: vendor.to_string(), driver });
    }
    gpus
}

fn nvidia_smi_sample() -> Option<GpuSample> {
    let query = "name,memory.total,memory.used,utilization.gpu,temperature.gpu,clocks.current.graphics,clocks.current.memory,power.draw";
    let out = run_cmd("nvidia-smi", &[&format!("--query-gpu={}", query), "--format=csv,noheader,nounits"], Duration::from_secs(3))?;
    let line = out.lines().next()?;
    let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
    if parts.len() < 8 {
        return None;
    }
    let num = |i: usize| parts.get(i).and_then(|s| s.parse::<f64>().ok());
    Some(GpuSample {
        name: parts[0].to_string(),
        memory_total_bytes: num(1).map(|mb| (mb * 1_048_576.0) as u64),
        memory_used_bytes: num(2).map(|mb| (mb * 1_048_576.0) as u64),
        utilization_percent: num(3).map(|v| v as f32),
        temperature_c: num(4).map(|v| v as f32),
        core_clock_mhz: num(5),
        memory_clock_mhz: num(6),
        power_watts: num(7).map(|v| v as f32),
    })
}

fn read_amdgpu_sample() -> Option<GpuSample> {
    for card in list_dir("/sys/class/drm") {
        if !card.starts_with("card") || card.contains('-') {
            continue;
        }
        let dev = PathBuf::from("/sys/class/drm").join(&card).join("device");
        let busy = rf_f64(dev.join("gpu_busy_percent"))?;
        let name = rf(dev.join("uevent")).and_then(|u| u.lines().find_map(|l| l.strip_prefix("DRIVER=").map(|d| d.to_string()))).unwrap_or_else(|| "AMD GPU".into());
        let mut temp = None;
        for h in list_dir(dev.join("hwmon")) {
            if let Some(t) = rf_f64(dev.join("hwmon").join(&h).join("temp1_input")) {
                temp = Some((t / 1000.0) as f32);
            }
        }
        let mut power = None;
        for h in list_dir(dev.join("hwmon")) {
            if let Some(p) = rf_f64(dev.join("hwmon").join(&h).join("power1_average")) {
                power = Some((p / 1_000_000.0) as f32);
            }
        }
        let mem_total = rf_u64(dev.join("mem_info_vram_total"));
        let mem_used = rf_u64(dev.join("mem_info_vram_used"));
        let clock = |file: &str| -> Option<f64> {
            let text = rf(dev.join(file))?;
            text.lines().find(|l| l.contains('*')).and_then(|l| parse_first_number(l.split(':').nth(1).unwrap_or(l).trim_matches(|c: char| c == '*' || c.is_whitespace())))
        };
        return Some(GpuSample {
            name: format!("AMD Radeon ({})", name),
            utilization_percent: Some(busy.clamp(0.0, 100.0) as f32),
            temperature_c: temp,
            memory_used_bytes: mem_used,
            memory_total_bytes: mem_total,
            core_clock_mhz: clock("pp_dpm_sclk"),
            memory_clock_mhz: clock("pp_dpm_mclk"),
            power_watts: power,
        });
    }
    None
}

fn read_gpus(chips: &[HwmonChip]) -> Vec<GpuInfo> {
    let mut gpus: Vec<GpuInfo> = vec![];
    let nv = nvidia_smi_sample();
    let lspci = lspci_gpus();
    if let Some(n) = nv {
        gpus.push(GpuInfo {
            manufacturer: Some("NVIDIA".into()),
            model: Some(n.name.clone()),
            kind: Some("Dedicated".into()),
            dedicated_memory_bytes: n.memory_total_bytes,
            shared_memory_bytes: None,
            utilization_percent: n.utilization_percent,
            temperature_c: n.temperature_c,
            core_clock_mhz: n.core_clock_mhz,
            memory_clock_mhz: n.memory_clock_mhz,
            driver_version: cmd("nvidia-smi", &["--query-gpu=driver_version", "--format=csv,noheader"], 3).and_then(|s| s.lines().next().map(|l| l.trim().to_string())),
            driver_date: None,
            power_watts: n.power_watts,
        });
    }
    for g in lspci {
        if g.vendor == "NVIDIA" && !gpus.is_empty() {
            continue; // already described by nvidia-smi
        }
        let lower_driver = g.driver.clone().unwrap_or_default().to_lowercase();
        let mut dedicated = None;
        let mut kind = "Unknown";
        let mut is_amd_sysfs = false;
        for card in list_dir("/sys/class/drm") {
            if !card.starts_with("card") || card.contains('-') {
                continue;
            }
            let dev = PathBuf::from("/sys/class/drm").join(&card).join("device");
            if let Some(vendor) = rf(dev.join("vendor")) {
                let expected = match g.vendor.as_str() {
                    "AMD" => "0x1002",
                    "Intel" => "0x8086",
                    "NVIDIA" => "0x10de",
                    _ => "",
                };
                if vendor.eq_ignore_ascii_case(expected) {
                    if let Some(v) = rf_u64(dev.join("mem_info_vram_total")) {
                        dedicated = Some(v);
                        kind = if v >= 512 * 1024 * 1024 { "Dedicated" } else { "Integrated" };
                        is_amd_sysfs = true;
                    }
                    break;
                }
            }
        }
        if dedicated.is_none() {
            if lower_driver.contains("nvidia") {
                kind = "Dedicated";
            } else if g.vendor == "AMD" {
                kind = if g.model.to_lowercase().contains("radeon") || g.model.to_lowercase().contains("rx ") { "Dedicated" } else { "Integrated" };
            } else if g.vendor == "Intel" {
                kind = "Integrated";
            }
        }
        let _ = is_amd_sysfs;
        gpus.push(GpuInfo {
            manufacturer: Some(g.vendor.clone()),
            model: Some(g.model.clone()),
            kind: Some(kind.into()),
            dedicated_memory_bytes: dedicated,
            shared_memory_bytes: None,
            utilization_percent: None,
            temperature_c: None,
            core_clock_mhz: None,
            memory_clock_mhz: None,
            driver_version: g.driver.clone().or_else(|| rf("/sys/module/amdgpu/version")),
            driver_date: None,
            power_watts: None,
        });
    }
    // Some minimal systems have DRM cards without lspci (for example containers or VMs).
    if gpus.is_empty() {
        if let Some(amdgpu) = read_amdgpu_sample() {
            gpus.push(GpuInfo {
                manufacturer: Some("AMD".into()),
                model: Some(amdgpu.name),
                kind: Some("Unknown".into()),
                dedicated_memory_bytes: amdgpu.memory_total_bytes,
                utilization_percent: amdgpu.utilization_percent,
                temperature_c: amdgpu.temperature_c,
                core_clock_mhz: amdgpu.core_clock_mhz,
                memory_clock_mhz: amdgpu.memory_clock_mhz,
                ..Default::default()
            });
        }
    }
    // Fill temperatures from GPU hwmon chips (amdgpu exposes amdgpu hwmon).
    for chip in chips {
        if chip.chip == "amdgpu" || chip.chip == "nouveau" || chip.chip == "radeon" {
            let temps = read_hwmon_temps(chip);
            if let Some((_, t)) = temps.into_iter().next() {
                if let Some(g) = gpus.iter_mut().find(|g| g.temperature_c.is_none() && matches!(g.manufacturer.as_deref(), Some("AMD") | Some("NVIDIA"))) {
                    g.temperature_c = Some(t);
                }
            }
        }
    }
    gpus
}

/// Parse EDID bytes for a monitor name and preferred timing.
pub fn parse_edid(bytes: &[u8]) -> (Option<String>, Option<(u32, u32, f64)>) {
    if bytes.len() < 128 || &bytes[0..8] != [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00] {
        return (None, None);
    }
    let mut name = None;
    for off in [54usize, 72, 90, 108] {
        if off + 18 > bytes.len() {
            break;
        }
        if bytes[off] == 0 && bytes[off + 1] == 0 && bytes[off + 2] == 0 && bytes[off + 3] == 0xFC {
            let raw: Vec<u8> = bytes[off + 5..off + 18].iter().copied().take_while(|b| *b != 0 && *b != 0x0A).collect();
            let s = String::from_utf8_lossy(&raw).trim().to_string();
            if !s.is_empty() {
                name = Some(s);
                break;
            }
        }
    }
    let mut timing = None;
    let px = u16::from_le_bytes([bytes[54], bytes[55]]) as u64 * 10_000;
    if px > 0 {
        let ha = bytes[56] as u32 + (((bytes[58] as u32 & 0xF0) << 4) as u32);
        let hb = bytes[57] as u32 + ((bytes[58] as u32 & 0x0F) << 8);
        let va = bytes[59] as u32 + ((bytes[61] as u32 & 0xF0) << 4);
        let vb = bytes[60] as u32 + ((bytes[61] as u32 & 0x0F) << 8);
        let total = (ha + hb) as u64 * (va + vb) as u64;
        if ha >= 640 && va >= 480 && total > 0 {
            let hz = (px as f64 / total as f64 * 1000.0).round() / 1000.0;
            if (20.0..=360.0).contains(&hz) {
                timing = Some((ha, va, (hz * 100.0).round() / 100.0));
            }
        }
    }
    (name, timing)
}

fn read_displays() -> Vec<DisplayInfo> {
    let mut out = vec![];
    for name in list_dir("/sys/class/drm") {
        let dir = PathBuf::from("/sys/class/drm").join(&name);
        if !dir.join("status").exists() {
            continue;
        }
        let status = rf(dir.join("status")).unwrap_or_default();
        if status != "connected" {
            continue;
        }
        let connector = name.split_once('-').map(|(_, c)| c.to_string()).unwrap_or_else(|| name.clone());
        let mut mon_name = None;
        let mut timing = None;
        if let Ok(edid) = fs::read(dir.join("edid")) {
            let (n, t) = parse_edid(&edid);
            mon_name = n;
            timing = t;
        }
        if timing.is_none() {
            if let Some(modes) = rf(dir.join("modes")) {
                if let Some(first) = modes.lines().next() {
                    if let Some((w, h)) = first.split_once('x') {
                        timing = Some((w.parse().unwrap_or(0), h.parse().unwrap_or(0), 0.0));
                    }
                }
            }
        }
        out.push(DisplayInfo {
            name: mon_name.unwrap_or_else(|| format!("Display ({})", connector)),
            manufacturer: None,
            year: None,
            width: timing.map(|t| t.0),
            height: timing.map(|t| t.1),
            refresh_rate_hz: timing.map(|t| t.2).filter(|r| *r > 0.0),
        });
    }
    // Replace refresh rate with values from xrandr when a display server is available.
    if let Some(text) = cmd("xrandr", &["--query"], 4) {
        let mut rates: Vec<f64> = vec![];
        for line in text.lines() {
            if line.starts_with(' ') || !line.contains('*') {
                continue;
            }
            for part in line.split_whitespace() {
                if let Some(r) = part.strip_suffix('*').or_else(|| part.strip_suffix("*+")).or_else(|| part.strip_suffix("+*")) {
                    if let Ok(hz) = r.parse::<f64>() {
                        rates.push(hz);
                    }
                }
            }
        }
        for (i, d) in out.iter_mut().enumerate() {
            if let Some(r) = rates.get(i) {
                d.refresh_rate_hz = Some(*r);
            }
        }
    }
    out
}

fn read_network_adapters() -> Vec<NetworkAdapter> {
    let mut out = vec![];
    let addresses = cmd("ip", &["-o", "-4", "addr", "show"], 4).unwrap_or_default();
    let routes = cmd("ip", &["route", "show", "default"], 4).unwrap_or_default();
    let dns: Vec<String> = rf("/etc/resolv.conf")
        .map(|t| t.lines().filter_map(|l| l.trim().strip_prefix("nameserver").map(|s| s.trim().to_string())).collect())
        .unwrap_or_default();
    for n in list_dir("/sys/class/net") {
        if n == "lo" {
            continue;
        }
        let dir = PathBuf::from("/sys/class/net").join(&n);
        let physical = dir.join("device").exists();
        let wireless = dir.join("wireless").exists() || dir.join("phy80211").exists();
        if !physical && !wireless {
            continue;
        }
        let oper = rf(dir.join("operstate")).unwrap_or_default();
        let speed = rf_f64(dir.join("speed")).filter(|s| *s > 0.0).map(|s| (s * 1_000_000.0) as u64);
        let mut ips = vec![];
        for line in addresses.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 && parts[1] == &n {
                if let Some((ip, _)) = parts[3].split_once('/') {
                    ips.push(ip.to_string());
                }
            }
        }
        let gateway = routes.lines().find(|l| l.contains(&format!("dev {}", n))).and_then(|l| l.split_whitespace().position(|w| w == "via").and_then(|i| l.split_whitespace().nth(i + 1).map(|s| s.to_string())));
        out.push(NetworkAdapter {
            name: n.clone(),
            manufacturer: rf(dir.join("device/vendor")).map(|v| vendor_name(&v).to_string()),
            mac_address: rf(dir.join("address")),
            speed_bps: speed,
            adapter_type: Some(if wireless { "Wireless".into() } else { "Ethernet".into() }),
            ip_addresses: ips.clone(),
            gateways: gateway.iter().cloned().collect(),
            dns_servers: if !ips.is_empty() { dns.clone() } else { vec![] },
            dhcp_enabled: None,
            connected: Some(oper == "up"),
        });
    }
    out
}

fn read_battery() -> Option<BatteryInfo> {
    for n in list_dir("/sys/class/power_supply") {
        let dir = PathBuf::from("/sys/class/power_supply").join(&n);
        let kind = rf(dir.join("type")).unwrap_or_default();
        if kind != "Battery" {
            continue;
        }
        let charge = rf_f64(dir.join("capacity")).map(|c| c as f32);
        let status = rf(dir.join("status"));
        let energy_full = rf_f64(dir.join("energy_full")).map(|v| v / 1000.0).or_else(|| rf_f64(dir.join("charge_full")).map(|v| v / 1000.0));
        let energy_design = rf_f64(dir.join("energy_full_design")).map(|v| v / 1000.0).or_else(|| rf_f64(dir.join("charge_full_design")).map(|v| v / 1000.0));
        let energy_now = rf_f64(dir.join("energy_now")).map(|v| v / 1000.0).or_else(|| rf_f64(dir.join("charge_now")).map(|v| v / 1000.0));
        let power_now = rf_f64(dir.join("power_now")).map(|v| v / 1_000_000.0).or_else(|| rf_f64(dir.join("current_now")).map(|v| v / 1_000_000.0));
        let health = match (energy_full, energy_design) {
            (Some(f), Some(d)) if f > 0.0 && d > 0.0 => Some((f / d * 100.0).min(100.0) as f32),
            _ => None,
        };
        let time = match (energy_now, power_now, status.as_deref()) {
            (Some(now), Some(p), Some("Discharging")) if p > 0.0 => Some(((now / p) * 60.0) as u32),
            _ => None,
        };
        return Some(BatteryInfo {
            name: n,
            charge_percent: charge,
            status,
            design_capacity_mwh: energy_design,
            full_capacity_mwh: energy_full,
            current_capacity_mwh: energy_now,
            health_percent: health,
            cycle_count: rf_u64(dir.join("cycle_count")).map(|c| c as u32),
            voltage_mv: rf_f64(dir.join("voltage_now")).map(|v| v / 1000.0),
            estimated_time_min: time,
        });
    }
    None
}

fn parse_dmidecode_modules(text: &str) -> Vec<MemoryModule> {
    let mut modules = vec![];
    let mut cur: Option<MemoryModule> = None;
    for line in text.lines() {
        if line.starts_with("Memory Device") {
            if let Some(m) = cur.take() {
                if m.capacity_bytes.unwrap_or(0) > 0 {
                    modules.push(m);
                }
            }
            cur = Some(MemoryModule::default());
            continue;
        }
        let Some(m) = cur.as_mut() else { continue };
        let Some((k, v)) = line.split_once(':') else { continue };
        let k = k.trim();
        let v = v.trim();
        match k {
            "Size" => {
                if v.contains("No Module") || v.starts_with("0 ") {
                    m.capacity_bytes = Some(0);
                } else {
                    let n = parse_first_number(v).unwrap_or(0.0);
                    let bytes = if v.contains("GB") {
                        n * 1024.0 * 1024.0 * 1024.0
                    } else if v.contains("MB") {
                        n * 1024.0 * 1024.0
                    } else {
                        0.0
                    };
                    m.capacity_bytes = Some(bytes as u64);
                }
            }
            "Locator" => m.slot = Some(v.to_string()),
            "Manufacturer" => {
                if v != "Unknown" && !v.is_empty() && v != "Not Specified" {
                    m.manufacturer = Some(v.to_string());
                }
            }
            "Part Number" => {
                if v != "Unknown" && !v.is_empty() && v != "Not Specified" {
                    m.part_number = Some(v.to_string());
                }
            }
            "Type" => {
                if v.starts_with("DDR") || v.starts_with("LPDDR") {
                    m.memory_type = Some(v.to_string());
                }
            }
            "Speed" => {
                if let Some(n) = parse_first_number(v) {
                    m.speed_mhz = Some(n as u32);
                }
            }
            "Configured Memory Speed" | "Configured Clock Speed" => {
                if let Some(n) = parse_first_number(v) {
                    m.configured_speed_mhz = Some(n as u32);
                }
            }
            "Form Factor" => m.form_factor = Some(v.to_string()),
            _ => {}
        }
    }
    if let Some(m) = cur {
        if m.capacity_bytes.unwrap_or(0) > 0 {
            modules.push(m);
        }
    }
    modules
}

fn read_storage() -> (Vec<StorageDevice>, Vec<String>) {
    let mut gaps = vec![];
    let mut out = vec![];
    let lsblk = cmd("lsblk", &["-J", "-b", "-o", "NAME,KNAME,TYPE,SIZE,MODEL,VENDOR,ROTA,TRAN,MOUNTPOINT,FSTYPE,PKNAME"], 8).and_then(|t| parse_json_output(&t));
    let mut df_rows: Vec<(String, u64, String, String)> = vec![]; // (device, avail, mount, fstype)
    if let Some(df) = cmd("df", &["-P", "-B1"], 6) {
        for line in df.lines().skip(1) {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 6 {
                let dev = p[0].to_string();
                let avail = p[3].parse::<u64>().unwrap_or(0);
                let mount = p[5].to_string();
                df_rows.push((dev, avail, mount, String::new()));
            }
        }
    }
    let mut nvme_health_available = false;
    let mut smart_available = false;
    let mut add_disk = |kname: &str, model: Option<String>, vendor: Option<String>, size: Option<u64>, rota: Option<u64>, tran: Option<String>, mount: Option<String>, fstype: Option<String>, free: Option<u64>| {
        let dir = PathBuf::from("/sys/block").join(kname);
        let rotational = rota.or_else(|| rf_u64(dir.join("queue/rotational")));
        let is_nvme = kname.starts_with("nvme");
        let kind = if is_nvme {
            "SSD"
        } else if rotational == Some(1) {
            "HDD"
        } else if rotational == Some(0) {
            "SSD"
        } else {
            "Unknown"
        };
        let mut details = vec![];
        let mut warnings = vec![];
        let mut smart_status = None;
        let mut temperature_c = None;
        let mut health_percent = None;
        let mut power_on_hours = None;
        let mut media_errors = None;
        let mut percentage_used = None;
        let mut prediction_failure = None;
        let mut read_errors = None;
        let mut write_errors = None;
        let mut firmware = None;
        if is_nvme {
            let ctrl = kname.split('n').next().unwrap_or(kname);
            let ctrl_dir = PathBuf::from("/sys/class/nvme").join(ctrl);
            firmware = rf(ctrl_dir.join("firmware_rev"));
            // nvme-cli may work without root on some distributions. Try it, otherwise skip.
            if let Some(json) = cmd("nvme", &["smart-log", &format!("/dev/{}", ctrl), "--output-format=json"], 4).and_then(|t| parse_json_output(&t)) {
                nvme_health_available = true;
                if let Some(t) = get_f64(&json, "temperature").or_else(|| get_f64(&json, "temperature_sensor_1")) {
                    let c = if t > 200.0 { (t - 273.15) as f32 } else { t as f32 };
                    temperature_c = Some(c);
                }
                media_errors = get_u64(&json, "media_errors");
                power_on_hours = get_u64(&json, "power_on_hours");
                percentage_used = get_f64(&json, "percentage_used").map(|v| v as f32);
                let critical = get_u64(&json, "critical_warning").unwrap_or(0);
                if critical > 0 {
                    prediction_failure = Some(true);
                    warnings.push(format!("NVMe controller reports critical warning bits: {}", critical));
                }
                if let Some(p) = percentage_used {
                    health_percent = Some((100.0 - p).clamp(0.0, 100.0));
                }
            }
        } else {
            // smartctl needs smartmontools and usually elevated rights. It is optional.
            if let Some(json) = cmd("smartctl", &["-j", "-a", &format!("/dev/{}", kname)], 5).and_then(|t| parse_json_output(&t)) {
                smart_available = true;
                let passed = json.get("smart_status").and_then(|s| get_bool(s, "passed"));
                match passed {
                    Some(true) => smart_status = Some("Passed".into()),
                    Some(false) => {
                        smart_status = Some("FAILED".into());
                        prediction_failure = Some(true);
                        warnings.push("SMART overall-health self-assessment test result: FAILED".into());
                    }
                    None => {}
                }
                if let Some(t) = json.get("temperature").and_then(|t| get_f64(t, "current")) {
                    temperature_c = Some(t as f32);
                }
                if let Some(attrs) = json.get("ata_smart_attributes").and_then(|a| a.get("table")).and_then(|t| t.as_array()) {
                    for attr in attrs {
                        let id = get_u64(attr, "id");
                        let raw = attr.get("raw").and_then(|r| get_u64(r, "value"));
                        match id {
                            Some(9) => power_on_hours = raw,
                            Some(5) => {
                                if raw.unwrap_or(0) > 0 {
                                    read_errors = raw;
                                    warnings.push(format!("SMART reallocated sector count: {}", raw.unwrap_or(0)));
                                }
                            }
                            Some(187) | Some(198) => {
                                if raw.unwrap_or(0) > 0 {
                                    read_errors = Some(read_errors.unwrap_or(0).max(raw.unwrap_or(0)));
                                }
                            }
                            Some(194) => {
                                if temperature_c.is_none() {
                                    temperature_c = raw.map(|v| v as f32).filter(|v| *v > 0.0 && *v < 100.0);
                                }
                            }
                            Some(241) | Some(246) | Some(247) => {
                                write_errors = Some(write_errors.unwrap_or(0).max(raw.unwrap_or(0)));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        if let Some(f) = &firmware {
            details.push(format!("Firmware: {}", f));
        }
        if let Some(m) = &mount {
            details.push(format!("Mounted at {}", m));
        }
        out.push(StorageDevice {
            name: kname.to_string(),
            manufacturer: vendor.filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("unknown")),
            model: model.filter(|m| !m.trim().is_empty()).map(|m| m.trim().to_string()),
            kind: Some(kind.into()),
            interface: tran.filter(|t| !t.is_empty()).or(if is_nvme { Some("nvme".into()) } else { None }),
            capacity_bytes: size,
            free_bytes: free,
            file_system: fstype,
            mount_point: mount,
            firmware,
            smart_status,
            temperature_c,
            health_percent,
            power_on_hours,
            read_errors,
            write_errors,
            media_errors,
            percentage_used,
            prediction_failure,
            is_removable: rf(dir.join("removable")).map(|r| r == "1"),
            details,
            warnings,
        });
    };

    if let Some(v) = lsblk {
        for dev in json_array(v.get("blockdevices").cloned().unwrap_or(Value::Null)) {
            let typ = get_str(&dev, "type").unwrap_or_default();
            if typ != "disk" {
                continue;
            }
            let kname = get_str(&dev, "kname").or_else(|| get_str(&dev, "name")).unwrap_or_default();
            if kname.is_empty() || kname.starts_with("loop") || kname.starts_with("ram") || kname.starts_with("sr") || kname.starts_with("dm-") || kname.starts_with("md") || kname.starts_with("zram") {
                continue;
            }
            let kids = dev.get("children").and_then(|c| c.as_array()).cloned().unwrap_or_default();
            let mut mount = get_str(&dev, "mountpoint");
            let mut fstype = get_str(&dev, "fstype");
            let mut free = None;
            let mut free_devices: Vec<String> = vec![];
            let mut all_names: Vec<String> = vec![kname.clone()];
            for k in &kids {
                let kn = get_str(k, "kname").or_else(|| get_str(k, "name")).unwrap_or_default();
                all_names.push(kn);
                if mount.is_none() {
                    if let Some(mp) = get_str(k, "mountpoint") {
                        mount = Some(mp);
                        fstype = get_str(k, "fstype");
                    }
                }
            }
            for (devpath, avail, mp, _) in &df_rows {
                let short = devpath.trim_start_matches("/dev/");
                if all_names.iter().any(|n| n == short) {
                    if mount.is_none() {
                        mount = Some(mp.clone());
                    }
                    free = Some(free.unwrap_or(0) + avail);
                    free_devices.push(mp.clone());
                }
            }
            let size = get_u64(&dev, "size");
            add_disk(
                &kname,
                get_str(&dev, "model"),
                get_str(&dev, "vendor"),
                size,
                get_u64(&dev, "rota"),
                get_str(&dev, "tran"),
                mount,
                fstype,
                free,
            );
        }
    }
    if out.is_empty() {
        gaps.push("Storage devices could not be listed with lsblk. The util-linux package is required for detailed storage data.".into());
    } else {
        if !smart_available {
            gaps.push("SATA/NVMe SMART details are shown only when smartmontools is installed and the drive allows an unprivileged query.".into());
        }
        let _ = nvme_health_available;
    }
    (out, gaps)
}

pub fn collect_hardware(base: &BaseMetrics) -> HardwareInfo {
    let mut gaps: Vec<String> = vec![];
    let mut hw = HardwareInfo { platform: platform_name().into(), collected_at: unix_now(), ..Default::default() };
    let chips = hwmon_chips();

    // CPU
    hw.cpu = cpu_from_cpuinfo(base);
    let (cpu_temp, mut sensor_readings) = cpu_temperature_now(&chips);
    hw.cpu.temperature_c = cpu_temp;
    hw.cpu.power_watts = read_cpu_power_rapl();
    if cpu_temp.is_none() {
        gaps.push("No CPU temperature sensor was found in /sys/class/hwmon or /sys/class/thermal. Install lm-sensors and load the matching kernel module if available.".into());
    }
    if hw.cpu.power_watts.is_none() {
        gaps.push("CPU power consumption is not exposed (RAPL energy counters are not readable for this user).".into());
    }

    // Memory
    hw.memory = memory_from_base(base, swap_from_meminfo());
    let mut modules: Vec<MemoryModule> = vec![];
    if let Some(text) = cmd("dmidecode", &["-t", "memory"], 5) {
        modules = parse_dmidecode_modules(&text);
    }
    if modules.is_empty() {
        gaps.push("Memory module details (slots, speed, type) need dmidecode with root rights on many distributions.".into());
    }
    if let Some(m) = modules.first() {
        hw.memory.memory_type = m.memory_type.clone();
    }
    let speeds: Vec<u32> = modules.iter().filter_map(|m| m.configured_speed_mhz.or(m.speed_mhz)).collect();
    hw.memory.speed_mhz = speeds.iter().min().copied();
    if modules.len() >= 2 {
        let same = modules.iter().map(|m| m.capacity_bytes.unwrap_or(0)).collect::<std::collections::BTreeSet<_>>().len() == 1;
        let slots: Vec<String> = modules.iter().filter_map(|m| m.slot.clone()).collect();
        hw.memory.channel_configuration = Some(if same {
            format!("{} matched modules in slots {}", modules.len(), slots.join(", "))
        } else {
            format!("{} modules with different capacities installed", modules.len())
        });
    } else if modules.len() == 1 {
        hw.memory.channel_configuration = Some("Single module installed (single-channel)".into());
    }
    hw.memory.modules = modules;

    // Motherboard / firmware
    let dmi = "/sys/class/dmi/id";
    hw.motherboard = MotherboardInfo {
        manufacturer: rf(format!("{}/board_vendor", dmi)),
        model: rf(format!("{}/board_name", dmi)),
        version: rf(format!("{}/board_version", dmi)),
        bios_vendor: rf(format!("{}/bios_vendor", dmi)),
        bios_version: rf(format!("{}/bios_version", dmi)),
        bios_date: rf(format!("{}/bios_date", dmi)),
        firmware_mode: Some(if Path::new("/sys/firmware/efi").exists() { "UEFI".into() } else { "Legacy BIOS".into() }),
        system_manufacturer: rf(format!("{}/sys_vendor", dmi)),
        system_model: rf(format!("{}/product_name", dmi)),
        uuid: rf(format!("{}/product_uuid", dmi)),
    };
    if hw.motherboard.model.is_none() && hw.motherboard.bios_version.is_none() {
        gaps.push("DMI firmware information is not readable on this system.".into());
    }

    // GPU
    hw.gpus = read_gpus(&chips);
    if hw.gpus.is_empty() {
        gaps.push("No graphics adapter was detected. Install pciutils (lspci) for detailed GPU information.".into());
    } else {
        let any_temp = hw.gpus.iter().any(|g| g.temperature_c.is_some());
        if !any_temp {
            gaps.push("GPU temperature is not exposed by the active driver on this system.".into());
        }
    }

    // Displays
    hw.displays = read_displays();
    if hw.displays.is_empty() {
        gaps.push("No connected display was found in /sys/class/drm (this is normal on servers and in remote sessions).".into());
    }

    // Audio
    if let Some(cards) = rf("/proc/asound/cards") {
        for line in cards.lines() {
            if let Some(start) = line.find('[') {
                if let Some(end) = line[start..].find(']') {
                    let id = line[start + 1..start + end].trim().to_string();
                    let name = line.split_once("]: ").or_else(|| line.split_once("]:")).map(|(_, n)| n.trim().to_string()).unwrap_or_default();
                    if !id.is_empty() || !name.is_empty() {
                        hw.audio_devices.push(SimpleDevice { name: if name.is_empty() { id } else { name }, manufacturer: None, status: None, detail: Some("ALSA sound card".into()) });
                    }
                }
            }
        }
    }
    if hw.audio_devices.is_empty() {
        gaps.push("No ALSA sound cards were found in /proc/asound/cards.".into());
    }

    // Network
    hw.network_adapters = read_network_adapters();
    if hw.network_adapters.is_empty() {
        gaps.push("No physical network adapters were found in /sys/class/net.".into());
    }

    // Battery
    hw.battery = read_battery();
    if hw.battery.is_none() {
        gaps.push("No battery was found (this is expected on desktops).".into());
    }

    // Fans and sensors
    for chip in &chips {
        for (label, c) in read_hwmon_temps(chip) {
            if !sensor_readings.iter().any(|r| r.label == label) {
                sensor_readings.push(SensorReading { label, value_c: c });
            }
        }
        for (label, rpm) in read_hwmon_fans(chip) {
            hw.fans.push(FanInfo { name: label, speed_rpm: Some(rpm), percent: None, status: None });
        }
        for f in list_dir(&chip.dir) {
            if let Some(rest) = f.strip_prefix("power") {
                if rest.ends_with("_average") {
                    if let Some(uw) = rf_f64(chip.dir.join(&f)) {
                        let w = uw / 1_000_000.0;
                        if w > 0.0 && w < 2000.0 {
                            sensor_readings.push(SensorReading { label: format!("{} {}", chip.chip, f.trim_end_matches("_average")), value_c: w as f32 });
                        }
                    }
                }
            }
        }
    }
    if hw.fans.is_empty() {
        gaps.push("No fan speed sensors were found in /sys/class/hwmon.".into());
    }
    // Generic temperature probes from hwmon (non-CPU) are useful for the sensor list.
    for chip in &chips {
        if is_cpu_temp_chip(&chip.chip) {
            continue;
        }
        for (label, c) in read_hwmon_temps(chip) {
            sensor_readings.push(SensorReading { label, value_c: c });
        }
    }
    hw.sensors = sensor_readings.into_iter().map(|r| SensorInfo { name: r.label, kind: "temperature".into(), value: r.value_c as f64, unit: "°C".into(), source: Some("/sys/class/hwmon".into()) }).collect();

    // Storage
    let (storage, sgaps) = read_storage();
    hw.storage = storage;
    gaps.extend(sgaps);

    // Connected USB devices
    for d in list_dir("/sys/bus/usb/devices") {
        if !d.contains('-') {
            continue;
        }
        let dir = PathBuf::from("/sys/bus/usb/devices").join(&d);
        if let Some(product) = rf(dir.join("product")) {
            let manufacturer = rf(dir.join("manufacturer"));
            hw.connected_devices.push(SimpleDevice { name: product, manufacturer, status: Some("Connected".into()), detail: rf(dir.join("idVendor")).zip(rf(dir.join("idProduct"))).map(|(a, b)| format!("{}:{}", a, b)) });
            if hw.connected_devices.len() >= 30 {
                break;
            }
        }
    }
    hw.data_gaps = gaps;
    hw
}

// ---------------------------------------------------------------------------
// System intelligence
// ---------------------------------------------------------------------------

fn read_os_release() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(text) = rf("/etc/os-release").or_else(|| rf("/usr/lib/os-release")) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.to_string(), v.trim().trim_matches('"').to_string());
            }
        }
    }
    map
}

fn parse_autostart_desktop(content: &str, location: &str) -> Option<StartupApp> {
    let mut name = None;
    let mut exec = None;
    let mut enabled = true;
    let mut hidden = false;
    for line in content.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match k.trim() {
            "Name" => name = Some(v.trim().to_string()),
            "Exec" => exec = Some(v.trim().to_string()),
            "Hidden" => hidden = v.trim().eq_ignore_ascii_case("true"),
            "X-GNOME-Autostart-enabled" => enabled = !v.trim().eq_ignore_ascii_case("false"),
            _ => {}
        }
    }
    if hidden {
        return None;
    }
    let name = name?;
    Some(StartupApp { name, command: exec, location: Some(location.to_string()), enabled: Some(enabled) })
}

fn read_startup_apps() -> Vec<StartupApp> {
    let mut out = vec![];
    let mut dirs: Vec<PathBuf> = vec![PathBuf::from("/etc/xdg/autostart")];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".config/autostart"));
    }
    for dir in dirs {
        for f in list_dir(&dir) {
            if !f.ends_with(".desktop") {
                continue;
            }
            if let Ok(content) = fs::read_to_string(dir.join(&f)) {
                if let Some(app) = parse_autostart_desktop(&content, &dir.join(&f).to_string_lossy()) {
                    out.push(app);
                }
            }
        }
    }
    out
}

fn parse_journal_json_lines(text: &str) -> Vec<SystemError> {
    let mut out = vec![];
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let ts = get_str(&v, "____REALTIME_TIMESTAMP")
            .or_else(|| get_str(&v, "__REALTIME_TIMESTAMP"))
            .and_then(|s| s.parse::<i64>().ok())
            .and_then(|us| chrono::DateTime::from_timestamp(us / 1_000_000, 0))
            .map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
            .unwrap_or_default();
        let source = get_str(&v, "SYSLOG_IDENTIFIER").or_else(|| get_str(&v, "_COMM")).unwrap_or_else(|| "journal".into());
        let priority = get_str(&v, "PRIORITY").unwrap_or_else(|| "3".into());
        let severity = match priority.as_str() {
            "0" | "1" | "2" => "critical",
            "3" => "error",
            _ => "warning",
        };
        let message = match v.get("MESSAGE") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Array(bytes)) => bytes.iter().filter_map(|b| b.as_u64()).filter_map(|b| u8::try_from(b).ok()).map(|b| b as char).collect::<String>(),
            _ => String::new(),
        };
        let clean = message.replace(['\r', '\n'], " ");
        out.push(SystemError { timestamp: ts, source, severity: severity.into(), event_id: get_str(&v, "SYSLOG_IDENTIFIER").and(None), message: clean.chars().take(240).collect() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dmidecode_memory() {
        let text = include_str!("../../tests/fixtures/dmidecode_memory.txt");
        let modules = parse_dmidecode_modules(text);
        assert_eq!(modules.len(), 2);
        assert_eq!(modules[0].slot.as_deref(), Some("DIMM_A1"));
        assert_eq!(modules[0].capacity_bytes, Some(8 * 1024 * 1024 * 1024));
        assert_eq!(modules[0].configured_speed_mhz, Some(3200));
        assert_eq!(modules[0].memory_type.as_deref(), Some("DDR4"));
        assert_eq!(modules[1].manufacturer.as_deref(), Some("Crucial"));
    }
}

pub fn collect_system(mut os: OsInfo, processes: Vec<ProcessInfo>) -> SystemInfo {
    let mut sys = SystemInfo { processes, collected_at: unix_now(), ..Default::default() };
    let rel = read_os_release();
    if let Some(n) = rel.get("PRETTY_NAME") {
        os.name = Some(n.clone());
    } else if let Some(n) = rel.get("NAME") {
        os.name = Some(match rel.get("VERSION_ID") {
            Some(v) => format!("{} {}", n, v),
            None => n.clone(),
        });
    }
    if let Some(k) = cmd("uname", &["-r"], 3) {
        os.kernel_version = Some(format!("Linux {}", k.trim()));
    }
    if os.boot_time.is_none() {
        let bt = chrono::Local::now() - chrono::Duration::seconds(os.uptime_seconds as i64);
        os.boot_time = Some(bt.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
    }
    if os.install_date.is_none() {
        if let Some(stat) = fs::metadata("/etc/machine-id").ok().and_then(|m| m.modified().ok()) {
            if let Ok(d) = stat.duration_since(std::time::UNIX_EPOCH) {
                if let Some(dt) = chrono::DateTime::from_timestamp(d.as_secs() as i64, 0) {
                    os.install_date = Some(format!("{} (created when the system was installed or first booted)", dt.format("%Y-%m-%d")));
                }
            }
        }
    }
    sys.os = os;

    // Kernel modules as drivers
    if let Some(text) = rf("/proc/modules") {
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let name = parts.next().unwrap_or("");
            let _size = parts.next();
            let used = parts.next().unwrap_or("0");
            if name.is_empty() {
                continue;
            }
            sys.drivers_total += 1;
            if sys.drivers.len() < 80 {
                let version = rf(format!("/sys/module/{}/version", name));
                sys.drivers.push(DriverInfo { name: name.to_string(), version, provider: Some("Linux kernel module".into()), date: Some(format!("used by {} module reference(s)", used)) });
            }
        }
    }
    if sys.drivers_total == 0 {
        sys.data_gaps.push("Kernel module list (/proc/modules) is not available.".into());
    }

    // Startup applications
    sys.startup_apps = read_startup_apps();

    // Services from systemd
    if let Some(out) = cmd("systemctl", &["list-unit-files", "--type=service", "--state=enabled", "--no-pager", "--no-legend"], 6) {
        for line in out.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 2 && p[0].ends_with(".service") {
                sys.services.push(ServiceInfo { name: p[0].to_string(), display_name: None, status: Some(p[1].to_string()), start_mode: Some("enabled".into()) });
            }
        }
        if let Some(run) = cmd("systemctl", &["list-units", "--type=service", "--state=running", "--no-pager", "--no-legend", "--plain"], 6) {
            for line in run.lines() {
                let p: Vec<&str> = line.split_whitespace().collect();
                if p.len() >= 2 && p[0].ends_with(".service") {
                    if let Some(existing) = sys.services.iter_mut().find(|s| s.name == p[0]) {
                        existing.status = Some("enabled, running".into());
                    } else {
                        sys.services.push(ServiceInfo { name: p[0].to_string(), display_name: None, status: Some("running".into()), start_mode: Some("other".into()) });
                    }
                }
            }
        }
    } else {
        sys.data_gaps.push("systemd service information is not available on this system.".into());
    }

    // Journal errors (priority <= err) from the current boot.
    let mut journal_ok = false;
    if let Some(out) = cmd("journalctl", &["-p", "3", "-b", "--no-pager", "-n", "120", "-o", "json"], 8) {
        let errors = parse_journal_json_lines(&out);
        journal_ok = true;
        for e in errors {
            // Kernel messages that mention a device or driver also count as driver hints.
            let lower = e.message.to_lowercase();
            if e.source.to_lowercase().contains("kernel") && (lower.contains("firmware") || lower.contains("i915") || lower.contains("amdgpu") || lower.contains("nvme") || lower.contains("ata") || lower.contains("usb") || lower.contains("failed")) && sys.driver_issues.len() < 12 {
                sys.driver_issues.push(DriverIssue { device: e.source.clone(), error_code: "kernel log".into(), description: Some(e.message.chars().take(160).collect()) });
            }
            sys.system_errors.push(e);
        }
    }
    if !journal_ok {
        sys.data_gaps.push("System journal errors could not be read. Add your user to the systemd-journal group (or run a desktop session with journal access) to enable this check.".into());
    }

    // Power configuration
    let mut notes = vec![];
    if let Some(p) = cmd("powerprofilesctl", &["get"], 3) {
        sys.power.active_scheme = Some(format!("power-profiles-daemon: {}", p.trim()));
    } else if let Some(p) = cmd("cat", &["/sys/firmware/acpi/platform_profile"], 2) {
        sys.power.active_scheme = Some(format!("ACPI platform profile: {}", p.trim()));
    }
    match rf("/sys/class/power_supply/AC/online").or_else(|| rf("/sys/class/power_supply/ACAD/online")).or_else(|| rf("/sys/class/power_supply/ADP1/online")) {
        Some(v) => notes.push(format!("AC adapter online: {}", if v == "1" { "yes" } else { "no" })),
        None => notes.push("No AC adapter state was found in /sys/class/power_supply (desktops may not expose one).".into()),
    }
    for z in list_dir("/sys/class/power_supply") {
        let d = PathBuf::from("/sys/class/power_supply").join(&z);
        if kind_is_battery(&d) {
            if let Some(profile) = rf(d.join("charge_control_end_threshold")) {
                notes.push(format!("Battery {} charge limit: {}%", z, profile));
            }
        }
    }
    sys.power.notes = notes;

    // Network configuration
    let mut net = NetworkConfig::default();
    let route = cmd("ip", &["route", "show", "default"], 4).unwrap_or_default();
    net.default_gateway = route.lines().next().and_then(|l| {
        let p: Vec<&str> = l.split_whitespace().collect();
        p.iter().position(|w| *w == "via").and_then(|i| p.get(i + 1).map(|s| s.to_string()))
    });
    net.dns_servers = rf("/etc/resolv.conf")
        .map(|t| t.lines().filter_map(|l| l.trim().strip_prefix("nameserver").map(|s| s.trim().to_string())).collect())
        .unwrap_or_default();
    for a in read_network_adapters() {
        let gw = a.gateways.first().cloned();
        net.interfaces.push(NetworkInterfaceConfig { name: a.name, ip_addresses: a.ip_addresses, gateway: gw, dns_servers: a.dns_servers, dhcp_enabled: a.dhcp_enabled, up: a.connected });
    }
    if let Some(gw) = &net.default_gateway {
        if let Some(out) = cmd("ping", &["-c", "1", "-W", "1", gw], 3) {
            net.gateway_reachable = Some(out.contains("1 received") || out.contains(" 1 packets received") || out.contains("1 packets transmitted, 1 received"));
        }
    }
    sys.network = net;

    // Hardware interfaces summary
    if let Some(out) = cmd("lspci", &[], 4) {
        sys.hardware_interfaces.push(format!("PCI devices: {}", out.lines().count()));
    }
    sys.hardware_interfaces.push(format!("USB devices: {}", list_dir("/sys/bus/usb/devices").iter().filter(|d| d.contains('-')).count()));
    sys.hardware_interfaces.push(format!("Sound cards: {}", list_dir("/proc/asound").iter().filter(|d| d.starts_with("card")).count()));
    sys.hardware_interfaces.push(format!("Thermal zones: {}", list_dir("/sys/class/thermal").iter().filter(|d| d.starts_with("thermal_zone")).count()));
    sys
}

fn kind_is_battery(dir: &Path) -> bool {
    rf(dir.join("type")).as_deref() == Some("Battery")
}

// ---------------------------------------------------------------------------
// Live sampling
// ---------------------------------------------------------------------------

pub fn sample_platform() -> PlatformSample {
    let mut sample = PlatformSample::default();
    let chips = hwmon_chips();
    let (cpu_temp, mut temps) = cpu_temperature_now(&chips);
    sample.cpu_temperature_c = cpu_temp.or(read_cpu_temp_from_zones(&chips));
    temps.retain(|t| t.value_c >= 0.0);
    sample.temperatures = temps;
    sample.cpu_power_watts = read_cpu_power_rapl();

    for chip in &chips {
        for (label, rpm) in read_hwmon_fans(chip) {
            sample.fans.push(FanReading { label, rpm });
        }
    }
    if let Some(f) = cpu_freqs().current_mhz {
        sample.clocks.push(ClockReading { label: "CPU".into(), mhz: f });
    }
    sample.gpu = nvidia_smi_sample().or_else(read_amdgpu_sample);
    if sample.gpu.is_none() {
        // Intel integrated graphics expose activity counters on some kernels.
        for card in list_dir("/sys/class/drm") {
            if card.starts_with("card") && !card.contains('-') {
                let dev = PathBuf::from("/sys/class/drm").join(&card);
                if let Some(busy) = rf_f64(dev.join("gt_busy_percent")).or_else(|| rf_f64(dev.join("device/gpu_busy_percent"))) {
                    sample.gpu = Some(GpuSample { name: "Intel GPU".into(), utilization_percent: Some(busy.clamp(0.0, 100.0) as f32), ..Default::default() });
                    break;
                }
            }
        }
    }
    if let Some(b) = read_battery() {
        sample.battery_percent = b.charge_percent;
        sample.battery_status = b.status;
        sample.battery_time_remaining_min = b.estimated_time_min;
        // Estimate power draw when discharging: energy_now / estimated hours is not reported by all drivers.
        let dir_guess = list_dir("/sys/class/power_supply").into_iter().find(|n| n.starts_with("BAT") || n == &b.name);
        if let Some(n) = dir_guess {
            let d = PathBuf::from("/sys/class/power_supply").join(n);
            sample.battery_power_watts = rf_f64(d.join("power_now")).map(|v| (v / 1_000_000.0) as f32);
        }
    }
    sample
}

fn read_cpu_temp_from_zones(_chips: &[HwmonChip]) -> Option<f32> {
    thermal_zones().into_iter().filter(|(k, _)| k.contains("x86_pkg") || k.contains("cpu") || k.contains("soc")).map(|(_, c)| c).reduce(f32::max)
}
