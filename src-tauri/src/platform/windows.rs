//! Windows diagnostic module.
//! Uses CIM/WMI (through Windows PowerShell), the Storage module, the registry and
//! performance counters exposed by the operating system. No administrator rights are needed.

use super::{parse_first_number, BaseMetrics, PlatformSample};
use crate::model::*;
use crate::util::*;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

pub fn platform_name() -> &'static str {
    "windows"
}

fn ps(script: &str, timeout_secs: u64) -> Option<Value> {
    let full = format!(
        "$ErrorActionPreference='SilentlyContinue'; [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $ProgressPreference='SilentlyContinue'; {}",
        script
    );
    let out = run_cmd(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &full],
        Duration::from_secs(timeout_secs),
    )?;
    parse_json_output(&out)
}

fn memory_type_name(code: u64) -> String {
    match code {
        20 => "DDR",
        21 => "DDR2",
        22 => "DDR2 FB-DIMM",
        24 => "DDR3",
        26 => "DDR4",
        27 => "LPDDR",
        28 => "LPDDR2",
        29 => "LPDDR3",
        30 => "LPDDR4",
        34 => "DDR5",
        35 => "LPDDR5",
        other => return format!("SMBIOS type {}", other),
    }
    .to_string()
}

fn form_factor_name(code: u64) -> String {
    match code {
        8 => "DIMM",
        12 => "SODIMM",
        other => return format!("Form factor {}", other),
    }
    .to_string()
}

fn decode_monitor_string(list: &Value) -> Option<String> {
    let arr = list.as_array()?;
    let chars: String = arr
        .iter()
        .filter_map(|v| v.as_u64())
        .filter(|c| *c > 0)
        .filter_map(|c| char::from_u32(c as u32))
        .collect();
    let t = chars.trim().to_string();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

fn battery_status_name(code: u64) -> &'static str {
    match code {
        1 => "Discharging",
        2 => "On AC power",
        3 => "Fully charged",
        4 => "Low",
        5 => "Critical",
        6 => "Charging",
        7 => "Charging (high)",
        8 => "Charging (low)",
        9 => "Charging (critical)",
        11 => "Partially charged",
        _ => "Unknown",
    }
}

fn parse_link_speed(text: &str) -> Option<u64> {
    let n = parse_first_number(text)?;
    let lower = text.to_lowercase();
    let mult = if lower.contains("gbps") {
        1_000_000_000.0
    } else if lower.contains("mbps") {
        1_000_000.0
    } else if lower.contains("kbps") {
        1_000.0
    } else {
        return None;
    };
    Some((n * mult) as u64)
}

const HARDWARE_SCRIPT: &str = r#"
$out = [ordered]@{}
$out.cpu = @(Get-CimInstance Win32_Processor | Select-Object Name,Manufacturer,NumberOfCores,NumberOfLogicalProcessors,MaxClockSpeed,CurrentClockSpeed,Architecture,SocketDesignation,ProcessorId,L2CacheSize,L3CacheSize)
$out.baseboard = @(Get-CimInstance Win32_BaseBoard | Select-Object Manufacturer,Product,Version)
$out.bios = @(Get-CimInstance Win32_BIOS | Select-Object Manufacturer,SMBIOSBIOSVersion,ReleaseDate,Version)
$out.system = @(Get-CimInstance Win32_ComputerSystem | Select-Object Manufacturer,Model)
$out.product = @(Get-CimInstance Win32_ComputerSystemProduct | Select-Object UUID)
$out.firmware = @(Get-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control' -Name PEFirmwareType -ErrorAction SilentlyContinue | Select-Object PEFirmwareType)
$out.gpus = @(Get-CimInstance Win32_VideoController | Select-Object Name,AdapterCompatibility,AdapterRAM,DriverVersion,DriverDate,CurrentHorizontalResolution,CurrentVerticalResolution,CurrentRefreshRate,PNPDeviceID,Status)
$out.gpuVram = @(Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}' -ErrorAction SilentlyContinue | ForEach-Object { $p = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue; if ($p.DriverDesc) { [pscustomobject]@{ DriverDesc = $p.DriverDesc; MemorySize = $p.'HardwareInformation.qwMemorySize' } } })
$out.memory = @(Get-CimInstance Win32_PhysicalMemory | Select-Object Manufacturer,PartNumber,Capacity,Speed,ConfiguredClockSpeed,SMBIOSMemoryType,MemoryType,DeviceLocator,BankLabel,FormFactor)
$out.physicalDisks = @(Get-PhysicalDisk | Select-Object FriendlyName,Manufacturer,Model,MediaType,BusType,Size,HealthStatus,OperationalStatus,DeviceId)
$out.reliability = @(Get-PhysicalDisk | ForEach-Object { $r = $_ | Get-StorageReliabilityCounter -ErrorAction SilentlyContinue; [pscustomobject]@{ DeviceId = $_.DeviceId; Temperature = $r.Temperature; Wear = $r.Wear; PowerOnHours = $r.PowerOnHours; ReadErrorsTotal = $r.ReadErrorsTotal; WriteErrorsTotal = $r.WriteErrorsTotal } })
$out.volumes = @(Get-Partition -ErrorAction SilentlyContinue | Where-Object { $_.DriveLetter } | ForEach-Object { $v = Get-Volume -DriveLetter $_.DriveLetter -ErrorAction SilentlyContinue; [pscustomobject]@{ DiskNumber = $_.DiskNumber; DriveLetter = [string]$_.DriveLetter; FileSystem = $v.FileSystem; Size = $v.Size; SizeRemaining = $v.SizeRemaining } })
$out.failurePredict = @(Get-CimInstance -Namespace root\wmi -ClassName MSStorageDriver_FailurePredictStatus | Select-Object InstanceName,PredictFailure,Reason)
$out.displays = @(Get-CimInstance -Namespace root\wmi -ClassName WmiMonitorID | Select-Object InstanceName,ManufacturerName,UserFriendlyName,YearOfManufacture,ProductCodeID)
$out.audio = @(Get-CimInstance Win32_SoundDevice | Select-Object Name,Manufacturer,Status)
$out.netAdapter = @(Get-NetAdapter -Physical -ErrorAction SilentlyContinue | Select-Object Name,InterfaceDescription,MacAddress,LinkSpeed,Status,DriverVersion)
$out.netConfig = @(Get-CimInstance Win32_NetworkAdapterConfiguration | Where-Object { $_.IPEnabled -eq $true } | Select-Object Description,IPAddress,DefaultIPGateway,DHCPEnabled,DNSServerSearchOrder,MACAddress)
$out.battery = @(Get-CimInstance Win32_Battery | Select-Object Name,EstimatedChargeRemaining,BatteryStatus,DesignVoltage,EstimatedRunTime)
$out.batteryStatic = @(Get-CimInstance -Namespace root\wmi -ClassName BatteryStaticData | Select-Object InstanceName,DesignedCapacity)
$out.batteryFull = @(Get-CimInstance -Namespace root\wmi -ClassName BatteryFullChargedCapacity | Select-Object InstanceName,FullChargedCapacity)
$out.batteryCycle = @(Get-CimInstance -Namespace root\wmi -ClassName BatteryCycleCount | Select-Object InstanceName,CycleCount)
$out.fans = @(Get-CimInstance Win32_Fan | Select-Object Name,DesiredSpeed,Status,ActiveCooling)
$out.thermal = @(Get-CimInstance -Namespace root\wmi -ClassName MSAcpi_ThermalZoneTemperature | Select-Object InstanceName,CurrentTemperature)
$out.pnp = @(Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Group-Object Class | ForEach-Object { [pscustomobject]@{ Class = $_.Name; Count = $_.Count } })
[pscustomobject]$out | ConvertTo-Json -Depth 5 -Compress
"#;

fn thermal_zone_celsius(raw: f64) -> Option<f32> {
    let c = raw / 10.0 - 273.15;
    if (5.0..=130.0).contains(&c) {
        Some(c as f32)
    } else {
        None
    }
}

pub fn collect_hardware(base: &BaseMetrics) -> HardwareInfo {
    let mut gaps: Vec<String> = vec![];
    let mut hw = HardwareInfo { platform: platform_name().into(), collected_at: unix_now(), ..Default::default() };
    let root = match ps(HARDWARE_SCRIPT, 120) {
        Some(v) => v,
        None => {
            gaps.push("Windows hardware query (PowerShell CIM) did not return data. Basic values from the system API are shown instead.".into());
            hw.cpu.model = base.cpu_brand.clone();
            hw.cpu.architecture = base.architecture.clone();
            hw.cpu.physical_cores = base.physical_cores;
            hw.cpu.logical_cores = base.logical_cores;
            hw.cpu.utilization_percent = base.cpu_utilization_percent;
            hw.memory = memory_from_base(base);
            hw.data_gaps = gaps;
            return hw;
        }
    };

    // ---- CPU ----
    let cpus = json_array(root.get("cpu").cloned().unwrap_or(Value::Null));
    if let Some(c) = cpus.first() {
        hw.cpu.manufacturer = get_str(c, "Manufacturer");
        hw.cpu.model = get_str(c, "Name");
        hw.cpu.socket = get_str(c, "SocketDesignation");
        hw.cpu.processor_id = get_str(c, "ProcessorId");
        hw.cpu.cache_l2_kb = get_u64(c, "L2CacheSize");
        hw.cpu.cache_l3_kb = get_u64(c, "L3CacheSize");
        let arch_code = get_u64(c, "Architecture");
        hw.cpu.architecture = match arch_code {
            Some(0) => Some("x86".into()),
            Some(5) => Some("ARM".into()),
            Some(9) => Some("x86_64".into()),
            Some(12) => Some("ARM64".into()),
            _ => base.architecture.clone(),
        };
        let phys: u32 = cpus.iter().filter_map(|c| get_u64(c, "NumberOfCores")).map(|n| n as u32).sum();
        let logical: u32 = cpus.iter().filter_map(|c| get_u64(c, "NumberOfLogicalProcessors")).map(|n| n as u32).sum();
        hw.cpu.physical_cores = if phys > 0 { Some(phys) } else { base.physical_cores };
        hw.cpu.logical_cores = if logical > 0 { Some(logical) } else { base.logical_cores };
        let max_clock = get_f64(c, "MaxClockSpeed");
        hw.cpu.max_frequency_mhz = max_clock;
        hw.cpu.base_frequency_mhz = None; // CIM does not expose base frequency directly.
        hw.cpu.current_frequency_mhz = base.cpu_frequency_mhz.or_else(|| get_f64(c, "CurrentClockSpeed"));
        hw.cpu.utilization_percent = base.cpu_utilization_percent;
    }

    // ---- Motherboard / firmware ----
    let mb = json_array(root.get("baseboard").cloned().unwrap_or(Value::Null));
    if let Some(m) = mb.first() {
        hw.motherboard.manufacturer = get_str(m, "Manufacturer");
        hw.motherboard.model = get_str(m, "Product");
        hw.motherboard.version = get_str(m, "Version");
    }
    let bios = json_array(root.get("bios").cloned().unwrap_or(Value::Null));
    if let Some(b) = bios.first() {
        hw.motherboard.bios_vendor = get_str(b, "Manufacturer");
        hw.motherboard.bios_version = get_str(b, "SMBIOSBIOSVersion").or_else(|| get_str(b, "Version"));
        hw.motherboard.bios_date = get_str(b, "ReleaseDate");
    }
    let sysarr = json_array(root.get("system").cloned().unwrap_or(Value::Null));
    if let Some(s) = sysarr.first() {
        hw.motherboard.system_manufacturer = get_str(s, "Manufacturer");
        hw.motherboard.system_model = get_str(s, "Model");
    }
    let prod = json_array(root.get("product").cloned().unwrap_or(Value::Null));
    if let Some(p) = prod.first() {
        hw.motherboard.uuid = get_str(p, "UUID");
    }
    let fw = json_array(root.get("firmware").cloned().unwrap_or(Value::Null));
    if let Some(f) = fw.first() {
        hw.motherboard.firmware_mode = match get_u64(f, "PEFirmwareType") {
            Some(2) => Some("UEFI".into()),
            Some(1) => Some("Legacy BIOS".into()),
            _ => None,
        };
    }

    // ---- Memory ----
    hw.memory = memory_from_base(base);
    let modules = json_array(root.get("memory").cloned().unwrap_or(Value::Null));
    let mut speed_min: Option<u32> = None;
    let mut speed_max: Option<u32> = None;
    let mut type_counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for m in &modules {
        let cap = get_u64(m, "Capacity");
        if cap.unwrap_or(0) == 0 {
            continue;
        }
        let smbios = get_u64(m, "SMBIOSMemoryType").or_else(|| get_u64(m, "MemoryType")).unwrap_or(0);
        let mtype = if smbios > 0 { Some(memory_type_name(smbios)) } else { None };
        let speed = get_u64(m, "Speed").map(|s| s as u32).filter(|s| *s > 0);
        let configured = get_u64(m, "ConfiguredClockSpeed").map(|s| s as u32).filter(|s| *s > 0);
        let slot = get_str(m, "DeviceLocator").or_else(|| get_str(m, "BankLabel"));
        if let Some(t) = &mtype {
            *type_counts.entry(t.clone()).or_insert(0) += 1;
        }
        let eff_speed = configured.or(speed);
        if let Some(s) = eff_speed {
            speed_min = Some(speed_min.map_or(s, |v| v.min(s)));
            speed_max = Some(speed_max.map_or(s, |v| v.max(s)));
        }
        hw.memory.modules.push(MemoryModule {
            slot,
            manufacturer: get_str(m, "Manufacturer"),
            part_number: get_str(m, "PartNumber"),
            capacity_bytes: cap,
            speed_mhz: speed,
            configured_speed_mhz: configured,
            memory_type: mtype,
            form_factor: get_u64(m, "FormFactor").filter(|f| *f > 0).map(form_factor_name),
        });
    }
    if let Some(m) = hw.memory.modules.first() {
        hw.memory.memory_type = m.memory_type.clone();
    }
    hw.memory.speed_mhz = speed_min;
    let n_modules = hw.memory.modules.len();
    if n_modules >= 2 {
        let slots: Vec<String> = hw.memory.modules.iter().filter_map(|m| m.slot.clone()).collect();
        let all_different_capacity = hw.memory.modules.iter().filter_map(|m| m.capacity_bytes).collect::<std::collections::BTreeSet<_>>().len() == 1;
        if slots.len() == n_modules && all_different_capacity {
            let banks: std::collections::BTreeSet<String> = slots.iter().map(|s| s.chars().next().unwrap_or('?').to_string()).collect();
            let mode = if banks.len() >= 2 { "Dual-channel" } else if n_modules >= 4 { "Dual-channel (4 modules)" } else { "Single-channel or dual-channel (not confirmed by slot names)" };
            hw.memory.channel_configuration = Some(format!("{} — {} matched modules in slots {}", mode, n_modules, slots.join(", ")));
        } else {
            hw.memory.channel_configuration = Some(format!("{} modules installed with different capacities; channel mode not confirmed", n_modules));
        }
    } else if n_modules == 1 {
        hw.memory.channel_configuration = Some("Single module installed (single-channel)".into());
    } else {
        gaps.push("Memory module details (slots, speed, type) are not exposed by the firmware on this computer.".into());
    }
    if modules.is_empty() {
        gaps.push("Memory module details (slots, speed, type) are not exposed by the firmware on this computer.".into());
    }

    // ---- GPU ----
    let gpus = json_array(root.get("gpus").cloned().unwrap_or(Value::Null));
    let vram = json_array(root.get("gpuVram").cloned().unwrap_or(Value::Null));
    for g in &gpus {
        let name = get_str(g, "Name").unwrap_or_else(|| "Graphics adapter".into());
        let vendor = get_str(g, "AdapterCompatibility").unwrap_or_else(|| {
            let lower = name.to_lowercase();
            if lower.contains("nvidia") {
                "NVIDIA".into()
            } else if lower.contains("amd") || lower.contains("radeon") {
                "AMD".into()
            } else if lower.contains("intel") {
                "Intel".into()
            } else {
                "Unknown".into()
            }
        });
        let vram_bytes = vram
            .iter()
            .find(|v| get_str(v, "DriverDesc").map(|d| d.eq_ignore_ascii_case(&name)).unwrap_or(false))
            .and_then(|v| get_u64(v, "MemorySize"))
            .or_else(|| {
                let adapter = get_u64(g, "AdapterRAM")?;
                // AdapterRAM is a 32-bit field and saturates near 4 GB. Ignore saturated values.
                if adapter > 0 && adapter < 4_000_000_000 {
                    Some(adapter)
                } else {
                    None
                }
            });
        let kind = match vram_bytes {
            Some(b) if b >= 512 * 1024 * 1024 => "Dedicated",
            Some(_) => "Integrated",
            None => "Unknown",
        };
        hw.gpus.push(GpuInfo {
            manufacturer: Some(vendor),
            model: Some(name.clone()),
            kind: Some(kind.into()),
            dedicated_memory_bytes: vram_bytes,
            shared_memory_bytes: None,
            utilization_percent: None,
            temperature_c: None,
            core_clock_mhz: None,
            memory_clock_mhz: None,
            driver_version: get_str(g, "DriverVersion"),
            driver_date: get_str(g, "DriverDate"),
            power_watts: None,
        });
    }

    // ---- Displays ----
    let monitors = json_array(root.get("displays").cloned().unwrap_or(Value::Null));
    let mut displays: Vec<DisplayInfo> = vec![];
    for (i, g) in gpus.iter().enumerate() {
        let w = get_u64(g, "CurrentHorizontalResolution");
        let h = get_u64(g, "CurrentVerticalResolution");
        if w.is_none() && h.is_none() {
            continue;
        }
        let mon = monitors.get(i);
        let name = mon
            .and_then(|m| decode_monitor_string(m.get("UserFriendlyName").unwrap_or(&Value::Null)))
            .unwrap_or_else(|| format!("Display {}", i + 1));
        let manufacturer = mon.and_then(|m| decode_monitor_string(m.get("ManufacturerName").unwrap_or(&Value::Null)));
        displays.push(DisplayInfo {
            name,
            manufacturer,
            year: mon.and_then(|m| get_u64(m, "YearOfManufacture")).map(|y| y as u32).filter(|y| *y > 2000),
            width: w.map(|v| v as u32),
            height: h.map(|v| v as u32),
            refresh_rate_hz: get_f64(g, "CurrentRefreshRate"),
        });
    }
    for m in &monitors {
        if displays.len() >= monitors.len() {
            break;
        }
        let name = decode_monitor_string(m.get("UserFriendlyName").unwrap_or(&Value::Null)).unwrap_or_else(|| format!("Display {}", displays.len() + 1));
        displays.push(DisplayInfo {
            name,
            manufacturer: decode_monitor_string(m.get("ManufacturerName").unwrap_or(&Value::Null)),
            year: get_u64(m, "YearOfManufacture").map(|y| y as u32).filter(|y| *y > 2000),
            width: None,
            height: None,
            refresh_rate_hz: None,
        });
    }
    hw.displays = displays;

    // ---- Storage ----
    let disks = json_array(root.get("physicalDisks").cloned().unwrap_or(Value::Null));
    let reliability = json_array(root.get("reliability").cloned().unwrap_or(Value::Null));
    let volumes = json_array(root.get("volumes").cloned().unwrap_or(Value::Null));
    let failures = json_array(root.get("failurePredict").cloned().unwrap_or(Value::Null));
    let any_failure = failures.iter().any(|f| get_bool(f, "PredictFailure") == Some(true));
    let multi_disk = disks.len() > 1;
    for (i, d) in disks.iter().enumerate() {
        let friendly = get_str(d, "FriendlyName").unwrap_or_else(|| format!("Disk {}", i));
        let model = get_str(d, "Model").or_else(|| Some(friendly.clone()));
        let media = get_str(d, "MediaType").unwrap_or_default();
        let bus = get_str(d, "BusType");
        let kind = if bus.as_deref() == Some("NVMe") || media.eq_ignore_ascii_case("SSD") {
            "SSD"
        } else if media.eq_ignore_ascii_case("HDD") {
            "HDD"
        } else {
            "Unknown"
        };
        let dev_id = get_str(d, "DeviceId");
        let rel = reliability.iter().find(|r| match (get_str(r, "DeviceId"), &dev_id) {
            (Some(a), Some(b)) => a == *b,
            _ => false,
        });
        let wear = rel.and_then(|r| get_f64(r, "Wear")).filter(|w| *w > 0.0 && *w <= 100.0);
        let health = get_str(d, "HealthStatus");
        let vol = volumes.iter().find(|v| match (get_str(v, "DiskNumber"), &dev_id) {
            (Some(a), Some(b)) => a == *b,
            _ => false,
        });
        let mut warnings = vec![];
        let fp = if any_failure {
            if multi_disk {
                let inst = failures.iter().filter_map(|f| get_str(f, "InstanceName")).collect::<Vec<_>>().join(" ");
                let mdl = model.clone().unwrap_or_default().replace(' ', "_");
                inst.to_lowercase().contains(&mdl.to_lowercase()) || inst.to_lowercase().contains(&friendly.to_lowercase())
            } else {
                true
            }
        } else {
            false
        };
        if fp {
            warnings.push("Windows reports that the drive predicts a failure (SMART).".into());
        }
        if health.as_deref() == Some("Warning") || health.as_deref() == Some("Unhealthy") {
            warnings.push(format!("Windows storage health status: {}", health.clone().unwrap_or_default()));
        }
        let mount = vol.and_then(|v| get_str(v, "DriveLetter")).map(|l| format!("{}:\\", l));
        hw.storage.push(StorageDevice {
            name: dev_id.clone().unwrap_or_else(|| friendly.clone()),
            manufacturer: get_str(d, "Manufacturer").filter(|m| !m.eq_ignore_ascii_case("standard disk drives")),
            model,
            kind: Some(kind.into()),
            interface: bus.clone(),
            capacity_bytes: get_u64(d, "Size"),
            free_bytes: vol.and_then(|v| get_u64(v, "SizeRemaining")),
            file_system: vol.and_then(|v| get_str(v, "FileSystem")),
            mount_point: mount,
            firmware: None,
            smart_status: health.clone().or_else(|| Some(if fp { "Failure predicted".into() } else { "Unknown".into() })),
            temperature_c: rel.and_then(|r| get_f64(r, "Temperature")).filter(|t| *t > 0.0).map(|t| t as f32),
            health_percent: wear.map(|w| (100.0 - w) as f32),
            power_on_hours: rel.and_then(|r| get_u64(r, "PowerOnHours")).filter(|p| *p > 0),
            read_errors: rel.and_then(|r| get_u64(r, "ReadErrorsTotal")),
            write_errors: rel.and_then(|r| get_u64(r, "WriteErrorsTotal")),
            media_errors: None,
            percentage_used: wear.map(|w| w as f32),
            prediction_failure: if any_failure { Some(fp) } else { None },
            is_removable: None,
            details: vec![],
            warnings,
        });
    }
    if hw.storage.is_empty() {
        gaps.push("Storage devices could not be listed (the Storage PowerShell module is not available).".into());
    } else {
        gaps.push("NVMe media error counters and full SMART attribute tables need vendor tools or administrator rights on Windows.".into());
    }

    // ---- Audio ----
    for a in json_array(root.get("audio").cloned().unwrap_or(Value::Null)) {
        if let Some(name) = get_str(&a, "Name") {
            hw.audio_devices.push(SimpleDevice { name, manufacturer: get_str(&a, "Manufacturer"), status: get_str(&a, "Status"), detail: None });
        }
    }

    // ---- Network adapters ----
    let adapters = json_array(root.get("netAdapter").cloned().unwrap_or(Value::Null));
    let configs = json_array(root.get("netConfig").cloned().unwrap_or(Value::Null));
    for a in &adapters {
        let name = get_str(a, "Name").unwrap_or_else(|| "Network adapter".into());
        let desc = get_str(a, "InterfaceDescription").unwrap_or_default();
        let mac = get_str(a, "MacAddress");
        let cfg = configs.iter().find(|c| {
            get_str(c, "Description").map(|d| d.eq_ignore_ascii_case(&desc) || d.eq_ignore_ascii_case(&name)).unwrap_or(false)
                || match (get_str(c, "MACAddress"), &mac) {
                    (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
                    _ => false,
                }
        });
        hw.network_adapters.push(NetworkAdapter {
            name: name.clone(),
            manufacturer: None,
            mac_address: mac.or_else(|| cfg.and_then(|c| get_str(c, "MACAddress"))),
            speed_bps: get_str(a, "LinkSpeed").and_then(|s| parse_link_speed(&s)),
            adapter_type: Some(if desc.to_lowercase().contains("wireless") || desc.to_lowercase().contains("wi-fi") || desc.to_lowercase().contains("wlan") { "Wireless".into() } else { "Ethernet".into() }),
            ip_addresses: cfg.map(|c| get_string_list(c, "IPAddress")).unwrap_or_default(),
            gateways: cfg.map(|c| get_string_list(c, "DefaultIPGateway")).unwrap_or_default(),
            dns_servers: cfg.map(|c| get_string_list(c, "DNSServerSearchOrder")).unwrap_or_default(),
            dhcp_enabled: cfg.and_then(|c| get_bool(c, "DHCPEnabled")),
            connected: get_str(a, "Status").map(|s| s.eq_ignore_ascii_case("Up")),
        });
    }
    for c in &configs {
        let desc = get_str(c, "Description").unwrap_or_default();
        if !desc.is_empty() && !hw.network_adapters.iter().any(|a| a.name == desc) {
            hw.network_adapters.push(NetworkAdapter {
                name: desc,
                manufacturer: None,
                mac_address: get_str(c, "MACAddress"),
                speed_bps: None,
                adapter_type: None,
                ip_addresses: get_string_list(c, "IPAddress"),
                gateways: get_string_list(c, "DefaultIPGateway"),
                dns_servers: get_string_list(c, "DNSServerSearchOrder"),
                dhcp_enabled: get_bool(c, "DHCPEnabled"),
                connected: Some(true),
            });
        }
    }
    if hw.network_adapters.is_empty() {
        gaps.push("Network adapter details were not returned.".into());
    }

    // ---- Battery ----
    let bats = json_array(root.get("battery").cloned().unwrap_or(Value::Null));
    if let Some(b) = bats.first() {
        let charge = get_f64(b, "EstimatedChargeRemaining").map(|c| c as f32);
        let code = get_u64(b, "BatteryStatus").unwrap_or(0);
        let design = json_array(root.get("batteryStatic").cloned().unwrap_or(Value::Null)).first().and_then(|s| get_f64(s, "DesignedCapacity"));
        let full = json_array(root.get("batteryFull").cloned().unwrap_or(Value::Null)).first().and_then(|s| get_f64(s, "FullChargedCapacity"));
        let cycles = json_array(root.get("batteryCycle").cloned().unwrap_or(Value::Null)).first().and_then(|s| get_u64(s, "CycleCount")).map(|c| c as u32);
        let health = match (full, design) {
            (Some(f), Some(d)) if d > 0.0 && f > 0.0 => Some((f / d * 100.0).min(100.0) as f32),
            _ => None,
        };
        let run_time = get_u64(b, "EstimatedRunTime").filter(|t| *t > 0 && *t < 100_000).map(|t| t as u32);
        hw.battery = Some(BatteryInfo {
            name: get_str(b, "Name").unwrap_or_else(|| "Battery".into()),
            charge_percent: charge,
            status: Some(battery_status_name(code).into()),
            design_capacity_mwh: design,
            full_capacity_mwh: full,
            current_capacity_mwh: None,
            health_percent: health,
            cycle_count: cycles,
            voltage_mv: get_f64(b, "DesignVoltage"),
            estimated_time_min: run_time,
        });
    }

    // ---- Fans / thermal sensors ----
    for f in json_array(root.get("fans").cloned().unwrap_or(Value::Null)) {
        if let Some(name) = get_str(&f, "Name") {
            hw.fans.push(FanInfo { name, speed_rpm: None, percent: None, status: get_str(&f, "Status") });
        }
    }
    let mut zones: Vec<f32> = vec![];
    for t in json_array(root.get("thermal").cloned().unwrap_or(Value::Null)) {
        if let Some(raw) = get_f64(&t, "CurrentTemperature") {
            if let Some(c) = thermal_zone_celsius(raw) {
                zones.push(c);
                hw.sensors.push(SensorInfo {
                    name: get_str(&t, "InstanceName").unwrap_or_else(|| "ACPI thermal zone".into()),
                    kind: "temperature".into(),
                    value: c as f64,
                    unit: "°C".into(),
                    source: Some("ACPI thermal zone".into()),
                });
            }
        }
    }
    if let Some(max) = zones.iter().cloned().reduce(f32::max) {
        hw.cpu.temperature_c = Some(max);
    } else {
        gaps.push("CPU temperature is not exposed by the standard ACPI interface on this computer. Vendor tools may show it.".into());
    }
    if hw.fans.is_empty() || hw.fans.iter().all(|f| f.speed_rpm.is_none()) {
        gaps.push("Fan speeds are not exposed through standard Windows interfaces on this computer.".into());
    }
    hw.gpus.iter_mut().for_each(|g| g.temperature_c = None);
    gaps.push("GPU temperature, clocks and power need vendor APIs (NVML, ADL or Intel tools); standard Windows counters do not expose them.".into());

    // ---- Connected devices ----
    for p in json_array(root.get("pnp").cloned().unwrap_or(Value::Null)) {
        if let Some(class) = get_str(&p, "Class") {
            let count = get_u64(&p, "Count").unwrap_or(0);
            hw.connected_devices.push(SimpleDevice { name: class, manufacturer: None, status: Some("Present".into()), detail: Some(format!("{} device(s)", count)) });
        }
    }
    hw.data_gaps = gaps;
    hw
}

fn memory_from_base(base: &BaseMetrics) -> MemoryHardware {
    MemoryHardware {
        total_bytes: base.memory_total_bytes,
        used_bytes: base.memory_used_bytes,
        available_bytes: base.memory_available_bytes,
        utilization_percent: base.memory_utilization_percent,
        swap_total_bytes: base.swap_total_bytes,
        swap_used_bytes: base.swap_used_bytes,
        ..Default::default()
    }
}

const SYSTEM_SCRIPT: &str = r#"
$out = [ordered]@{}
$out.os = @(Get-CimInstance Win32_OperatingSystem | Select-Object Caption,Version,BuildNumber,OSArchitecture,InstallDate,LastBootUpTime)
$out.driverCount = @(Get-CimInstance Win32_PnPSignedDriver | Measure-Object).Count
$out.driverIssues = @(Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'Error' -or ($_.Problem -ne 0 -and $_.Problem -ne $null) } | Select-Object -First 25 FriendlyName,Class,Problem,Status)
$out.drivers = @(Get-CimInstance Win32_PnPSignedDriver | Where-Object { $_.DeviceName -and $_.DriverProviderName -and $_.DeviceClass -in @('DISPLAY','NET','SCSIADAPTER','SYSTEM','MEDIA','USB','HDC') } | Sort-Object DriverDate -Descending | Select-Object -First 60 DeviceName,DriverVersion,DriverProviderName,DriverDate,DeviceClass)
$out.startup = @(Get-CimInstance Win32_StartupCommand | Select-Object Name,Command,Location,User)
$out.services = @(Get-CimInstance Win32_Service | Where-Object { $_.StartMode -eq 'Auto' } | Select-Object Name,DisplayName,State,StartMode)
$out.events = @(Get-WinEvent -FilterHashtable @{LogName='System'; Level=1,2; StartTime=(Get-Date).AddDays(-7)} -MaxEvents 150 -ErrorAction SilentlyContinue | Select-Object @{n='Time';e={$_.TimeCreated.ToString('s')}},ProviderName,Id,LevelDisplayName,@{n='Message';e={ if ($_.Message) { $m = ($_.Message -replace '\s+',' '); $m.Substring(0, [Math]::Min(220, $m.Length)) } else { '' } }})
$out.power = @(powercfg /getactivescheme)
[pscustomobject]$out | ConvertTo-Json -Depth 5 -Compress
"#;

pub fn collect_system(mut os: OsInfo, processes: Vec<ProcessInfo>) -> SystemInfo {
    let mut sys = SystemInfo { processes, collected_at: unix_now(), ..Default::default() };
    // ---- Network configuration (uses .NET, does not need PowerShell modules) ----
    if let Some(net) = collect_network_config() {
        sys.network = net;
    } else {
        sys.data_gaps.push("Network configuration could not be read.".into());
    }
    let root = match ps(SYSTEM_SCRIPT, 90) {
        Some(v) => v,
        None => {
            sys.data_gaps.push("Windows system details (drivers, services, event log) could not be read with PowerShell.".into());
            return sys;
        }
    };
    if let Some(o) = json_array(root.get("os").cloned().unwrap_or(Value::Null)).first() {
        os.name = get_str(o, "Caption");
        os.version = match (get_str(o, "Version"), get_str(o, "BuildNumber")) {
            (Some(v), Some(b)) => Some(format!("{} (build {})", v, b)),
            (v, b) => v.or(b),
        };
        os.kernel_version = get_str(o, "Version").map(|v| format!("Windows NT {}", v));
        os.architecture = get_str(o, "OSArchitecture").or(os.architecture);
        os.install_date = get_str(o, "InstallDate");
        os.boot_time = get_str(o, "LastBootUpTime");
    }
    sys.os = os;
    sys.drivers_total = get_u64(&root, "driverCount").unwrap_or(0) as usize;
    for d in json_array(root.get("drivers").cloned().unwrap_or(Value::Null)) {
        if let Some(name) = get_str(&d, "DeviceName") {
            sys.drivers.push(DriverInfo { name, version: get_str(&d, "DriverVersion"), provider: get_str(&d, "DriverProviderName"), date: get_str(&d, "DriverDate") });
        }
    }
    for i in json_array(root.get("driverIssues").cloned().unwrap_or(Value::Null)) {
        let device = get_str(&i, "FriendlyName").unwrap_or_else(|| "Unknown device".into());
        let problem = get_u64(&i, "Problem").unwrap_or(0);
        let desc = match problem {
            1 => "Device is not configured correctly",
            3 => "Driver is not loaded or is corrupted",
            10 => "Device cannot start",
            18 => "Driver must be reinstalled",
            22 => "Device is disabled",
            28 => "Driver is not installed",
            31 => "Windows cannot load the driver",
            43 => "Windows stopped the device because it reported a problem",
            45 => "Device is not connected",
            52 => "Driver signature could not be verified",
            _ => "Device reported an error",
        };
        sys.driver_issues.push(DriverIssue { device, error_code: problem.to_string(), description: Some(desc.into()) });
    }
    for s in json_array(root.get("startup").cloned().unwrap_or(Value::Null)) {
        if let Some(name) = get_str(&s, "Name") {
            sys.startup_apps.push(StartupApp { name, command: get_str(&s, "Command"), location: get_str(&s, "Location"), enabled: Some(true) });
        }
    }
    for s in json_array(root.get("services").cloned().unwrap_or(Value::Null)) {
        if let Some(name) = get_str(&s, "Name") {
            sys.services.push(ServiceInfo { name, display_name: get_str(&s, "DisplayName"), status: get_str(&s, "State"), start_mode: get_str(&s, "StartMode") });
        }
    }
    for e in json_array(root.get("events").cloned().unwrap_or(Value::Null)) {
        let source = get_str(&e, "ProviderName").unwrap_or_else(|| "Unknown".into());
        let level = get_str(&e, "LevelDisplayName").unwrap_or_else(|| "Error".into());
        let msg = scrub_message(&get_str(&e, "Message").unwrap_or_default());
        sys.system_errors.push(SystemError {
            timestamp: get_str(&e, "Time").unwrap_or_default(),
            source,
            severity: level.to_lowercase(),
            event_id: get_str(&e, "Id"),
            message: msg,
        });
    }
    if let Some(p) = json_array(root.get("power").cloned().unwrap_or(Value::Null)).first() {
        let line = p.as_str().map(|s| s.to_string()).or_else(|| get_str(p, "ToString")).unwrap_or_default();
        // powercfg output is a localized text line; use the GUID when present.
        let scheme = line.split_whitespace().find(|w| w.starts_with('{') || w.len() == 36).map(|s| s.trim_matches(|c| c == '{' || c == '}').to_string());
        sys.power.active_scheme = scheme.clone().or_else(|| Some("Active power plan (name is localized)".into()));
        sys.power.notes.push("Power plan details are reported by powercfg. The active plan is also visible in Windows Settings > System > Power.".into());
    }
    // Hardware interfaces summary from loaded driver classes.
    let mut classes: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for d in json_array(root.get("drivers").cloned().unwrap_or(Value::Null)) {
        if let Some(c) = get_str(&d, "DeviceClass") {
            *classes.entry(c).or_insert(0) += 1;
        }
    }
    for (k, v) in classes {
        sys.hardware_interfaces.push(format!("{}: {} driver(s) in the recent list", k, v));
    }
    if sys.system_errors.is_empty() {
        sys.data_gaps.push("No System event log errors were found in the last 7 days, or the event log was not readable.".into());
    }
    sys
}

/// Remove secrets and long tokens from free-text messages before storing or sharing them.
pub fn scrub_message(msg: &str) -> String {
    let mut out = msg.to_string();
    for marker in ["password", "Password", "passwd", "api_key", "apikey", "api key", "token=", "Bearer ", "secret"] {
        if let Some(pos) = out.find(marker) {
            let start = pos.saturating_sub(12);
            let end = (pos + marker.len() + 40).min(out.len());
            out.replace_range(start..end, "[redacted]");
        }
    }
    out
}

/// Network configuration from the Windows network profiles and IP helper API via .NET.
fn collect_network_config() -> Option<NetworkConfig> {
    let script = r#"
$ErrorActionPreference='SilentlyContinue'
$out = [ordered]@{}
$gw = $null
$route = Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Sort-Object RouteMetric | Select-Object -First 1
if ($route) { $gw = $route.NextHop }
$out.defaultGateway = $gw
$dns = @(Get-DnsClientServerAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object { $_.ServerAddresses } | Select-Object -ExpandProperty ServerAddresses -Unique)
$out.dns = $dns
$out.interfaces = @(Get-NetIPConfiguration -ErrorAction SilentlyContinue | ForEach-Object { [pscustomobject]@{ Name = $_.InterfaceAlias; IP = @($_.IPv4Address | ForEach-Object { $_.IPAddress }); Gateway = @($_.IPv4DefaultGateway | ForEach-Object { $_.NextHop }); Dns = @($_.DNSServer | Where-Object { $_.AddressFamily -eq 2 } | ForEach-Object { $_.ServerAddresses }); Up = ($_.NetAdapter.Status -eq 'Up') } })
$reach = $null
if ($gw) { $reach = (Test-Connection -ComputerName $gw -Count 1 -Quiet -ErrorAction SilentlyContinue) }
$out.reachable = $reach
[pscustomobject]$out | ConvertTo-Json -Depth 4 -Compress
"#;
    let v = ps(script, 15)?;
    let mut cfg = NetworkConfig::default();
    cfg.default_gateway = get_str(&v, "defaultGateway");
    cfg.dns_servers = get_string_list(&v, "dns");
    for i in json_array(v.get("interfaces").cloned().unwrap_or(Value::Null)) {
        let gw_list = get_string_list(&i, "Gateway");
        let dns_list = get_string_list(&i, "Dns");
        cfg.interfaces.push(NetworkInterfaceConfig {
            name: get_str(&i, "Name").unwrap_or_else(|| "Interface".into()),
            ip_addresses: get_string_list(&i, "IP"),
            gateway: gw_list.first().cloned(),
            dns_servers: dns_list,
            dhcp_enabled: None,
            up: get_bool(&i, "Up"),
        });
    }
    cfg.gateway_reachable = get_bool(&v, "reachable");
    Some(cfg)
}

// ---------------------------------------------------------------------------
// Live sampling
// ---------------------------------------------------------------------------

const SAMPLE_SCRIPT: &str = r#"
$out = [ordered]@{}
$zones = @(Get-CimInstance -Namespace root\wmi -ClassName MSAcpi_ThermalZoneTemperature | ForEach-Object { [double]$_.CurrentTemperature })
$out.zones = $zones
$util = 0.0
try {
  $engines = Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine | Where-Object { $_.Name -like '*engtype_3D' }
  if ($engines) { $util = ($engines | Measure-Object -Property UtilizationPercentage -Sum).Sum }
} catch {}
$out.gpuUtil = $util
$b = Get-CimInstance Win32_Battery | Select-Object -First 1
if ($b) { $out.battery = [pscustomobject]@{ charge = [double]$b.EstimatedChargeRemaining; status = [int]$b.BatteryStatus; rate = $b.EstimatedRunTime } }
[pscustomobject]$out | ConvertTo-Json -Depth 4 -Compress
"#;

#[derive(Clone)]
struct SlowCache {
    zones: Vec<f32>,
    gpu_util: Option<f32>,
    battery_charge: Option<f32>,
    battery_status: Option<String>,
    battery_time: Option<u32>,
}

static SLOW: Mutex<Option<SlowCache>> = Mutex::new(None);
static SAMPLER_STARTED: AtomicBool = AtomicBool::new(false);

/// Run the slow PowerShell sensor query (ACPI thermal zones, GPU engine, battery).
/// It takes about 5 seconds on a typical PC, so it runs on its own thread.
fn refresh_slow_cache() {
    let fresh = ps(SAMPLE_SCRIPT, 25).map(|v| {
        let zones: Vec<f32> = v
            .get("zones")
            .map(|z| match z {
                Value::Array(items) => items.iter().filter_map(|x| x.as_f64()).collect(),
                Value::Number(n) => vec![n.as_f64().unwrap_or(0.0)],
                _ => vec![],
            })
            .unwrap_or_default()
            .into_iter()
            .filter_map(thermal_zone_celsius)
            .collect();
        let gpu_util = get_f64(&v, "gpuUtil").map(|u| u.clamp(0.0, 100.0) as f32);
        let (charge, status, time) = match v.get("battery") {
            Some(b) if !b.is_null() => (
                get_f64(b, "charge").map(|c| c as f32),
                get_u64(b, "status").map(|s| battery_status_name(s).to_string()),
                get_u64(b, "rate").filter(|t| *t > 0 && *t < 100_000).map(|t| t as u32),
            ),
            _ => (None, None, None),
        };
        SlowCache { zones, gpu_util, battery_charge: charge, battery_status: status, battery_time: time }
    });
    if let Some(c) = fresh {
        if let Ok(mut guard) = SLOW.lock() {
            *guard = Some(c);
        }
    }
}

fn ensure_slow_sampler() {
    if SAMPLER_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| loop {
        refresh_slow_cache();
        std::thread::sleep(Duration::from_secs(4));
    });
}

pub fn sample_platform() -> PlatformSample {
    let mut sample = PlatformSample::default();
    // The slow sensors refresh in the background every few seconds; this call only reads the cache.
    ensure_slow_sampler();
    let cached: Option<SlowCache> = SLOW.lock().ok().and_then(|g| g.clone());
    if let Some(c) = cached {
        if let Some(t) = c.zones.iter().cloned().reduce(f32::max) {
            sample.cpu_temperature_c = Some(t);
            for (i, z) in c.zones.iter().enumerate() {
                sample.temperatures.push(SensorReading { label: format!("ACPI thermal zone {}", i + 1), value_c: *z });
            }
        }
        if let Some(u) = c.gpu_util {
            sample.gpu = Some(GpuSample {
                name: "GPU 3D engine".into(),
                utilization_percent: Some(if u <= 0.05 { 0.0 } else { u }),
                ..Default::default()
            });
        }
        sample.battery_percent = c.battery_charge;
        sample.battery_status = c.battery_status;
        sample.battery_time_remaining_min = c.battery_time;
    }
    sample
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_thermal_zone_kelvin() {
        // 3000 = 300.0 K = 26.85 C
        let c = thermal_zone_celsius(3000.0).unwrap();
        assert!((c - 26.85).abs() < 0.01);
        assert!(thermal_zone_celsius(100.0).is_none());
    }

    #[test]
    fn parses_link_speed() {
        assert_eq!(parse_link_speed("1 Gbps"), Some(1_000_000_000));
        assert_eq!(parse_link_speed("100 Mbps"), Some(100_000_000));
        assert_eq!(parse_link_speed("Unknown"), None);
    }

    #[test]
    fn scrubs_secret_markers() {
        let out = scrub_message("login failed password=hunter2 for user bob at 12:00 and then some more text");
        assert!(!out.contains("hunter2"));
        assert!(out.contains("[redacted]"));
    }

    #[test]
    fn decodes_monitor_name_bytes() {
        let v: Value = serde_json::from_str("[68,69,76,76,0]").unwrap();
        assert_eq!(decode_monitor_string(&v).as_deref(), Some("DELL"));
    }
}
