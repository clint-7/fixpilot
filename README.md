# FixPilot

**Your computer. Fully understood.**

FixPilot is a standalone, local-first desktop application for computer hardware intelligence, live performance monitoring and evidence-based troubleshooting. It runs on Windows 10/11, Ubuntu, Linux Mint, Fedora and macOS 13 or newer.

- No website, no account, no registration, no login.
- No cloud database, no backend, no telemetry, no analytics, no advertising.
- Core diagnostics work fully offline.
- AI is optional. You connect your own provider, review the exact data, and confirm before anything is sent.

Built with **Tauri 2**, **Rust**, **React**, **TypeScript** and **Tailwind CSS**, with separate native diagnostic modules for Windows, Linux and macOS.

![FixPilot Overview page](docs/overview.png)

*The Overview page with live CPU and memory graphs. The preview below animates a few seconds of live monitoring:*

![FixPilot Overview animation](docs/overview.gif)

## Download FixPilot 1.0.0

All installers are on the [v1.0.0 release page](https://github.com/clint-7/fixpilot/releases/tag/v1.0.0).

| Platform | Installer |
| --- | --- |
| Windows 10/11 (x64) | [FixPilot_1.0.0_x64-setup.exe](https://github.com/clint-7/fixpilot/releases/download/v1.0.0/FixPilot_1.0.0_x64-setup.exe) (recommended) or [.msi](https://github.com/clint-7/fixpilot/releases/download/v1.0.0/FixPilot_1.0.0_x64_en-US.msi) |
| Ubuntu, Linux Mint, Fedora | [.deb](https://github.com/clint-7/fixpilot/releases/download/v1.0.0/FixPilot_1.0.0_amd64.deb), [.rpm](https://github.com/clint-7/fixpilot/releases/download/v1.0.0/FixPilot-1.0.0-1.x86_64.rpm) or [AppImage](https://github.com/clint-7/fixpilot/releases/download/v1.0.0/FixPilot_1.0.0_amd64.AppImage) |
| macOS 13+ (Apple silicon) | [FixPilot_1.0.0_aarch64.dmg](https://github.com/clint-7/fixpilot/releases/download/v1.0.0/FixPilot_1.0.0_aarch64.dmg) |
| macOS 13+ (Intel) | [FixPilot_1.0.0_x64.dmg](https://github.com/clint-7/fixpilot/releases/download/v1.0.0/FixPilot_1.0.0_x64.dmg) |

The installers are not code-signed. Windows SmartScreen and macOS Gatekeeper may ask you to confirm that you trust the file.

---

## 1. What FixPilot does

| Area | What you get |
| --- | --- |
| **Hardware** | CPU, GPU, memory (with modules, speed, type, channels where exposed), motherboard, BIOS/UEFI, storage, displays, audio, network adapters, battery, fans, sensors and connected devices. Missing data is shown as “Not available” and is never invented. |
| **Live monitoring** | CPU per-core and total, RAM and swap, GPU activity, disk read/write, network traffic, temperatures, fan speeds, power, clock speeds and battery. Session history with current, peak and average values. Configurable 1–10 s sampling. Pauses when the window is hidden. |
| **System intelligence** | OS and kernel, drivers and device error codes, running processes, startup apps, background services, recent system errors, power configuration, network configuration and hardware interfaces. |
| **Diagnostics** | 13 local rules with evidence, possible causes, confidence, recommended actions, component and timestamp. Findings are grouped as **confirmed problems**, **warnings** and **potential problems**. Rules without data stay silent and list their limits. |
| **Benchmarks (optional)** | CPU, RAM, storage (native Rust) and GPU (WebGL). Short, non-destructive, confirm-before-start, stoppable. Results include duration and test conditions. |
| **AI Assistant (optional)** | OpenAI, Anthropic, Google Gemini, OpenAI-compatible endpoints and local Ollama. Shows the exact payload, lets you exclude sensitive categories, and sends only after explicit confirmation. AI output separates facts from hypotheses and cannot execute actions. |
| **Reports** | Every diagnostic scan is saved locally. Export as JSON, Markdown or HTML. Delete individual items or clear history. |
| **Settings** | Light/dark/system theme, sampling interval, AI provider and model, secure credential controls, privacy and data reset controls. |

---

## 2. Quick start (development)

Requirements: Node.js 20+, npm, Rust (stable), and the system dependencies for Tauri 2 (see section 4).

```bash
cd fixpilot
npm install
npm run tauri dev
```

Other commands:

```bash
npm run typecheck      # TypeScript check
npm test               # frontend unit tests (Vitest)
npm run build          # typecheck + production frontend build
cd src-tauri && cargo test      # Rust unit tests
cd src-tauri && cargo check     # Rust compile check
```

> **Important for Windows users:** keep the project path free of spaces (for example `C:\dev\fixpilot`). The Windows resource compiler used by Tauri fails when the build folder path contains a space (such as `...\project 2\fixpilot`). If you must build in such a path, set `CARGO_TARGET_DIR` to a folder without spaces — but some toolchains still need a space-free project path.

---

## 3. Build and package

```bash
npm run tauri build
```

Artifacts:

- **Windows:** `src-tauri/target/release/bundle/msi/FixPilot_1.0.0_x64_en-US.msi` and `nsis/FixPilot_1.0.0_x64-setup.exe`
- **Linux:** `.deb` and `.rpm` in `src-tauri/target/release/bundle/`
- **macOS:** `FixPilot_1.0.0_aarch64.dmg` / `x64.dmg` and `.app` in `src-tauri/target/release/bundle/`

### GitHub release workflow

`.github/workflows/release.yml` builds Windows (MSVC), Linux (Ubuntu 22.04) and macOS (Apple silicon + Intel) installers when you push a tag such as `v1.0.0`, and attaches them to a draft GitHub Release. No cloud service is needed to run FixPilot; GitHub is used only to publish installers.

```bash
git tag v1.0.0
git push origin v1.0.0
```

The workflow uses the standard Tauri MSVC toolchain. The local GNU-toolchain workaround described in section 4 is only for machines without Visual Studio C++ build tools and is not used in CI.

---

## 4. Platform requirements and how data is read

### Windows 10 / 11 (x64, ARM64)
- **Build:** Rust (MSVC toolchain), Visual Studio 2022 Build Tools (“Desktop development with C++”), WebView2 Runtime (preinstalled on Windows 11 and current Windows 10).
  - If you cannot install Visual Studio, the `x86_64-pc-windows-gnu` Rust target with a MinGW-w64 toolchain (for example w64devkit) also works. That is how this build was verified on the development machine.
- **Runtime data:** CIM/WMI queries through Windows PowerShell (CPU, GPU, memory modules, board, BIOS, physical disks, reliability counters, monitors, audio, network, battery, thermal zones), the Storage module, `powercfg`, Win32 performance counters (GPU 3D engine utilization) and the `System` event log. CPU, RAM, disk and network counters come from the shared sysinfo layer.
- **Not available without vendor tools or admin rights:** per-core CPU temperature (only ACPI thermal zones are standard), GPU temperature/clocks/power, fan RPM, NVMe media-error counters, full SMART attribute tables.

### Ubuntu / Linux Mint / Fedora
- **Build:** Rust, `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev` (or `libappindicator-gtk3-devel` on Fedora), `librsvg2-dev`, `build-essential` / `gcc`, `patchelf`, `libssl-dev`.
- **Runtime data:** `/proc` and `/sys` (cpuinfo, meminfo, hwmon, thermal zones, DRM/EDID, power_supply, nvme, DMI, network), plus optional tools when installed: `lspci`, `lsblk`, `df`, `ip`, `ping`, `nvidia-smi`, `dmidecode`, `smartctl`, `nvme`, `journalctl`, `systemctl`, `powerprofilesctl`, `xrandr`.
- **Not available without admin rights or extra packages:** memory module details (`dmidecode`), SATA/NVMe SMART (`smartmontools` / `nvme-cli` often need root), journal errors (user must be in `systemd-journal` group), RAPL CPU power counters on some kernels.

### macOS 13 or newer (Apple silicon and Intel)
- **Build:** Xcode Command Line Tools, Rust.
- **Runtime data:** `sysctl`, `system_profiler`, `ioreg`, `pmset`, `vm_stat`, `diskutil`, `networksetup`, `netstat`, `ipconfig`, `route`, `scutil`, `ping`, `sw_vers`, `uname`, `launchctl`, `kmutil`, `systemextensionsctl`, `log show`.
- **Not available to normal user programs:** CPU/GPU temperature, fan speeds, CPU/GPU power and GPU clocks. Apple silicon uses unified memory without removable modules.

Full details and limitations: [`docs/PLATFORM_SUPPORT.md`](docs/PLATFORM_SUPPORT.md).

---

## 5. AI providers (optional)

Configure in **Settings → AI provider**:

| Provider | Key needed | Default endpoint | Notes |
| --- | --- | --- | --- |
| OpenAI | Yes | `https://api.openai.com/v1` | JSON response mode requested. |
| Anthropic | Yes | `https://api.anthropic.com` | Uses the Messages API. |
| Google Gemini | Yes | `https://generativelanguage.googleapis.com` | Uses `generateContent` with JSON output. |
| OpenAI-compatible | Yes | *you provide* | Any server with `/chat/completions` and `/models`. HTTPS required except localhost. |
| Ollama (local) | No | `http://127.0.0.1:11434` | Runs on your computer. Data stays local. |

How it works:

1. You press **Prepare what will be shared**. FixPilot builds a whitelisted JSON payload from the last scan and shows it in full.
2. Sensitive categories (host name, serials/UUID, network details, processes, startup apps, services, system errors, memory modules, storage) are **off by default** and can be enabled one by one.
3. You tick the confirmation box. Only then does FixPilot send the payload directly from the desktop app to your provider over HTTPS.
4. The reply is validated into a structured analysis: problem identification, severity, facts, hypotheses, evidence, possible root causes, confidence, additional tests, safe troubleshooting steps, documentation, limitations and uncertainties.
5. History is saved locally **only** when you enable “Save AI analysis history”. It is off by default.

Security rules enforced in code (`src-tauri/src/ai.rs`):

- External endpoints must use HTTPS. Plain HTTP is accepted only for loopback addresses.
- Base URLs with embedded user names or passwords are rejected.
- Keys, bearer tokens, `password=`/`token=`/`secret=` patterns and user names in file paths (`C:\Users\<name>`, `/home/<name>`, `/Users/<name>`) are redacted from free text before sending, even when the category is included.
- API keys are stored only in Windows Credential Manager, macOS Keychain, or Linux Secret Service. They are never returned to the UI, never written to settings files and never sent in the payload.
- The AI cannot execute commands, modify settings, install drivers or change the system. FixPilot has no cloud proxy.

---

## 6. Diagnostic rules

All rules are pure functions in `src-tauri/src/diagnostics.rs` and run locally.

| Rule | What it checks | Classification |
| --- | --- | --- |
| `cpu-temperature` | Peak CPU temperature ≥ 85 °C warning, ≥ 95 °C critical | confirmed |
| `gpu-temperature` | Peak GPU temperature ≥ 82 °C warning, ≥ 92 °C critical | confirmed |
| `thermal-throttling` | High temperature plus clock below 70% of rated maximum, or reported throttle flag | potential |
| `high-cpu-usage` | Average CPU ≥ 80% or 3+ samples above 90% | warning |
| `memory-pressure` | Peak memory ≥ 88% / low available memory / swap ≥ 60% (≥ 95% is critical) | warning / confirmed |
| `low-disk-space` | Free space < 15% info, < 10% warning, < 5% or < 2 GB critical | confirmed / warning / potential |
| `storage-health` | SMART failure or failure prediction, heavy wear, media errors, drive temperature ≥ 70 °C, I/O error counters | confirmed / warning / potential |
| `driver-errors` | Device error codes (Windows Problem code, kernel log hints on Linux) | confirmed |
| `repeated-system-errors` | 3+ error events, or 3+ from the same source | confirmed / warning / potential |
| `battery-degradation` | Full-charge capacity < 80% of design (info) or < 60% (warning), or high cycle count | confirmed / potential |
| `network-connectivity` | Default gateway ping failure or no active interface | confirmed / potential |
| `startup-apps` | > 12 enabled startup entries (info), > 20 (warning) | warning / potential |
| `abnormal-readings` | Implausibly low CPU temp, 0 RPM fan while hot, mismatched memory speeds, 30+ days uptime | potential |

See [`docs/TESTING.md`](docs/TESTING.md) for what was actually run and verified.

---

## 7. Local data and privacy

| File | Location | Content |
| --- | --- | --- |
| `settings.json` | app config folder | Theme, sampling interval, AI provider/model/base URL/limits, save-history flag. **No keys.** |
| `reports.json` | app data folder | Diagnostic reports and scan history (max 100) |
| `ai_history.json` | app data folder | Saved AI analyses (max 60), only if enabled |
| `benchmarks.json` | app data folder | Benchmark results (max 60) |
| `exports/` | app data folder | Default export target when no destination is chosen |

Typical folders:

- Windows: `%APPDATA%\com.fixpilot.desktop` (config) and `%LOCALAPPDATA%\com.fixpilot.desktop` (data)
- Linux: `~/.config/com.fixpilot.desktop` and `~/.local/share/com.fixpilot.desktop`
- macOS: `~/Library/Application Support/com.fixpilot.desktop`

The exact paths are shown in **Settings → Privacy & data**. All data controls are there: clear scan history, clear AI history, clear benchmark results, delete all saved API keys, reset settings, reset application data (with an explicit credentials option).

More: [`docs/PRIVACY.md`](docs/PRIVACY.md).

---

## 8. Project structure

```
fixpilot/
├─ src/                          React + TypeScript frontend
│  ├─ pages/                     10 pages (Overview … Settings)
│  ├─ components/                UI primitives, SVG charts, finding cards, AI view
│  ├─ state/AppContext.tsx       Settings, hardware/system caches, monitoring loop
│  ├─ lib/                       API wrappers, formatting, summary, GPU benchmark
│  └─ types.ts                   Types mirrored from the Rust model
├─ src-tauri/
│  ├─ src/
│  │  ├─ model.rs                Normalized data model (serde camelCase)
│  │  ├─ platform/               mod.rs + windows.rs + linux.rs + macos.rs + unsupported.rs
│  │  ├─ monitor.rs              Shared live sampling (sysinfo + native sensors)
│  │  ├─ diagnostics.rs          13-rule diagnostic engine + tests
│  │  ├─ ai.rs                   Provider abstraction, payload builder, redaction, parsing + tests
│  │  ├─ credentials.rs          OS credential store wrapper
│  │  ├─ storage.rs              Atomic JSON files, report export + tests
│  │  ├─ benchmark.rs            CPU / RAM / storage benchmarks + tests
│  │  ├─ state.rs                App state, caches, persistence, reset
│  │  ├─ util.rs                 Command runner with timeout, JSON helpers + tests
│  │  └─ lib.rs                  Tauri commands and app setup
│  ├─ capabilities/default.json  Only core defaults + dialog save permission
│  ├─ tauri.conf.json            Window, CSP, bundle metadata
│  └─ icons/                     Generated app icons
├─ docs/                         Platform support, troubleshooting, privacy, testing
├─ scripts/gen-icon.mjs          Icon generator (no dependencies)
└─ .github/workflows/release.yml Cross-platform release build
```

---

## 9. Documentation

- [`docs/PLATFORM_SUPPORT.md`](docs/PLATFORM_SUPPORT.md) — platform modules, data sources, limitations and test status
- [`docs/TROUBLESHOOTING.md`](docs/TROUBLESHOOTING.md) — build and runtime troubleshooting
- [`docs/PRIVACY.md`](docs/PRIVACY.md) — data flow, credential storage, what is sent to AI
- [`docs/TESTING.md`](docs/TESTING.md) — automated tests and verification status

## 10. License

MIT.
