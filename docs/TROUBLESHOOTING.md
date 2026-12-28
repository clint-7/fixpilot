# FixPilot — Troubleshooting

## Build problems

### "The build folder path contains a space" / `windres: preprocessing failed` / `cc1.exe: No such file or directory`
The Windows resource compiler used by Tauri cannot handle spaces in the build output path.

- Put the project in a path without spaces, for example `C:\dev\fixpilot`, **or**
- Set a target folder without spaces: `set CARGO_TARGET_DIR=C:\fixpilot-target` before `npm run tauri build`.

The same applies to OneDrive-synced folders; building from a local path such as `C:\dev\fixpilot` is more reliable and faster.

### `cargo` or `rustc` is not found
Install Rust from https://rustup.rs and open a new terminal. On Windows, also install **Visual Studio 2022 Build Tools** with “Desktop development with C++”. If admin rights are not available, install the GNU Rust target instead:

```bash
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup default stable-x86_64-pc-windows-gnu
```

and put a MinGW-w64 toolchain (for example w64devkit) on `PATH`, with `CC_x86_64_pc_windows_gnu=gcc` and `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=gcc`.
Some MinGW builds do not ship `libgcc_eh.a`; Rust's GNU target asks for it. Copying `libgcc.a` to `libgcc_eh.a` in the compiler's library folder fixes the “cannot find `-lgcc_eh`” link error.

### Linux: missing `webkit2gtk-4.1` / `gdk-3.0` / `ayatana-appindicator3`
Install the Tauri 2 system dependencies:

- **Ubuntu / Linux Mint:** `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev patchelf`
- **Fedora:** `sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel patchelf gcc gcc-c++ make`

### macOS: linker or SDK errors
Install Xcode Command Line Tools: `xcode-select --install`. Use macOS 13 or newer.

### Frontend: `esbuild` or `vite` fails to start
Delete `node_modules` and `package-lock.json`, then run `npm install` again. Some npm versions block install scripts; approve `esbuild` if npm asks (`npm install-scripts approve esbuild`).

## Runtime problems

### A page says "Not available" for temperatures, fans or GPU clocks
That is expected on many computers. Normal user programs cannot read every sensor. Open **Hardware → Data limits** or **Diagnostics → Checks that could not run** to see which interface is missing on your machine. FixPilot will not estimate or invent a value.

### Windows: hardware scan is slow or shows "Windows hardware query did not return data"
- The first scan runs several CIM queries. On some laptops it takes 30–45 seconds. Later scans use the cache; press **Rescan hardware** to force a fresh scan.
- If PowerShell is blocked by policy, the system page reports the error and FixPilot uses only shared counters (CPU, RAM, disk, network).
- NVIDIA / AMD per-GPU data needs the vendor tool or driver control panel. Install the latest driver from the manufacturer.

### Linux: SMART or memory module details are empty
- Install `smartmontools` (`smartctl`) and `nvme-cli`. Many drives still need root for SMART; FixPilot deliberately does not request elevation. Run `sudo smartctl -a /dev/sda` yourself to check the drive.
- Memory modules come from `dmidecode -t memory`, which needs root on most distributions.
- Journal errors need membership in the `systemd-journal` group (`sudo usermod -aG systemd-journal $USER`, then sign out and in).

### macOS: no temperatures, fans or power values
macOS does not expose these sensors to normal apps, especially on Apple silicon. FixPilot does not request administrator rights for normal monitoring.

### Live monitoring does not move
- Press the status chip in the top bar or the **Pause/Resume** button on the Monitoring page.
- Monitoring pauses automatically when the window is hidden.
- Check the sampling interval in **Settings → Monitoring** (1–10 seconds).
- On Windows the slow sensors (ACPI temperature, GPU use, battery) refresh in the background about every 9 seconds (a 4-second pause after each refresh); CPU, memory, disk and network values update every sample.

### Network finding says "Default gateway is not reachable" but the internet works
Some routers block ping (ICMP). The check is a local reachability probe. If pages load normally, ignore this warning — it is classified as a warning with that cause listed.

### Diagnostics shows "No monitoring samples yet" or few samples
Load and throttling rules need at least 3 samples. Leave FixPilot open for a few seconds (or switch to Monitoring and back) before scanning again.

### A benchmark will not start or stops immediately
- Stop any running benchmark first. One test runs at a time.
- GPU benchmark: WebGL must be available in the WebView. On VMs and remote desktops WebGL may be disabled; the storage/CPU/RAM tests still work.
- Storage benchmark writes a 64 MiB file to the system temp folder. If the disk is full or the folder is read-only, it reports the error.

## AI problems

### "No API key is saved" / Test connection fails with 401 or 403
- Paste the key in **Settings → AI provider** and press **Save key**. The key goes into the OS credential store, not settings.
- Check the provider, model name and (for compatible endpoints) the base URL.
- For Anthropic, use an Anthropic API key. For Gemini, use a Google AI Studio key. For a compatible server, ensure `/v1/models` exists or ignore the list failure and type the model manually.

### Ollama connection fails
- Make sure Ollama is running (`ollama serve` or the Ollama app) and listens on `http://127.0.0.1:11434`.
- Press **Test connection** to list installed models. If the list is empty, pull a model first: `ollama pull llama3.2`.
- Pick the model from the list or type its exact name.

### Linux: "Could not save the API key in the system credential store"
The Secret Service provider (GNOME Keyring, KWallet with the Secret Service bridge, or `gnome-keyring-daemon`) must be running in your desktop session. Start your desktop keyring and try again. In headless sessions without a keyring, external AI providers cannot store keys securely; local Ollama does not need a key and still works.

### AI reply says "not in the structured format"
Some models ignore the JSON request. FixPilot shows the raw reply and marks it as unverified. Try a stronger model, lower the temperature, or use a provider/model with JSON mode support. Small local models can also produce text that must be reviewed carefully.

### The payload preview is large
Turn off categories you do not need (services, startup apps, storage, processes, system errors). The preview always shows the exact JSON and its size before you confirm.

## Data and reset

### Where is my data?
**Settings → Privacy & data** shows the exact data and settings folders. Reports, AI history, benchmarks and exports are in the data folder; preferences are in the settings folder; API keys are only in the OS credential store.

### A reset did not delete API keys
API keys are deleted only when the **Saved API keys** option is selected in the reset dialog, or with **Delete all saved API keys**.

### Report export does not save
When you press JSON / Markdown / HTML, a native save dialog opens. If you cancel it, nothing is written. Without a dialog (Export all), reports are written to the `exports` folder in the FixPilot data folder and the path is shown in the toast. Check that the destination folder is writable.
