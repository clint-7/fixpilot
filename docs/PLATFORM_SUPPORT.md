# FixPilot — Platform Support and Limitations

FixPilot uses one shared normalized interface (`src-tauri/src/model.rs`) and **separate native modules** for each operating system (`src-tauri/src/platform/`). No single OS implementation is reused for another platform. Missing permissions, unsupported hardware and missing sensors are handled explicitly: values stay `null` and a human-readable note is added to `dataGaps`.

## Summary

| Capability | Windows 10/11 | Linux (Ubuntu, Mint, Fedora) | macOS 13+ |
| --- | --- | --- | --- |
| CPU model, cores, threads | CIM `Win32_Processor` + sysinfo | `/proc/cpuinfo`, `cpufreq` | `sysctl`, `system_profiler` |
| CPU frequency | sysinfo + CIM | `cpufreq` sysfs | `sysctl hw.cpufrequency*` (Intel) / sysinfo |
| CPU temperature | ACPI thermal zones (`MSAcpi_ThermalZoneTemperature`) | `hwmon` (`coretemp`, `k10temp`, …) and `thermal_zone` | Not available to user programs |
| CPU power | Not exposed | RAPL `energy_uj` delta or `hwmon` `power*_average` | Not available |
| GPU model / memory | CIM `Win32_VideoController`, registry `qwMemorySize` | `lspci`, DRM sysfs, `nvidia-smi` | `system_profiler SPDisplaysDataType` |
| GPU utilization | `GPU Engine` performance counter (3D engines) | `nvidia-smi`, `gpu_busy_percent` (AMD/Intel where present) | `ioreg IOAccelerator` `Device Utilization %` |
| GPU temperature / clocks / power | Not standard (vendor APIs need vendor SDKs) | NVIDIA via `nvidia-smi`; AMD via `hwmon`/DPM sysfs | Not available |
| Memory totals | sysinfo | sysinfo + `/proc/meminfo` swap | sysinfo + `vm_stat` + `vm.swapusage` |
| Memory modules | CIM `Win32_PhysicalMemory` | `dmidecode -t memory` (often needs root) | `system_profiler SPMemoryDataType` (Apple silicon: unified memory note) |
| Motherboard / BIOS | CIM `Win32_BaseBoard`, `Win32_BIOS`, `Win32_ComputerSystemProduct`, registry `PEFirmwareType` | `/sys/class/dmi/id/*` | `system_profiler SPHardwareDataType`, `/sys` equivalents via `sysctl hw.model` |
| Storage list / capacity / free | `Get-PhysicalDisk`, `Get-Partition`, `Get-Volume` | `lsblk`, `df`, sysfs | `system_profiler SPStorageDataType`, `diskutil info` |
| SMART / health | `Get-StorageReliabilityCounter` (temp, wear, errors, power-on hours), `MSStorageDriver_FailurePredictStatus` | `nvme smart-log --output-format=json` (NVMe), `smartctl -j -a` (SATA) when installed and permitted | `diskutil info` SMART status; `smartctl` not bundled |
| Display resolution / refresh | CIM video controller, `WmiMonitorID` | DRM `modes` + EDID timing, `xrandr` when available | `system_profiler` `_spdisplays_resolution` |
| Audio devices | CIM `Win32_SoundDevice` | `/proc/asound/cards` | `system_profiler SPAudioDataType` |
| Network adapters | `Get-NetAdapter`, `Win32_NetworkAdapterConfiguration`, `Get-NetIPConfiguration` | sysfs + `ip` + `/etc/resolv.conf` | `networksetup`, `ifconfig`, `netstat`, `route`, `scutil` |
| Battery | CIM `Win32_Battery` + `root\wmi` capacity/cycle classes | `/sys/class/power_supply/BAT*` | `ioreg AppleSmartBattery`, `pmset -g batt` |
| Fans | CIM `Win32_Fan` (RPM rarely exposed) | `hwmon fan*_input` | Not available without SMC tools |
| Drivers | `Win32_PnPSignedDriver`, `Get-PnpDevice` error codes | `/proc/modules` (kernel modules), kernel log hints | `systemextensionsctl`, `kmutil showloaded` |
| Startup apps | CIM `Win32_StartupCommand` | XDG autostart `.desktop` files | System Events login items, LaunchAgents/Daemons |
| Background services | CIM `Win32_Service` (auto start) | `systemctl list-unit-files` / `list-units` | `launchctl list` (third-party only) |
| System errors | `System` event log, levels 1–2, last 7 days | `journalctl -p 3 -b -o json` | `log show --last 30m` error/fault |
| Power configuration | `powercfg /getactivescheme` | `powerprofilesctl`, ACPI platform profile, AC online, charge limit | `pmset -g custom`, `pmset -g therm` |
| Latency probe | `Test-Connection` (1 ping) | `ping -c 1 -W 1 <gateway>` | `ping -c 1 -W 1000 <gateway>` |

## Windows specifics

- Hardware queries use one batched PowerShell script with CIM/WMI, the Storage module and the registry. On the test laptop the first hardware scan took about 40 seconds (measured while compiling) and the system scan about 28 seconds. Results are cached for 30 seconds (60 seconds for system data) unless you press **Rescan**. The Overview page shows shared CPU, RAM, disk and network values immediately while the first native scan runs.
- Slow live sensor values (ACPI thermal zones, GPU 3D engine utilization, battery) take about 5 seconds per PowerShell call, so they are collected by a background thread and cached. The live sample call only reads the cache and never waits for PowerShell.
- `Win32_VideoController.AdapterRAM` is a 32-bit field that saturates near 4 GB. FixPilot ignores saturated values and prefers the registry `HardwareInformation.qwMemorySize` value.
- PowerShell is part of Windows. The helper processes run hidden (no console window). If PowerShell is blocked by policy, hardware and system pages show a clear error and the shared CPU/RAM/disk/network values still work.
- Per-core temperatures, fan RPM and full SMART tables need vendor tools or admin rights; they are intentionally not shown instead of guessed.

## Linux specifics

- No root rights are needed for monitoring. `dmidecode`, `smartctl`, `nvme`, `journalctl` (without journal group) simply fail silently and produce explanatory `dataGaps`.
- `lspci`, `lsblk`, `ip`, `df`, `ping` are expected from base packages; their absence is handled.
- Kernel module list is used as the "installed drivers" list. Device error hints come from kernel messages in the journal.
- `/sys/class/drm` EDID parsing is implemented in-house (name, preferred timing). Refresh rate comes from EDID when available and is refined by `xrandr` on X11 sessions; Wayland sessions may lack refresh rate.
- ARM single-board computers: CPU data is read from `/proc/cpuinfo` and `thermal_zone`; GPU data may be limited.

## macOS specifics

- No administrator rights are needed. `system_profiler` JSON is the primary source for hardware.
- Apple silicon: CPU/GPU temperature, fans, clocks and power are not available to normal user apps, and `powermetrics` needs root — FixPilot does not ask for root and leaves these values empty.
- `log show` can be slow or restricted; it is limited to the last 30 minutes and a 12-second timeout, and failures are listed as data limits.
- `osascript` login-item lookup can require Automation permission; if it is denied the LaunchAgents folders are still listed.
- Battery capacity values from `ioreg` (mAh) are converted to mWh with the reported voltage so units match other platforms.

## Unsupported systems

On any other operating system the crate compiles an `unsupported.rs` fallback that exposes only cross-platform basics (CPU model, cores, memory totals) and states clearly that the platform is not supported.

## Verification status

- **Windows:** built and run on Windows 11 with the GNU Rust toolchain in December 2026. See `docs/TESTING.md` for what was observed in the running app.
- **Linux:** module written against sysfs/procfs and standard user-space tools. Its parsers (dmidecode memory, journal JSON, EDID, hwmon) include unit tests that run when `cargo test` is executed on Linux. It was **not** runtime-tested inside this Windows session. Build with `npm run tauri build` on Ubuntu 22.04/24.04, Linux Mint or Fedora and run the test plan in `docs/TESTING.md`.
- **macOS:** module written against sysctl/system_profiler/ioreg/pmset. Unit tests for resolution, `pmset`, `ioreg` battery and `vm_stat` parsing run on macOS. It was **not** runtime-tested inside this Windows session. Build on macOS 13+ with Xcode Command Line Tools.

FixPilot does not claim verified runtime support for a platform until it has been built and tested there.
