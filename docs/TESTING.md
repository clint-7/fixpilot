# FixPilot — Testing and Verification

This document records what is automated and what was actually verified in the build session (Windows, December 2026).

## Automated tests

### Frontend (Vitest) — `npm test`
`src/lib/format.test.ts` (9 tests):
- Byte/rate/uptime/frequency/temperature/link-speed formatting.
- Relative time, percent clamping, enum humanizing.
- `summarizeSamples`: empty input, averages/peaks/window, lowest available memory, swap and GPU peaks, throttle detection only with high temperature **and** low clock, battery values from hardware.

### Rust — `cargo test`
- `util`: JSON parsing with BOM/noise, single-object vs array handling, helper accessors.
- `diagnostics`: healthy machine has no findings; CPU overheat is critical + confirmed; low disk; SMART failure critical + confirmed; memory pressure; gateway down + 21 startup apps; battery degradation. All 13 rules run.
- `ai`: HTTPS/loopback base URL rules, embedded-credential rejection, secret/token/user-path redaction, default payload excludes host name/serials/UUID/MAC/IP/module part numbers, opt-in categories work while secrets remain scrubbed, payload shape validation, structured reply parsing (fenced JSON, confidence 0–1 scaling, severity normalization, non-JSON fallback, default limitation), response text extraction for all four provider formats.
- `storage`: Markdown export, HTML escaping, writing all three export formats.
- `benchmark`: storage benchmark runs and deletes its temp file, cancelled CPU/RAM benchmarks stop early, unknown kind is an error.
- `credentials`: unknown provider and malformed keys are rejected (no keyring access needed).
- `platform::parse_first_number`.
- `platform::windows`: thermal zone conversion, link-speed parsing, secret scrubbing, monitor name decoding.
- `platform::linux` (compiled and run on Linux): dmidecode memory parsing.
- `platform::macos` (compiled and run on macOS): resolution, `pmset -g batt`, `ioreg` battery health, `vm_stat`, thermal limit parsing.

### Not covered by automated tests
- Real HTTPS calls to OpenAI / Anthropic / Gemini / compatible endpoints (no credentials available in the build session).
- A real local Ollama request (server not installed in the build session).
- OS credential store round-trips (Windows Credential Manager, Keychain, Secret Service) — requires an interactive desktop session.
- WebGL GPU benchmark in a real WebView (not executed in the verification session).
- UI interaction tests (no browser/E2E runner in this project by design).
- Linux and macOS unit tests were **not executed** in the Windows session. The Linux and macOS source modules were compile-checked on Windows against the shared model and platform interface (a small temporary host crate), which found and fixed 9 type errors.

## Verification performed (Windows 11, December 2026)

Host: Windows 11 Home Single Language, AMD Ryzen 5 7235HS (4 cores / 8 threads), 11.7 GB DDR5-4800, NVIDIA GeForce RTX 3050 6GB Laptop GPU, Micron 512 GB NVMe, 78% battery. GNU Rust toolchain (`stable-x86_64-pc-windows-gnu`) with MinGW-w64, because Visual Studio Build Tools were not available.

| Check | Result |
| --- | --- |
| `npm run typecheck` | Passed (0 errors) |
| `npm test` | 9 / 9 passed |
| `npm run build` | Passed (`dist/` built) |
| `cargo check` | Passed |
| `cargo test` | 30 / 30 passed (3 doc-test targets with 0 tests) |
| Linux/macOS module compile check | Passed after 9 fixes |
| PowerShell hardware/system/sample scripts run directly | All three returned valid JSON |
| `npx tauri build --no-bundle` (release exe) | Passed: `fixpilot.exe`, about 5.6 MB |
| Installer bundling (MSI/NSIS) | Not run in this session |
| Linux / macOS builds and runtime | Not run in this session (Windows host). CI workflow and docs provided. |

### Runtime checks in the built Windows app

- The app window opened (1400 × 932). Overview showed real data: host name, Windows 11, AMD Ryzen 5 7235HS at 3.20 GHz, 4 cores / 8 threads, 11.7 GB DDR5 4800 MHz, NVIDIA GeForce RTX 3050 with driver 32.0.16.2101, Micron MTFDKCD512QFM 476.9 GB with 89.1 GB free, battery 78%, live CPU/RAM/GPU values and session charts. Live samples arrived about every 1.7 s.
- CPU temperature showed “Not available” with “No temperature sensor found” and the hardware data-limit notes. ACPI thermal zone access is denied to standard users on this laptop. No value was invented.
- Hardware page showed CPU details (socket FP7, 2.0 MB L2, 8.0 MB L3, processor ID) and data-limit notes.
- **Diagnostics scan:** 13 checks ran, 3 findings, report saved to `reports.json`: `repeated-system-errors` (warning, confirmed, 80%, 5 evidence items, 3 actions), `high-cpu-usage` (warning, warning, 75%, 6 evidence items, 3 actions), `startup-apps` (info, potential, 55%). The Diagnostics page showed counts, groups and full evidence/actions.
- **AI Assistant page:** no key saved state, category switches and the data-path note rendered.
- **Measured PowerShell times on this machine** (while compiling): hardware script about 41 s, system script about 28 s, sample script about 4.5–5.6 s per call. Timeouts were raised to 120 s / 90 s. The slow sample sensors (ACPI zones, GPU engine, battery) now run on a background thread so the live loop does not block.
- **Bugs found during runtime checks and fixed:** network activity showed since-boot totals instead of per-interval deltas; AI category switches for storage, processes, startup apps and system errors were on by default while the UI said they are off (now all optional categories default to off).
- **Not verified in the running app:** Settings page controls, benchmarks (CPU/RAM/storage/GPU), report export dialogs, Light theme, AI key save/test, AI requests, reset controls, window resize.

## Manual test plan for each platform

Run this on a clean machine for every release.

1. **Start offline** (disconnect network). Overview must load hardware and run Diagnostics with no errors.
2. **Hardware page:** every component either shows a value or “Not available” plus a data-limit note. No placeholder numbers.
3. **Monitoring:** values update at the selected interval; current/peak/average match the charts; Pause stops sampling; hiding the window pauses sampling; Clear empties history.
4. **Diagnostics:** run a scan; confirm `checks run = 13`; check that findings list evidence, causes, actions, confidence, component and time; confirm the scan appears in Reports.
5. **Storage:** capacity/free numbers match the OS; SMART/health shows “Health unknown” when not exposed rather than “Healthy”.
6. **Operating System:** processes, startup apps, services and errors match the OS tools; gateway check reflects the local router.
7. **Benchmarks:** start each test, confirm the warning dialog, stop one early and check it is marked “Stopped early”; storage temp file is removed.
8. **AI configuration:** save a key, confirm it appears only as “Key saved”, delete it, test connection for each provider; start Ollama and test local connection and model list.
9. **AI workflow:** prepare a payload; confirm excluded categories do not appear in the JSON; confirm a startup command containing a user path or token is scrubbed; confirm the send button stays disabled until the checkbox is ticked; send; confirm the answer is structured and history is only saved when enabled.
10. **Credential security:** open the settings file and confirm no key is present; check Windows Credential Manager / Keychain / Secret Service for `com.fixpilot.desktop`; deleting the key removes it.
11. **Reports:** export JSON, Markdown and HTML; open each; delete one report; clear all history in Settings.
12. **Error handling:** deny network access or use a wrong key and confirm clear error messages; disconnect a drive/sensor and rescan; resize the window down to the minimum size and check navigation.
13. **Offline:** repeat steps 1–6 with no network.
