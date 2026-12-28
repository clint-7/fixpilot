# FixPilot — Privacy and Data Handling

FixPilot is local-first. It needs no account, no FixPilot server and no internet connection for core features.

## What stays on this computer

- Hardware and system scans.
- Live monitoring samples (memory only, current session; not written to disk).
- Diagnostic scans and reports (`reports.json`, max 100 entries).
- Benchmark results (`benchmarks.json`, max 60 entries).
- Settings (`settings.json`).
- AI analyses (`ai_history.json`, max 60 entries) — **only** when “Save AI analysis history” is on and you request an analysis.
- Exported reports, only in folders you choose or in the FixPilot `exports` folder.

## What FixPilot never does

- No analytics, telemetry, crash reporting or advertising.
- No account registration, login or cloud synchronization.
- No automatic upload of reports, scans or logs.
- No background AI requests. A request is made only after you review the payload and tick the confirmation box and press send.
- No cloud proxy. Requests go directly from the desktop app to the provider you configure, or to your local Ollama server.
- No registry edits, driver installs, service changes, file deletions or automatic repairs — by the app or by the AI.

## Credentials

| Item | How it is protected |
| --- | --- |
| API keys | Stored with the `keyring` crate in Windows Credential Manager, macOS Keychain or Linux Secret Service (D-Bus). Service name `com.fixpilot.desktop`, account `ai-api-key:<provider>`. |
| Settings file | Contains provider, model, base URL, temperature, max tokens and the save-history flag. **Never** a key. |
| UI | Keys are write-only: the UI can check whether a key exists, save a new one and delete it. A saved key is never returned to the frontend. |
| Logs/errors | Provider errors are shown in the UI and are not written to disk with the key. |
| Base URL | Must be HTTPS for remote providers. HTTP is accepted only for `127.0.0.1`, `localhost` and `[::1]`. User names and passwords inside URLs are rejected. |

Disconnect and deletion: **Settings → AI provider → Delete key** removes one provider's key; **Privacy & data → Delete all saved API keys** removes all FixPilot keys from the credential store.

## What is sent to an AI provider

You decide. The payload is built from a **whitelist** of fields and is displayed in full in the AI Assistant before sending.

Always included (when hardware/diagnostics exist):
- CPU, GPU, memory totals, motherboard, displays, audio devices, battery, fans, sensors, connected device classes, data-limit notes.
- Diagnostic findings (title, rule id, severity, classification, component, description, evidence, possible causes, recommended actions, confidence, timestamp).
- Monitoring summary for the session (averages, peaks, sample counts).
- OS name, version, kernel, architecture and uptime; driver list (first 30) and device error codes; power configuration summary.

Off by default, opt-in one by one:
- Memory module details (slots, part numbers, speeds).
- Storage devices and health.
- Running processes (top 15: name, PID, CPU, memory).
- Startup applications (names, commands).
- Background services (first 40).
- Recent system errors (first 15, shortened).
- Network adapters and network configuration (MAC, IP, gateway, DNS).
- Computer host name.
- Hardware identifiers (firmware UUID, processor ID).

Always excluded unless you enable the category: host name, UUID, processor ID, MAC/IP addresses, network configuration, memory part numbers.

Always excluded and not even collected for sharing: API keys, passwords, authentication tokens, private documents, user files, browser data, clipboard, keystrokes, screen contents.

Always scrubbed from free text (error messages, commands) even when the category is included:
- Provider key patterns (`sk-…`, `sk-proj-…`, `sk-ant-…`, `AIza…`, `ghp_…`, `xoxb-…`, `AKIA…`, and similar).
- `Bearer <token>` values.
- `password=`, `passwd=`, `pwd=`, `api_key=`, `apikey=`, `token=`, `access_token=`, `secret=` values.
- User names in file paths: `C:\Users\<name>`, `/home/<name>`, `/Users/<name>` become `[user]`.

The payload text is scrubbed again immediately before the HTTPS request as defense in depth.

## Local AI (Ollama)

When the provider is **Ollama**, the request goes to the local address (default `http://127.0.0.1:11434`). Diagnostic data stays on the computer. The UI marks the connection as **Local model · data stays on this computer** and the confirmation dialog says the same. If you type a non-local Ollama URL, the normal HTTPS/loopback rules apply and the connection is still shown as Ollama; do not use a remote address if you need data to stay local.

## AI limits and safety

- The AI response is validated and shown with facts and hypotheses separated. Messages that are not structured JSON are shown raw and marked unverified.
- AI analysis is advisory. It cannot execute commands, change settings, edit the registry, install drivers, delete files, disable services or repair the computer.
- The AI's severity is its own opinion. FixPilot's confirmed/warning/potential classification comes only from local rules and evidence.

## Deleting your data

- Delete one report or AI analysis from the **Reports** page.
- Clear everything in **Settings → Privacy & data**: scan history, AI history, benchmark results, settings, saved API keys.
- Removing the app data folder (`com.fixpilot.desktop`) removes all remaining local files; reset in the app already empties the JSON files.
