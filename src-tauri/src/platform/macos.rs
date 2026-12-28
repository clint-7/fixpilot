//! macOS diagnostic module (macOS 13 and newer, Intel and Apple silicon).
//! Uses sysctl, system_profiler, ioreg, pmset, vm_stat, networksetup and log show.
//! Everything runs as the normal user; no administrator rights are needed.

use super::{parse_first_number, BaseMetrics, PlatformSample};
use crate::model::*;
use crate::util::*;
use serde_json::Value;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub fn platform_name() -> &'static str {
    "macos"
}

fn cmd(program: &str, args: &[&str], timeout_secs: u64) -> Option<String> {
    run_cmd(program, args, Duration::from_secs(timeout_secs))
}

fn sysctl(key: &str) -> Option<String> {
    cmd("sysctl", &["-n", key], 3).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn sysctl_f(key: &str) -> Option<f64> {
    sysctl(key)?.parse::<f64>().ok()
}

fn sp_json(groups: &[&str], timeout_secs: u64) -> Option<Value> {
    let mut args = vec!["-json"];
    args.extend_from_slice(groups);
    let out = cmd("system_profiler", &args, timeout_secs)?;
    parse_json_output(&out)
}

fn arr<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[])
}

fn parse_size_bytes(text: &str) -> Option<u64> {
    let n = parse_first_number(text)?;
    let l = text.to_lowercase();
    let mult = if l.contains("tb") || l.contains("tib") {
        1024.0 * 1024.0 * 1024.0 * 1024.0
    } else if l.contains("gb") || l.contains("gib") {
        1024.0 * 1024.0 * 1024.0
    } else if l.contains("mb") || l.contains("mib") {
        1024.0 * 1024.0
    } else if l.contains("kb") || l.contains("kib") {
        1024.0
    } else {
        1.0
    };
    Some((n * mult) as u64)
}

/// Parse strings like "1920 x 1080 @ 60.00Hz (1920x1080)" or "2560 x 1440".
pub fn parse_resolution(text: &str) -> Option<(u32, u32, Option<f64>)> {
    let lower = text.to_lowercase();
    let head = lower.split('@').next()?.trim();
    let mut nums = head.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty());
    let w: u32 = nums.next()?.parse().ok()?;
    let h: u32 = nums.next()?.parse().ok()?;
    let hz = lower.split('@').nth(1).and_then(parse_first_number);
    if w < 320 || h < 200 {
        return None;
    }
    Some((w, h, hz))
}

// ---------------------------------------------------------------------------
// ioreg helpers
// ---------------------------------------------------------------------------

/// Find `"Key" = <number>` in ioreg text and return the number.
pub fn ioreg_number(text: &str, key: &str) -> Option<f64> {
    let needle = format!("\"{}\" = ", key);
    let mut rest = text;
    while let Some(pos) = rest.find(&needle) {
        let after = &rest[pos + needle.len()..];
        let token: String = after.chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
        if let Ok(n) = token.parse::<f64>() {
            return Some(n);
        }
        rest = &rest[pos + needle.len()..];
    }
    None
}

pub fn parse_battery_ioreg(text: &str) -> Option<BatteryInfo> {
    let design_mah = ioreg_number(text, "DesignCapacity")?;
    let full_mah = ioreg_number(text, "AppleRawMaxCapacity").or_else(|| ioreg_number(text, "MaxCapacity"));
    let nominal_mah = ioreg_number(text, "NominalChargeCapacity");
    let voltage_mv = ioreg_number(text, "DesignVoltage").or_else(|| ioreg_number(text, "Voltage")).unwrap_or(0.0);
    let cycles = ioreg_number(text, "CycleCount").map(|c| c as u32);
    // Convert mAh to mWh with the design voltage so values use the same unit as other platforms.
    let mv = if voltage_mv > 1000.0 { voltage_mv } else { 0.0 };
    let to_mwh = |mah: f64| if mv > 0.0 { mah * mv / 1000.0 } else { mah };
    let design = to_mwh(design_mah);
    let full = full_mah.map(to_mwh);
    let health = match (full, nominal_mah) {
        (Some(f), _) if design > 0.0 && f > 0.0 => Some((f / design * 100.0).min(100.0) as f32),
        (None, Some(n)) if design > 0.0 => Some((to_mwh(n) / design * 100.0).min(100.0) as f32),
        _ => None,
    };
    Some(BatteryInfo {
        name: "Internal battery".into(),
        charge_percent: None,
        status: None,
        design_capacity_mwh: Some(design),
        full_capacity_mwh: full,
        current_capacity_mwh: None,
        health_percent: health,
        cycle_count: cycles,
        voltage_mv: Some(voltage_mv),
        estimated_time_min: None,
    })
}

/// Parse `pmset -g batt`, for example: "… 85%; discharging; 4:12 remaining present: true".
pub fn parse_pmset_batt(text: &str) -> (Option<f32>, Option<String>, Option<u32>) {
    // The first line is the power source title ("Now drawing from 'Battery Power'");
    // the battery line is the one that has a percentage.
    let line = text.lines().find(|l| l.contains('%'));
    let Some(line) = line else { return (None, None, None) };
    let pct = line.split('%').next().and_then(|p| p.rsplit(|c: char| !c.is_ascii_digit()).find(|s| !s.is_empty())).and_then(|s| s.parse::<f32>().ok());
    let parts: Vec<&str> = line.split(';').map(|s| s.trim()).collect();
    let status = parts.get(1).map(|s| s.to_string());
    let time = parts.get(2).and_then(|s| {
        let mut it = s.split(':');
        let h: u32 = leading_number(it.next()?)?;
        let m: u32 = leading_number(it.next()?)?;
        if h == 0 && m == 0 {
            None
        } else {
            Some(h * 60 + m)
        }
    });
    (pct, status, time)
}

/// Parse the leading digits of a field, so "12 remaining present: true" gives 12.
fn leading_number(s: &str) -> Option<u32> {
    let digits: String = s.trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// Parse `pmset -g therm` for thermal or CPU speed limits below 100.
/// CPU_Available_CPUs is a CPU count, not a limit, so it is ignored.
pub fn parse_pmset_therm(text: &str) -> Option<u32> {
    let mut limit: Option<u32> = None;
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let key = k.trim().to_lowercase();
        if key.contains("cpu_speed_limit") || key.contains("cpu_scheduler_limit") {
            if let Ok(n) = v.trim().parse::<u32>() {
                limit = Some(limit.map_or(n, |l| l.min(n)));
            }
        }
    }
    limit.filter(|l| *l < 100)
}

#[derive(Clone)]
struct GpuStat {
    utilization: Option<f32>,
    memory_used: Option<u64>,
}

fn ioreg_gpu_stat() -> Option<GpuStat> {
    let text = cmd("ioreg", &["-r", "-d", "1", "-c", "IOAccelerator", "-w0"], 4)?;
    let util = ioreg_number(&text, "Device Utilization %").or_else(|| ioreg_number(&text, "GPU Core Utilization"));
    // On Apple silicon "In use system memory" is in bytes. On Intel it may be a page count.
    let mem = ioreg_number(&text, "In use system memory").map(|v| v as u64);
    if util.is_none() && mem.is_none() {
        return None;
    }
    Some(GpuStat { utilization: util.map(|u| u.clamp(0.0, 100.0) as f32), memory_used: mem })
}

static GPU_CACHE: Mutex<Option<(Instant, Option<GpuStat>)>> = Mutex::new(None);

fn gpu_stat_cached() -> Option<GpuStat> {
    if let Ok(guard) = GPU_CACHE.lock() {
        if let Some((at, stat)) = guard.as_ref() {
            if at.elapsed() < Duration::from_secs(2) {
                return stat.clone();
            }
        }
    }
    let fresh = ioreg_gpu_stat();
    if let Ok(mut guard) = GPU_CACHE.lock() {
        *guard = Some((Instant::now(), fresh.clone()));
    }
    fresh
}

// ---------------------------------------------------------------------------
// Hardware collection
// ---------------------------------------------------------------------------

const HARDWARE_KEYS: &[&str] = &[
    "machdep.cpu.brand_string",
    "hw.model",
    "hw.memsize",
    "kern.osproductversion",
    "kern.osversion",
];

fn sysctl_many(keys: &[&str]) -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    for k in keys {
        if let Some(v) = sysctl(k) {
            map.insert((*k).to_string(), v);
        }
    }
    map
}

/// Parse `vm_stat` output into (available_bytes, swap) using the given page size.
pub fn parse_vm_stat(text: &str, page_size: u64) -> Option<u64> {
    let mut free = 0u64;
    let mut inactive = 0u64;
    let mut speculative = 0u64;
    let mut purgeable = 0u64;
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let n = v.trim().trim_end_matches('.').parse::<u64>().ok();
        match k.trim() {
            "Pages free" => free = n.unwrap_or(0),
            "Pages inactive" => inactive = n.unwrap_or(0),
            "Pages speculative" => speculative = n.unwrap_or(0),
            "Pages purgeable" => purgeable = n.unwrap_or(0),
            _ => {}
        }
    }
    let total = free + inactive + speculative + purgeable;
    if total == 0 {
        None
    } else {
        Some(total * page_size)
    }
}

fn vm_page_size() -> u64 {
    sysctl_f("hw.pagesize").map(|v| v as u64).filter(|v| *v >= 4096).unwrap_or(16384)
}

fn parse_swapusage(text: &str) -> Option<(u64, u64)> {
    // "total = 2048.00M  used = 1024.00M  free = 1024.00M  (encrypted)"
    let num_mb = |key: &str| -> Option<f64> {
        let idx = text.find(key)?;
        let rest = &text[idx + key.len()..];
        let n = parse_first_number(rest)?;
        Some(if rest.to_uppercase().starts_with("GB") || rest[..rest.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(0)].to_uppercase().contains("GB") { n * 1024.0 } else { n })
    };
    let total = num_mb("total = ")?;
    let used = num_mb("used = ").unwrap_or(0.0);
    Some(((total * 1_048_576.0) as u64, (used * 1_048_576.0) as u64))
}

pub fn collect_hardware(base: &BaseMetrics) -> HardwareInfo {
    let mut gaps = vec![];
    let mut hw = HardwareInfo { platform: platform_name().into(), collected_at: unix_now(), ..Default::default() };
    let s = sysctl_many(HARDWARE_KEYS);
    let sp = sp_json(&["SPHardwareDataType", "SPDisplaysDataType", "SPMemoryDataType", "SPStorageDataType", "SPAudioDataType", "SPUSBDataType", "SPPowerDataType"], 35);

    // ---- CPU ----
    let hwtype = sp.as_ref().and_then(|v| arr(v, "SPHardwareDataType").first());
    let chip = hwtype.and_then(|h| get_str(h, "chip_type"));
    let brand = s.get("machdep.cpu.brand_string").cloned();
    let is_apple = chip.as_deref().map(|c| c.to_lowercase().contains("apple")).unwrap_or(false);
    hw.cpu.model = brand.clone().or_else(|| chip.clone()).or_else(|| s.get("hw.model").cloned());
    hw.cpu.manufacturer = Some(if is_apple { "Apple".into() } else if brand.as_deref().map(|b| b.contains("Intel")).unwrap_or(false) { "Intel".into() } else { "Unknown".into() });
    hw.cpu.architecture = Some(std::env::consts::ARCH.to_string());
    hw.cpu.logical_cores = sysctl_f("hw.logicalcpu").map(|v| v as u32).or(base.logical_cores);
    hw.cpu.physical_cores = sysctl_f("hw.physicalcpu").map(|v| v as u32).or(base.physical_cores);
    hw.cpu.current_frequency_mhz = base.cpu_frequency_mhz;
    hw.cpu.max_frequency_mhz = sysctl_f("hw.cpufrequency_max").map(|v| v / 1_000_000.0);
    hw.cpu.base_frequency_mhz = sysctl_f("hw.cpufrequency").map(|v| v / 1_000_000.0);
    hw.cpu.utilization_percent = base.cpu_utilization_percent;
    gaps.push("CPU temperature, fan speed and CPU power are not available to normal user programs on macOS. Apple silicon does not provide these sensors without administrator tools.".into());
    gaps.push("GPU temperature, clocks and power are not exposed by macOS to normal user programs.".into());

    // ---- Motherboard / firmware ----
    let model_id = s.get("hw.model").cloned();
    let machine_name = hwtype.and_then(|h| get_str(h, "machine_name"));
    let machine_model = hwtype.and_then(|h| get_str(h, "machine_model"));
    let fw = cmd("system_profiler", &["SPiBridgeDataType"], 8).and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("Firmware Version:").map(|s| s.trim().to_string())));
    let os_loader = hwtype.and_then(|h| get_str(h, "os_loader_version"));
    hw.motherboard = MotherboardInfo {
        manufacturer: Some(if model_id.as_deref().map(|m| m.starts_with("Mac")).unwrap_or(false) { "Apple Inc.".into() } else { "Unknown".into() }),
        model: machine_model.clone().or_else(|| model_id.clone()).or_else(|| machine_name.clone()),
        version: chip.clone(),
        bios_vendor: Some("Apple Inc.".into()),
        bios_version: fw.or(os_loader),
        bios_date: None,
        firmware_mode: Some("Apple firmware (EFI)".into()),
        system_manufacturer: Some("Apple Inc.".into()),
        system_model: machine_name.or(machine_model),
        uuid: hwtype.and_then(|h| get_str(h, "platform_UUID")),
    };
    if hw.motherboard.bios_version.is_none() {
        gaps.push("Firmware version is not exposed on this Mac.".into());
    }

    // ---- Memory ----
    let vm = cmd("vm_stat", &[], 3).map(|t| parse_vm_stat(&t, vm_page_size())).unwrap_or(None);
    let total = base.memory_total_bytes;
    let available = vm.unwrap_or(base.memory_available_bytes).min(total);
    let used = total.saturating_sub(available);
    let swap = sysctl("vm.swapusage").and_then(|t| parse_swapusage(&t));
    hw.memory = MemoryHardware {
        total_bytes: total,
        used_bytes: if vm.is_some() { used } else { base.memory_used_bytes },
        available_bytes: if vm.is_some() { available } else { base.memory_available_bytes },
        utilization_percent: if total > 0 { (used as f64 / total as f64 * 100.0) as f32 } else { base.memory_utilization_percent },
        swap_total_bytes: swap.map(|s| s.0).unwrap_or(base.swap_total_bytes),
        swap_used_bytes: swap.map(|s| s.1).unwrap_or(base.swap_used_bytes),
        ..Default::default()
    };
    if let Some(items) = sp.as_ref().and_then(|v| v.get("SPMemoryDataType")).and_then(|x| x.as_array()).and_then(|a| a.first()).and_then(|x| get_string_list_like(x, "items")) {
        let _ = items;
    }
    let mut modules: Vec<MemoryModule> = vec![];
    if let Some(mem) = sp.as_ref().and_then(|v| v.get("SPMemoryDataType")).and_then(|x| x.as_array()).and_then(|a| a.first()) {
        let items = mem.get("items").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        for it in items {
            let size_text = get_str(&it, "size").or_else(|| get_str(&it, "spmemory_size"));
            let cap = size_text.and_then(|t| parse_size_bytes(&t));
            let name = get_str(&it, "_name");
            // Apple silicon reports each memory channel as one item; skip entries without a size.
            let cap = match cap {
                Some(c) if c > 0 => c,
                _ => continue,
            };
            modules.push(MemoryModule {
                slot: name.clone().filter(|n| !n.contains("Empty")),
                manufacturer: get_str(&it, "spmemory_manufacturer").or_else(|| Some("Apple".into())),
                part_number: get_str(&it, "spmemory_part_number"),
                capacity_bytes: Some(cap),
                speed_mhz: get_str(&it, "spmemory_speed").and_then(|t| parse_first_number(&t)).map(|n| n as u32),
                configured_speed_mhz: None,
                memory_type: get_str(&it, "spmemory_type").or_else(|| Some(if is_apple { "Unified memory".into() } else { "Unknown".into() })),
                form_factor: get_str(&it, "spmemory_form_factor"),
            });
        }
    }
    if modules.is_empty() && is_apple {
        // Apple silicon uses unified memory without removable modules.
        hw.memory.memory_type = Some("Unified memory".into());
        hw.memory.channel_configuration = Some("Integrated unified memory (not removable modules)".into());
    } else if modules.is_empty() {
        gaps.push("Memory module details are not exposed by system_profiler on this Mac.".into());
    }
    if let Some(m) = modules.first() {
        hw.memory.memory_type = m.memory_type.clone();
    }
    hw.memory.speed_mhz = modules.iter().filter_map(|m| m.speed_mhz).min();
    if modules.len() >= 2 {
        let same = modules.iter().map(|m| m.capacity_bytes.unwrap_or(0)).collect::<std::collections::BTreeSet<_>>().len() == 1;
        hw.memory.channel_configuration = Some(if same {
            format!("{} matched modules or memory channels reported by system_profiler", modules.len())
        } else {
            format!("{} modules with different capacities reported by system_profiler", modules.len())
        });
    }
    hw.memory.modules = modules;

    // ---- GPU and displays ----
    if let Some(list) = sp.as_ref().and_then(|v| v.get("SPDisplaysDataType")).and_then(|x| x.as_array()) {
        for d in list {
            let model = get_str(d, "sppci_model").or_else(|| get_str(d, "_name")).unwrap_or_else(|| "Graphics".into());
            let vendor_raw = get_str(d, "spdisplays_vendor").unwrap_or_default();
            let vendor = if vendor_raw.to_lowercase().contains("apple") || model.to_lowercase().contains("apple") {
                "Apple"
            } else if vendor_raw.to_lowercase().contains("amd") || vendor_raw.to_lowercase().contains("ati") {
                "AMD"
            } else if vendor_raw.to_lowercase().contains("intel") {
                "Intel"
            } else if vendor_raw.to_lowercase().contains("nvidia") {
                "NVIDIA"
            } else {
                "Unknown"
            };
            let vram = get_str(d, "spdisplays_vram").and_then(|t| parse_size_bytes(&t));
            let shared = get_str(d, "spdisplays_vram_shared").and_then(|t| parse_size_bytes(&t));
            let kind = if shared.is_some() || is_apple {
                "Integrated"
            } else if vram.is_some() {
                "Dedicated"
            } else {
                "Unknown"
            };
            let stat = if hw.gpus.is_empty() { gpu_stat_cached() } else { None };
            hw.gpus.push(GpuInfo {
                manufacturer: Some(vendor.into()),
                model: Some(model.clone()),
                kind: Some(kind.into()),
                dedicated_memory_bytes: if kind == "Integrated" { None } else { vram },
                shared_memory_bytes: shared.or(if is_apple { Some(total) } else { None }),
                utilization_percent: stat.as_ref().and_then(|s| s.utilization),
                temperature_c: None,
                core_clock_mhz: None,
                memory_clock_mhz: None,
                driver_version: Some("Bundled with macOS (system graphics driver)".into()),
                driver_date: s.get("kern.osproductversion").cloned(),
                power_watts: None,
            });
            let ndrvs = d.get("spdisplays_ndrvs").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let mut added = false;
            for n in &ndrvs {
                let res_text = get_str(n, "_spdisplays_resolution").or_else(|| get_str(n, "spdisplays_resolution")).or_else(|| get_str(d, "spdisplays_resolution"));
                let (w, h, hz) = res_text.as_deref().and_then(parse_resolution).map(|(w, h, hz)| (Some(w), Some(h), hz)).unwrap_or((None, None, None));
                hw.displays.push(DisplayInfo {
                    name: get_str(n, "_name").or_else(|| get_str(n, "spdisplays_display_product_name")).unwrap_or_else(|| format!("Display {}", hw.displays.len() + 1)),
                    manufacturer: get_str(n, "spdisplays_display_vendor"),
                    year: get_str(n, "spdisplays_display_year").and_then(|y| y.parse().ok()),
                    width: w,
                    height: h,
                    refresh_rate_hz: hz,
                });
                added = true;
            }
            if !added {
                let res_text = get_str(d, "spdisplays_resolution");
                let (w, h, hz) = res_text.as_deref().and_then(parse_resolution).map(|(w, h, hz)| (Some(w), Some(h), hz)).unwrap_or((None, None, None));
                if w.is_some() {
                    hw.displays.push(DisplayInfo { name: format!("Built-in display ({})", model), manufacturer: Some(vendor.into()), year: None, width: w, height: h, refresh_rate_hz: hz });
                }
            }
        }
    }
    if hw.gpus.is_empty() {
        gaps.push("Graphics adapter details were not returned by system_profiler.".into());
    }

    // ---- Storage ----
    if let Some(list) = sp.as_ref().and_then(|v| v.get("SPStorageDataType")).and_then(|x| x.as_array()) {
        for st in list {
            let pdrive = st.get("physical_drive");
            let bsd = get_str(st, "bsd_name").or_else(|| pdrive.and_then(|p| get_str(p, "bsd_name"))).unwrap_or_else(|| "disk".into());
            let size = get_u64(st, "size_in_bytes").or_else(|| get_str(st, "size_in_bytes").and_then(|t| parse_first_number(&t).map(|n| n as u64)));
            let media_name = pdrive.and_then(|p| get_str(p, "media_name")).or_else(|| pdrive.and_then(|p| get_str(p, "device_name")));
            let protocol = pdrive.and_then(|p| get_str(p, "protocol"));
            let is_internal = pdrive.and_then(|p| get_str(p, "is_internal_disk")).map(|v| v.eq_ignore_ascii_case("yes"));
            let mut details = vec![];
            let mut warnings = vec![];
            let mut smart_status = None;
            let mut kind: Option<String> = None;
            let mut interface = protocol.clone();
            // diskutil info gives SMART status and the solid-state flag.
            if let Some(info) = cmd("diskutil", &["info", &bsd], 5) {
                for line in info.lines() {
                    let Some((k, v)) = line.split_once(':') else { continue };
                    let k = k.trim();
                    let v = v.trim();
                    match k {
                        "SMART Status" => smart_status = Some(v.to_string()),
                        "Solid State" => kind = Some(if v.eq_ignore_ascii_case("yes") { "SSD".to_string() } else { "HDD".to_string() }),
                        "Protocol" => interface = Some(v.to_string()),
                        "Device / Media Name" if media_name.is_none() => details.push(format!("Media: {}", v)),
                        _ => {}
                    }
                }
            }
            if let Some(sm) = &smart_status {
                if sm.to_lowercase().contains("failing") || sm.to_lowercase().contains("fail") {
                    warnings.push("diskutil reports SMART status: Failing".into());
                }
            }
            // system_profiler marks Apple's internal SSDs as "Solid State: Yes" in some versions.
            if kind.is_none() {
                kind = get_str(st, "solid_state").map(|v| if v.eq_ignore_ascii_case("yes") { "SSD".to_string() } else { "HDD".to_string() });
            }
            let vol_size = get_u64(st, "size_in_bytes");
            let cap = size.or(vol_size);
            hw.storage.push(StorageDevice {
                name: bsd.clone(),
                manufacturer: None,
                model: media_name.or_else(|| get_str(st, "_name")),
                kind: kind.map(|k| k.to_string()).or_else(|| Some("Unknown".into())),
                interface,
                capacity_bytes: cap,
                free_bytes: get_u64(st, "free_space_in_bytes"),
                file_system: get_str(st, "file_system"),
                mount_point: get_str(st, "mount_point"),
                firmware: None,
                smart_status: smart_status.clone(),
                temperature_c: None,
                health_percent: None,
                power_on_hours: None,
                read_errors: None,
                write_errors: None,
                media_errors: None,
                percentage_used: None,
                prediction_failure: smart_status.as_deref().map(|s| s.to_lowercase().contains("fail")),
                is_removable: is_internal.map(|i| !i),
                details,
                warnings,
            });
        }
    }
    if hw.storage.is_empty() {
        gaps.push("Storage details were not returned by system_profiler.".into());
    } else {
        gaps.push("NVMe health counters and drive temperature are not exposed to normal user programs on macOS. smartctl (smartmontools) can show more on some Macs.".into());
    }

    // ---- Audio ----
    if let Some(list) = sp.as_ref().and_then(|v| v.get("SPAudioDataType")).and_then(|x| x.as_array()) {
        for a in list {
            let name = get_str(a, "_name").unwrap_or_else(|| "Audio device".into());
            let manufacturer = get_str(a, "coreaudio_device_manufacturer").or_else(|| get_str(a, "coreaudio_default_audio_output_device")).or(None);
            hw.audio_devices.push(SimpleDevice { name, manufacturer, status: None, detail: Some("CoreAudio device".into()) });
            for it in a.get("_items").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
                if let Some(n) = get_str(&it, "_name") {
                    hw.audio_devices.push(SimpleDevice { name: n, manufacturer: get_str(&it, "coreaudio_device_manufacturer"), status: get_str(&it, "coreaudio_device_transport"), detail: get_str(&it, "coreaudio_device_output_source").or_else(|| get_str(&it, "coreaudio_device_input_source")) });
                }
            }
            if hw.audio_devices.len() >= 30 {
                break;
            }
        }
    }

    // ---- Network ----
    hw.network_adapters = mac_network_adapters();

    // ---- Battery ----
    let mut battery = cmd("ioreg", &["-r", "-c", "AppleSmartBattery", "-w0"], 5).and_then(|t| parse_battery_ioreg(&t));
    let (pct, status, time) = cmd("pmset", &["-g", "batt"], 3).map(|t| parse_pmset_batt(&t)).unwrap_or((None, None, None));
    if let Some(b) = battery.as_mut() {
        b.charge_percent = pct;
        b.status = status;
        b.estimated_time_min = time;
        if b.charge_percent.is_none() {
            b.charge_percent = sysctl_f("AppleSmartBattery.CurrentCapacity").map(|v| v as f32);
        }
    } else if pct.is_some() {
        battery = Some(BatteryInfo { name: "Internal battery".into(), charge_percent: pct, status, estimated_time_min: time, ..Default::default() });
    }
    if let Some(pw) = sp.as_ref().and_then(|v| v.get("SPPowerDataType")).and_then(|x| x.as_array()) {
        for item in pw {
            if let Some(info) = item.get("sppower_battery_health_info") {
                if let Some(b) = battery.as_mut() {
                    if b.health_percent.is_none() {
                        b.health_percent = get_str(info, "sppower_battery_health").and_then(|h| {
                            // "Good" does not give a number. Only use it to flag service recommendations.
                            if h.to_lowercase().contains("service") || h.to_lowercase().contains("replace") {
                                Some(79.0)
                            } else {
                                None
                            }
                        });
                    }
                    if b.cycle_count.is_none() {
                        b.cycle_count = get_u64(info, "sppower_battery_cycle_count").map(|c| c as u32);
                    }
                }
            }
        }
    }
    hw.battery = battery;
    if hw.battery.is_none() {
        gaps.push("No battery was found (expected on desktop Macs such as Mac mini, iMac, Mac Studio and Mac Pro).".into());
    }

    // ---- Connected USB devices ----
    let mut usb_count = 0;
    if let Some(list) = sp.as_ref().and_then(|v| v.get("SPUSBDataType")).and_then(|x| x.as_array()) {
        collect_usb(list, &mut hw.connected_devices, &mut usb_count, 0);
        if usb_count == 0 {
            gaps.push("No USB devices were reported by system_profiler.".into());
        }
    }
    hw.data_gaps = gaps;
    hw
}

fn get_string_list_like(_v: &Value, _key: &str) -> Option<Vec<String>> {
    None
}

fn collect_usb(items: &[Value], out: &mut Vec<SimpleDevice>, count: &mut usize, depth: usize) {
    if depth > 3 || out.len() >= 30 {
        return;
    }
    for it in items {
        if let Some(name) = get_str(it, "_name") {
            *count += 1;
            if out.len() < 30 {
                out.push(SimpleDevice {
                    name,
                    manufacturer: get_str(it, "manufacturer"),
                    status: Some("Connected".into()),
                    detail: get_str(it, "USB_Device_Type").or_else(|| get_str(it, "bcd_device")),
                });
            }
        }
        if let Some(kids) = it.get("_items").and_then(|x| x.as_array()) {
            collect_usb(kids, out, count, depth + 1);
        }
    }
}

fn mac_network_adapters() -> Vec<NetworkAdapter> {
    let mut out: Vec<NetworkAdapter> = vec![];
    // networksetup lists hardware ports and their BSD device names.
    let mut port_by_device: std::collections::BTreeMap<String, (String, String)> = std::collections::BTreeMap::new();
    if let Some(text) = cmd("networksetup", &["-listallhardwareports"], 4) {
        let mut lines = text.lines();
        let mut port: Option<String> = None;
        let mut device: Option<String> = None;
        let mut mac: Option<String> = None;
        let mut flush = |port: &mut Option<String>, device: &mut Option<String>, mac: &mut Option<String>| {
            if let (Some(p), Some(d)) = (port.take(), device.take()) {
                port_by_device.insert(d.clone(), (p, mac.take().unwrap_or_default()));
            }
            *mac = None;
        };
        for line in lines.by_ref() {
            if let Some(v) = line.strip_prefix("Hardware Port:") {
                flush(&mut port, &mut device, &mut mac);
                port = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("Device:") {
                device = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("Ethernet Address:") {
                mac = Some(v.trim().to_string());
            }
        }
        flush(&mut port, &mut device, &mut mac);
    }
    // Default routes per interface: netstat -rn -f inet
    let mut gateways: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    if let Some(text) = cmd("netstat", &["-rn", "-f", "inet"], 4) {
        for line in text.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 4 && p[0] == "default" && p[1].starts_with(|c: char| c.is_ascii_digit()) {
                gateways.entry(p[3].to_string()).or_insert_with(|| p[1].to_string());
            }
        }
    }
    let dns: Vec<String> = cmd("scutil", &["--dns"], 4)
        .map(|t| t.lines().filter_map(|l| l.trim().strip_prefix("nameserver[")).filter_map(|l| l.split_once(':').map(|(_, v)| v.trim().to_string())).collect())
        .unwrap_or_default();
    for (dev, (port, mac)) in &port_by_device {
        let ip = cmd("ipconfig", &["getifaddr", dev], 2).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let lower = port.to_lowercase();
        let kind = if lower.contains("wi-fi") || lower.contains("airport") {
            "Wireless"
        } else if lower.contains("ethernet") || lower.contains("lan") || lower.contains("thunderbolt") {
            "Ethernet"
        } else {
            "Other"
        };
        out.push(NetworkAdapter {
            name: dev.clone(),
            manufacturer: None,
            mac_address: Some(mac.clone()).filter(|m| !m.is_empty() && m != "none"),
            speed_bps: None,
            adapter_type: Some(kind.into()),
            ip_addresses: ip.iter().cloned().collect(),
            gateways: gateways.get(dev).cloned().into_iter().collect(),
            dns_servers: if ip.is_some() { dns.clone() } else { vec![] },
            dhcp_enabled: None,
            connected: Some(ip.is_some()),
        });
    }
    // Include other BSD interfaces that have an address (for example VPN tunnels).
    if let Some(text) = cmd("ifconfig", &["-l"], 4) {
        for dev in text.split_whitespace() {
            if port_by_device.contains_key(dev) {
                continue;
            }
            if let Some(ip) = cmd("ipconfig", &["getifaddr", dev], 2).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                out.push(NetworkAdapter {
                    name: dev.to_string(),
                    manufacturer: None,
                    mac_address: None,
                    speed_bps: None,
                    adapter_type: Some("Virtual or tunnel".into()),
                    ip_addresses: vec![ip],
                    gateways: gateways.get(dev).cloned().into_iter().collect(),
                    dns_servers: vec![],
                    dhcp_enabled: None,
                    connected: Some(true),
                });
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// System intelligence
// ---------------------------------------------------------------------------

fn parse_sw_vers(text: &str) -> (Option<String>, Option<String>, Option<String>) {
    let mut name = None;
    let mut version = None;
    let mut build = None;
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        match k.trim() {
            "ProductName" => name = Some(v.trim().to_string()),
            "ProductVersion" => version = Some(v.trim().to_string()),
            "BuildVersion" => build = Some(v.trim().to_string()),
            _ => {}
        }
    }
    (name, version, build)
}

fn parse_launchctl_list(text: &str) -> Vec<ServiceInfo> {
    let mut out = vec![];
    for line in text.lines().skip(1) {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.len() >= 3 {
            let label = p[2].to_string();
            // Only show user agents and system daemons with a status; skip Apple internal background items.
            if label.starts_with("com.apple.") {
                continue;
            }
            let pid = p[0];
            let status = if pid != "-" { "running" } else { "loaded, not running" };
            out.push(ServiceInfo { name: label, display_name: None, status: Some(status.into()), start_mode: Some("launchd".into()) });
        }
    }
    out
}

fn parse_log_show(text: &str) -> Vec<SystemError> {
    let mut out = vec![];
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("Timestamp") || trimmed.starts_with("Filtering") || trimmed.starts_with("Skipping") {
            continue;
        }
        let mut parts = trimmed.splitn(4, char::is_whitespace);
        let date = parts.next().unwrap_or("");
        let time = parts.next().unwrap_or("");
        let _tz = parts.next();
        let rest = parts.next().unwrap_or(trimmed);
        if date.len() < 8 || !date.contains('-') {
            continue;
        }
        let ts = format!("{}T{}", date, time);
        // rest often looks like "Error  0x...  process[pid] message"
        let lower = rest.to_lowercase();
        let source = rest
            .split(|c: char| c.is_whitespace())
            .find(|w| w.contains('[') && w.contains(']'))
            .map(|w| w.split('[').next().unwrap_or(w).to_string())
            .unwrap_or_else(|| "system log".into());
        out.push(SystemError {
            timestamp: ts,
            source,
            severity: if lower.starts_with("fault") || lower.starts_with("critical") { "critical".into() } else { "error".into() },
            event_id: None,
            message: rest.chars().take(240).collect(),
        });
        if out.len() >= 80 {
            break;
        }
    }
    out
}

pub fn collect_system(mut os: OsInfo, processes: Vec<ProcessInfo>) -> SystemInfo {
    let mut sys = SystemInfo { processes, collected_at: unix_now(), ..Default::default() };
    let sw = cmd("sw_vers", &[], 3).unwrap_or_default();
    let (name, version, build) = parse_sw_vers(&sw);
    os.name = name.map(|n| match (&version, &build) {
        (Some(v), Some(b)) => format!("{} {} (build {})", n, v, b),
        _ => n,
    });
    os.version = version;
    if let Some(k) = sysctl("kern.osversion").or_else(|| cmd("uname", &["-r"], 3)) {
        os.kernel_version = Some(format!("Darwin {}", k.trim()));
    }
    if os.install_date.is_none() {
        // The creation time of /private/var/db/.AppleSetupDone marks the end of initial setup.
        if let Ok(meta) = std::fs::metadata("/private/var/db/.AppleSetupDone") {
            if let Ok(t) = meta.created() {
                if let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) {
                    if let Some(dt) = chrono::DateTime::from_timestamp(d.as_secs() as i64, 0) {
                        os.install_date = Some(format!("{} (approximate, from first setup)", dt.format("%Y-%m-%d")));
                    }
                }
            }
        }
    }
    if os.boot_time.is_none() {
        let bt = chrono::Local::now() - chrono::Duration::seconds(os.uptime_seconds as i64);
        os.boot_time = Some(bt.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
    }
    sys.os = os;

    // Drivers: system extensions and loaded kernel extensions. macOS bundles most drivers with the OS.
    let mut drivers_total = 0usize;
    if let Some(out) = cmd("systemextensionsctl", &["list"], 5) {
        for line in out.lines() {
            let t = line.trim();
            if t.starts_with('*') || t.contains("com.") {
                drivers_total += 1;
                if sys.drivers.len() < 60 {
                    let p: Vec<&str> = t.split_whitespace().collect();
                    let name = p.iter().find(|w| w.contains('.')).copied().unwrap_or(t).to_string();
                    sys.drivers.push(DriverInfo { name, version: None, provider: Some("macOS system extension".into()), date: Some(t.chars().take(80).collect()) });
                }
            }
        }
    }
    if let Some(out) = cmd("kmutil", &["showloaded", "--no-header"], 5) {
        for line in out.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 6 {
                drivers_total += 1;
                if sys.drivers.len() < 80 {
                    sys.drivers.push(DriverInfo { name: p[5].to_string(), version: p.get(1).map(|s| s.to_string()), provider: Some("macOS kernel extension".into()), date: p.get(3).map(|s| s.to_string()) });
                }
            }
        }
    }
    sys.drivers_total = drivers_total;
    if drivers_total == 0 {
        sys.data_gaps.push("The list of third-party drivers was empty or not readable. macOS includes most drivers in the operating system itself.".into());
    }

    // Startup applications: login items plus LaunchAgents.
    let mut startup: Vec<StartupApp> = vec![];
    if let Some(out) = cmd("osascript", &["-e", "tell application \"System Events\" to get the name of every login item"], 4) {
        for item in out.split(',') {
            let n = item.trim().trim_end_matches('"').trim_start_matches('"').trim();
            if !n.is_empty() && n != "missing value" {
                startup.push(StartupApp { name: n.to_string(), command: None, location: Some("Login items".into()), enabled: Some(true) });
            }
        }
    }
    let mut launch_dirs: Vec<std::path::PathBuf> = vec![
        std::path::PathBuf::from("/Library/LaunchAgents"),
        std::path::PathBuf::from("/Library/LaunchDaemons"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        launch_dirs.push(std::path::PathBuf::from(home).join("Library/LaunchAgents"));
    }
    for dir in launch_dirs {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut names: Vec<String> = rd.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.ends_with(".plist")).collect();
            names.sort();
            for f in names.into_iter().take(40) {
                startup.push(StartupApp { name: f.trim_end_matches(".plist").to_string(), command: None, location: Some(dir.to_string_lossy().to_string()), enabled: None });
            }
        }
    }
    sys.startup_apps = startup;

    // Background services from launchd (third-party only).
    if let Some(out) = cmd("launchctl", &["list"], 4) {
        sys.services = parse_launchctl_list(&out);
        sys.services.truncate(150);
    }

    // Recent system log errors (last 30 minutes). This can need extra permissions; failure is not fatal.
    match cmd("log", &["show", "--last", "30m", "--style", "compact", "--predicate", "messageType == error OR messageType == fault"], 12) {
        Some(out) => {
            let errs = parse_log_show(&out);
            if errs.is_empty() {
                sys.data_gaps.push("No errors were found in the unified log in the last 30 minutes, or the log did not include readable entries.".into());
            }
            sys.system_errors = errs;
        }
        None => sys.data_gaps.push("Unified log errors could not be read. The log command may be restricted in this session.".into()),
    }

    // Power configuration.
    let mut notes = vec![];
    if let Some(therm) = cmd("pmset", &["-g", "therm"], 3) {
        if let Some(limit) = parse_pmset_therm(&therm) {
            sys.power.notes.push(format!("Thermal or CPU speed limit is active: {}% (lower than 100% means the system is limiting performance to stay cool or save power).", limit));
        } else {
            notes.push("No thermal or CPU speed limit is active (pmset -g therm).".into());
        }
    }
    if let Some(p) = cmd("pmset", &["-g", "custom"], 3) {
        let active = p.lines().find(|l| l.trim_start().starts_with("Active Profiles") || l.to_lowercase().contains("active profile")).map(|l| l.trim().to_string());
        sys.power.active_scheme = active;
    }
    sys.power.notes.extend(notes);
    if sys.power.active_scheme.is_none() {
        sys.power.active_scheme = Some("macOS automatic power management".into());
    }

    // Network configuration.
    let mut net = NetworkConfig::default();
    let adapters = mac_network_adapters();
    let mut gw = None;
    if let Some(out) = cmd("route", &["-n", "get", "default"], 3) {
        for line in out.lines() {
            if let Some((k, v)) = line.split_once(':') {
                if k.trim() == "gateway" {
                    gw = Some(v.trim().to_string());
                }
            }
        }
    }
    net.default_gateway = gw;
    net.dns_servers = cmd("scutil", &["--dns"], 4)
        .map(|t| t.lines().filter_map(|l| l.trim().strip_prefix("nameserver[")).filter_map(|l| l.split_once(':').map(|(_, v)| v.trim().to_string())).collect())
        .unwrap_or_default();
    if let Some(g) = &net.default_gateway {
        net.gateway_reachable = cmd("ping", &["-c", "1", "-W", "1000", g], 3).map(|o| o.contains("1 packets received") || o.contains(" 1 received"));
    }
    for a in adapters {
        net.interfaces.push(NetworkInterfaceConfig { name: a.name, ip_addresses: a.ip_addresses, gateway: a.gateways.first().cloned(), dns_servers: a.dns_servers, dhcp_enabled: a.dhcp_enabled, up: a.connected });
    }
    sys.network = net;

    // Hardware interfaces summary from system_profiler.
    if let Some(sp) = sp_json(&["SPUSBDataType", "SPThunderboltDataType"], 15) {
        let mut usb = 0usize;
        let mut dummy = vec![];
        collect_usb(arr(&sp, "SPUSBDataType"), &mut dummy, &mut usb, 0);
        sys.hardware_interfaces.push(format!("USB devices: {}", usb));
        sys.hardware_interfaces.push(format!("Thunderbolt buses: {}", arr(&sp, "SPThunderboltDataType").len()));
    }
    sys
}

// ---------------------------------------------------------------------------
// Live sampling
// ---------------------------------------------------------------------------

pub fn sample_platform() -> PlatformSample {
    let mut sample = PlatformSample::default();
    let (pct, status, time) = cmd("pmset", &["-g", "batt"], 3).map(|t| parse_pmset_batt(&t)).unwrap_or((None, None, None));
    sample.battery_percent = pct;
    sample.battery_status = status;
    sample.battery_time_remaining_min = time;
    // Battery power draw: ioreg reports "InstantAmperage" (mA) and "AppleRawCurrentCapacity"/"Voltage" (mV).
    if let Some(io) = cmd("ioreg", &["-r", "-c", "AppleSmartBattery", "-w0"], 4) {
        if let (Some(ma), Some(mv)) = (ioreg_number(&io, "InstantAmperage"), ioreg_number(&io, "Voltage")) {
            let watts = (ma * mv) / 1_000_000.0;
            if watts.is_finite() && watts >= 0.0 && watts < 500.0 {
                sample.battery_power_watts = Some(watts.abs() as f32);
            }
        }
    }
    if let Some(g) = gpu_stat_cached() {
        sample.gpu = Some(GpuSample {
            name: "GPU".into(),
            utilization_percent: g.utilization,
            memory_used_bytes: g.memory_used,
            memory_total_bytes: None,
            temperature_c: None,
            core_clock_mhz: None,
            memory_clock_mhz: None,
            power_watts: None,
        });
    }
    sample
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_resolution_strings() {
        assert_eq!(parse_resolution("1920 x 1080 @ 60.00Hz (1920x1080)"), Some((1920, 1080, Some(60.0))));
        assert_eq!(parse_resolution("2560 x 1600"), Some((2560, 1600, None)));
        assert_eq!(parse_resolution("garbage"), None);
    }

    #[test]
    fn parses_pmset_battery_line() {
        let text = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=12345)\t85%; discharging; 4:12 remaining present: true\n";
        let (pct, status, time) = parse_pmset_batt(text);
        assert_eq!(pct, Some(85.0));
        assert_eq!(status.as_deref(), Some("discharging"));
        assert_eq!(time, Some(252));
    }

    #[test]
    fn parses_ioreg_battery_and_health() {
        let io = r#"{
  "CycleCount" = 321
  "DesignCapacity" = 6000
  "AppleRawMaxCapacity" = 4800
  "DesignVoltage" = 12000
}"#;
        let b = parse_battery_ioreg(io).unwrap();
        assert_eq!(b.cycle_count, Some(321));
        // 4800 mAh * 12 V = 57600 mWh vs design 6000 mAh * 12 V = 72000 mWh -> 80%
        assert!((b.health_percent.unwrap() - 80.0).abs() < 0.01);
        assert_eq!(b.design_capacity_mwh, Some(72000.0));
    }

    #[test]
    fn parses_vm_stat_available() {
        let text = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free:                               1000.\nPages active:                             9000.\nPages inactive:                           2000.\nPages speculative:                         500.\nPages purgeable:                           100.\n";
        let avail = parse_vm_stat(text, 16384).unwrap();
        assert_eq!(avail, (1000 + 2000 + 500 + 100) * 16384);
    }

    #[test]
    fn parses_therm_limit() {
        assert_eq!(parse_pmset_therm("CPU_Scheduler_Limit \t= 100\nCPU_Available_CPUs \t= 8\n"), None);
        assert_eq!(parse_pmset_therm("CPU_Scheduler_Limit \t= 70\nCPU_Speed_Limit \t= 80\n"), Some(70));
    }
}
