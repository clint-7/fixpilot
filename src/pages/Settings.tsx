import { useEffect, useState } from "react";
import { Bot, CheckCircle2, Database, Eye, EyeOff, KeyRound, Lock, Monitor, Moon, Palette, PlugZap, Save, ShieldCheck, Sun, Trash2, TriangleAlert, XCircle } from "lucide-react";
import { useApp } from "../state/AppContext";
import { api } from "../lib/api";
import { providerDisplay } from "../components/AiAnalysisView";
import { Badge, Button, Card, Field, InfoNote, Modal, PageHeader, SectionTitle, Spinner, Toggle, cx, inputCls } from "../components/ui";
import { formatDateTime } from "../lib/format";
import type { AiProvider, AiSettings, ConnectionStatus, ResetOptions, ResetOutcome } from "../types";

const PROVIDERS: { id: AiProvider; label: string; local: boolean; hint: string; basePlaceholder: string; modelPlaceholder: string }[] = [
  { id: "openai", label: "OpenAI", local: false, hint: "Uses your OpenAI API key. Requests go directly from this computer to api.openai.com.", basePlaceholder: "https://api.openai.com/v1 (default)", modelPlaceholder: "Example: gpt-4o-mini" },
  { id: "anthropic", label: "Anthropic", local: false, hint: "Uses your Anthropic API key. Requests go directly to api.anthropic.com.", basePlaceholder: "https://api.anthropic.com (default)", modelPlaceholder: "Example: a Claude model name" },
  { id: "gemini", label: "Google Gemini", local: false, hint: "Uses your Google AI Studio API key. Requests go directly to generativelanguage.googleapis.com.", basePlaceholder: "https://generativelanguage.googleapis.com (default)", modelPlaceholder: "Example: gemini-2.5-flash" },
  { id: "openai_compatible", label: "OpenAI-compatible endpoint", local: false, hint: "For any server that implements /v1/chat/completions and /v1/models. HTTPS is required except for localhost.", basePlaceholder: "https://your-endpoint.example/v1", modelPlaceholder: "Model name on your endpoint" },
  { id: "ollama", label: "Ollama (local model)", local: true, hint: "Runs on this computer. No API key is needed and no diagnostic data leaves this computer.", basePlaceholder: "http://127.0.0.1:11434 (default)", modelPlaceholder: "Example: llama3.2" },
];

const CRED_STORE_NAME: Record<string, string> = {
  windows: "Windows Credential Manager",
  macos: "macOS Keychain",
  linux: "Linux Secret Service (D-Bus keyring)",
};

function settingsEqual(a: AiSettings, b: AiSettings): boolean {
  return a.provider === b.provider && a.model === b.model && a.baseUrl === b.baseUrl && a.temperature === b.temperature && a.maxTokens === b.maxTokens && a.saveHistory === b.saveHistory;
}

export default function Settings() {
  const { settings, updateSettings, updateAiSettings, keyStatus, refreshKeyStatus, appInfo, toast, reloadReports, reloadAiHistory, reloadBenchmarks, refreshKeyStatus: refreshKeys, hardware } = useApp();
  const [draft, setDraft] = useState<AiSettings>(settings.ai);
  const [keyInput, setKeyInput] = useState("");
  const [showKey, setShowKey] = useState(false);
  const [keyBusy, setKeyBusy] = useState(false);
  const [testing, setTesting] = useState(false);
  const [savingAi, setSavingAi] = useState(false);
  const [connection, setConnection] = useState<ConnectionStatus | null>(null);
  const [resetOpen, setResetOpen] = useState(false);
  const [resetOpts, setResetOpts] = useState<ResetOptions>({ reports: true, aiHistory: true, benchmarks: true, settings: false, credentials: false });
  const [resetting, setResetting] = useState(false);
  const [resetOutcome, setResetOutcome] = useState<ResetOutcome | null>(null);

  useEffect(() => {
    setDraft(settings.ai);
  }, [settings.ai]);

  const providerInfo = PROVIDERS.find((p) => p.id === draft.provider) ?? PROVIDERS[0];
  const local = providerInfo.local;
  const dirty = !settingsEqual(draft, settings.ai);
  const hasKey = Boolean(keyStatus[draft.provider]);
  const storeName = CRED_STORE_NAME[appInfo?.platform ?? "windows"] ?? "operating system credential store";

  const patchDraft = (patch: Partial<AiSettings>) => {
    setDraft((d) => ({ ...d, ...patch }));
    setConnection(null);
  };

  const changeProvider = (provider: string) => {
    // Model and base URL belong to the provider; reset them when the provider changes.
    patchDraft({ provider, baseUrl: "", model: "" });
    setKeyInput("");
  };

  const saveKey = async () => {
    if (!keyInput.trim()) {
      toast("Enter an API key first.", "danger");
      return;
    }
    setKeyBusy(true);
    try {
      await api.saveAiKey(draft.provider, keyInput);
      setKeyInput("");
      setShowKey(false);
      await refreshKeyStatus();
      toast(`API key saved for ${providerDisplay(draft.provider)} in ${storeName}.`, "ok");
    } catch (e) {
      toast(e instanceof Error ? e.message : String(e), "danger");
    } finally {
      setKeyBusy(false);
    }
  };

  const removeKey = async () => {
    setKeyBusy(true);
    try {
      const removed = await api.deleteAiKey(draft.provider);
      await refreshKeyStatus();
      setConnection(null);
      toast(removed ? `API key deleted for ${providerDisplay(draft.provider)}.` : "No saved key was found for this provider.", removed ? "ok" : "info");
    } catch (e) {
      toast(e instanceof Error ? e.message : String(e), "danger");
    } finally {
      setKeyBusy(false);
    }
  };

  const test = async () => {
    setTesting(true);
    setConnection(null);
    try {
      const status = await api.testAiConnection(draft);
      setConnection(status);
    } catch (e) {
      setConnection({ ok: false, message: e instanceof Error ? e.message : String(e), models: [], latencyMs: null });
    } finally {
      setTesting(false);
    }
  };

  const saveAi = async () => {
    setSavingAi(true);
    try {
      await updateAiSettings(draft);
      toast("AI configuration saved on this computer.", "ok");
    } finally {
      setSavingAi(false);
    }
  };

  const openReset = (preset: Partial<ResetOptions>) => {
    setResetOutcome(null);
    setResetOpts({ reports: false, aiHistory: false, benchmarks: false, settings: false, credentials: false, ...preset });
    setResetOpen(true);
  };

  const applyReset = async () => {
    setResetting(true);
    try {
      const outcome = await api.resetApp(resetOpts);
      setResetOutcome(outcome);
      await reloadReports();
      await reloadAiHistory();
      await reloadBenchmarks();
      await refreshKeys();
      if (resetOpts.settings) {
        const fresh = await api.getSettings();
        await updateSettings({ theme: fresh.theme, samplingIntervalMs: fresh.samplingIntervalMs, ai: fresh.ai });
      }
      toast("Data action completed.", "ok");
    } catch (e) {
      toast(`Action failed: ${e instanceof Error ? e.message : String(e)}`, "danger");
    } finally {
      setResetting(false);
    }
  };

  const anyResetSelected = resetOpts.reports || resetOpts.aiHistory || resetOpts.benchmarks || resetOpts.settings || resetOpts.credentials;

  return (
    <div className="space-y-5">
      <PageHeader title="Settings" subtitle="Theme, monitoring rate, AI provider configuration, credential management and privacy controls. Everything is stored on this computer." />

      <div className="grid gap-5 xl:grid-cols-2">
        {/* Appearance */}
        <Card>
          <SectionTitle title="Appearance" subtitle="Light and dark themes; the window adapts to its size" right={<Palette size={17} className="text-muted" />} />
          <div className="grid grid-cols-3 gap-2">
            {[
              { id: "dark", label: "Dark", icon: Moon },
              { id: "light", label: "Light", icon: Sun },
              { id: "system", label: "Follow system", icon: Monitor },
            ].map((t) => {
              const Icon = t.icon;
              const active = settings.theme === t.id;
              return (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => void updateSettings({ theme: t.id })}
                  className={cx("flex flex-col items-center gap-1.5 rounded-xl border px-3 py-3 text-xs font-medium transition", active ? "border-accent bg-accent/10 text-accent" : "border-line bg-raised text-muted hover:text-ink")}
                >
                  <Icon size={17} />
                  {t.label}
                </button>
              );
            })}
          </div>
        </Card>

        {/* Monitoring */}
        <Card>
          <SectionTitle title="Monitoring" subtitle="How often live values are sampled while the app is running" />
          <Field label="Sampling interval" hint="Longer intervals use fewer resources. Monitoring pauses automatically when the window is hidden or you press Pause in the top bar.">
            <select className={inputCls} value={settings.samplingIntervalMs} onChange={(e) => void updateSettings({ samplingIntervalMs: Number(e.target.value) })}>
              {[1000, 2000, 3000, 5000, 10000].map((ms) => (
                <option key={ms} value={ms}>
                  Every {ms / 1000} second{ms === 1000 ? "" : "s"}
                </option>
              ))}
            </select>
          </Field>
          <InfoNote className="mt-3" tone="info">
            On Windows, sensor values from ACPI and performance counters are refreshed at most every 4 seconds to keep background use low, even when the sample interval is shorter.
          </InfoNote>
        </Card>
      </div>

      {/* AI configuration */}
      <Card>
        <SectionTitle
          title="AI provider"
          subtitle="Bring your own AI credentials. AI is optional: all core diagnostics work without it."
          right={<Bot size={18} className="text-muted" />}
        />
        <div className="grid gap-5 lg:grid-cols-5">
          <div className="space-y-4 lg:col-span-3">
            <div className="grid gap-4 sm:grid-cols-2">
              <Field label="Provider">
                <select className={inputCls} value={draft.provider} onChange={(e) => changeProvider(e.target.value)}>
                  {PROVIDERS.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.label}
                    </option>
                  ))}
                </select>
              </Field>
              <Field label="Connection type">
                <div className="flex h-[38px] items-center">
                  {local ? (
                    <Badge tone="ok"><ShieldCheck size={12} /> Local model · data stays on this computer</Badge>
                  ) : (
                    <Badge tone="info"><Lock size={12} /> External API · HTTPS</Badge>
                  )}
                </div>
              </Field>
            </div>
            <p className="text-xs leading-relaxed text-muted">{providerInfo.hint}</p>

            {/* API key */}
            {local ? (
              <InfoNote tone="ok">
                Ollama runs on this computer. No API key is needed. If no local server is running, install Ollama and start it, then use Test connection. When you use this provider, diagnostic information stays on this computer.
              </InfoNote>
            ) : (
              <div className="rounded-xl border border-line bg-raised/50 p-4">
                <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 text-sm font-medium text-ink"><KeyRound size={15} /> API key</div>
                  {hasKey ? <Badge tone="ok"><CheckCircle2 size={12} /> Key saved</Badge> : <Badge tone="muted">No key saved</Badge>}
                </div>
                <div className="flex flex-col gap-2 sm:flex-row">
                  <div className="relative flex-1">
                    <input
                      type={showKey ? "text" : "password"}
                      value={keyInput}
                      onChange={(e) => setKeyInput(e.target.value)}
                      placeholder={hasKey ? "Enter a new key to replace the saved key" : `Paste your ${providerDisplay(draft.provider)} API key`}
                      autoComplete="off"
                      spellCheck={false}
                      className={cx(inputCls, "pr-10 font-mono text-xs")}
                    />
                    <button type="button" onClick={() => setShowKey((v) => !v)} className="absolute right-2 top-1/2 -translate-y-1/2 rounded-md p-1 text-muted hover:text-ink" title={showKey ? "Hide key" : "Show key"} aria-label={showKey ? "Hide key" : "Show key"}>
                      {showKey ? <EyeOff size={15} /> : <Eye size={15} />}
                    </button>
                  </div>
                  <div className="flex gap-2">
                    <Button variant="primary" icon={keyBusy ? <Spinner /> : <Save size={14} />} onClick={() => void saveKey()} disabled={keyBusy || !keyInput.trim()}>
                      Save key
                    </Button>
                    {hasKey && (
                      <Button variant="danger" icon={<Trash2 size={14} />} onClick={() => void removeKey()} disabled={keyBusy}>
                        Delete key
                      </Button>
                    )}
                  </div>
                </div>
                <p className="mt-2 text-[11px] leading-relaxed text-muted">
                  The key is stored in the <strong>{storeName}</strong>, not in settings files, and is never shown again or sent anywhere except to {providerDisplay(draft.provider)} as the authorization header. FixPilot has no cloud proxy.
                </p>
              </div>
            )}

            <div className="grid gap-4 sm:grid-cols-2">
              <Field label="Model" hint="Press Test connection to load the model list from the provider.">
                <input className={inputCls} list="fixpilot-models" value={draft.model} onChange={(e) => patchDraft({ model: e.target.value })} placeholder={providerInfo.modelPlaceholder} spellCheck={false} />
                <datalist id="fixpilot-models">
                  {(connection?.models ?? []).map((m) => (
                    <option key={m} value={m} />
                  ))}
                </datalist>
              </Field>
              <Field label="API base URL" hint={local ? "Local address only. Plain HTTP is allowed for localhost." : "Leave empty for the provider default. HTTPS is required for remote addresses."}>
                <input className={inputCls} value={draft.baseUrl} onChange={(e) => patchDraft({ baseUrl: e.target.value })} placeholder={providerInfo.basePlaceholder} spellCheck={false} />
              </Field>
              <Field label="Temperature" hint="0 = focused and repeatable, 1 = more varied. Range 0–2.">
                <input className={inputCls} type="number" min={0} max={2} step={0.1} value={draft.temperature} onChange={(e) => patchDraft({ temperature: Number(e.target.value) })} />
              </Field>
              <Field label="Maximum response tokens" hint="Limits the answer length. Range 128–8192.">
                <input className={inputCls} type="number" min={128} max={8192} step={128} value={draft.maxTokens} onChange={(e) => patchDraft({ maxTokens: Number(e.target.value) })} />
              </Field>
            </div>

            <div className="border-t border-line pt-2">
              <Toggle
                checked={draft.saveHistory}
                onChange={(v) => patchDraft({ saveHistory: v })}
                label="Save AI analysis history on this computer"
                description="Off by default. When on, each AI analysis you request is saved in the Reports page. Nothing is saved to the cloud."
              />
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <Button variant="primary" icon={savingAi ? <Spinner /> : <Save size={14} />} onClick={() => void saveAi()} disabled={!dirty || savingAi}>
                {dirty ? "Save AI configuration" : "AI configuration saved"}
              </Button>
              <Button variant="secondary" icon={testing ? <Spinner /> : <PlugZap size={14} />} onClick={() => void test()} disabled={testing || (!local && !hasKey) || !draft.model.trim()}>
                {testing ? "Testing…" : "Test connection"}
              </Button>
              {dirty && <span className="text-xs text-warn">Unsaved changes. Test connection uses the values on this form.</span>}
              {!local && !hasKey && <span className="text-xs text-muted">Save an API key to enable the connection test.</span>}
            </div>
          </div>

          <div className="space-y-3 lg:col-span-2">
            {connection && (
              <div className={cx("fp-fade rounded-xl border p-4", connection.ok ? "border-ok/30 bg-ok/10" : "border-danger/30 bg-danger/10")}>
                <div className="flex items-start gap-2.5">
                  {connection.ok ? <CheckCircle2 size={17} className="mt-0.5 shrink-0 text-ok" /> : <XCircle size={17} className="mt-0.5 shrink-0 text-danger" />}
                  <div className="min-w-0">
                    <div className={cx("text-sm font-semibold", connection.ok ? "text-ok" : "text-danger")}>{connection.ok ? "Connection successful" : "Connection failed"}</div>
                    <p className="mt-1 break-words text-[13px] leading-relaxed text-ink">{connection.message}</p>
                    <div className="mt-2 flex flex-wrap gap-1.5">
                      {connection.latencyMs !== null && <Badge tone="muted">{connection.latencyMs} ms</Badge>}
                      <Badge tone="muted">{connection.models.length} model{connection.models.length === 1 ? "" : "s"} available</Badge>
                      {connection.ok && <Badge tone={local ? "ok" : "info"}>{local ? "Local" : "Direct HTTPS"}</Badge>}
                    </div>
                  </div>
                </div>
              </div>
            )}
            {connection?.ok && connection.models.length > 0 && (
              <div className="rounded-xl border border-line bg-raised/50 p-3.5">
                <div className="mb-2 text-xs font-semibold uppercase tracking-wide text-muted">Available models</div>
                <div className="flex max-h-56 flex-wrap gap-1.5 overflow-y-auto">
                  {connection.models.slice(0, 80).map((m) => (
                    <button key={m} type="button" onClick={() => patchDraft({ model: m })} className={cx("rounded-lg border px-2 py-1 text-[11px] transition", draft.model === m ? "border-accent bg-accent/15 text-accent" : "border-line bg-surface text-muted hover:text-ink")}>
                      {m}
                    </button>
                  ))}
                </div>
              </div>
            )}
            <InfoNote tone="info">
              <strong>Privacy:</strong> diagnostic data is sent only when you press “Confirm and send to AI” on the AI Assistant page after reviewing the exact payload. Select the provider, model and key here; nothing is sent from this page except the connection test request (no diagnostic data).
            </InfoNote>
            <InfoNote tone="warn">
              <strong>Safety:</strong> AI output is an explanation, not a repair tool. FixPilot never lets the AI run commands, change the registry, install drivers or alter the system.
            </InfoNote>
          </div>
        </div>
      </Card>

      {/* Privacy & data */}
      <Card>
        <SectionTitle title="Privacy & data" subtitle="FixPilot is local-first. No accounts, no telemetry, no analytics, no advertising, no cloud sync and no automatic uploads." right={<Database size={18} className="text-muted" />} />
        <div className="grid gap-5 lg:grid-cols-2">
          <div className="space-y-3">
            <div className="rounded-xl border border-line bg-raised/50 p-3.5">
              <div className="text-xs font-semibold uppercase tracking-wide text-muted">Data folder</div>
              <div className="mt-1 break-all font-mono text-xs text-ink">{appInfo?.dataDir ?? "—"}</div>
              <div className="mt-0.5 text-[11px] text-muted">Reports, scan history, AI history, benchmark results and exported reports</div>
            </div>
            <div className="rounded-xl border border-line bg-raised/50 p-3.5">
              <div className="text-xs font-semibold uppercase tracking-wide text-muted">Settings folder</div>
              <div className="mt-1 break-all font-mono text-xs text-ink">{appInfo?.configDir ?? "—"}</div>
              <div className="mt-0.5 text-[11px] text-muted">Preferences only. API keys are never stored here; they are kept in {storeName}.</div>
            </div>
            <ul className="space-y-1.5 text-[13px] leading-relaxed text-muted">
              <li>• Core diagnostics, monitoring and benchmarks work fully offline.</li>
              <li>• Data leaves this computer only when you confirm an AI request, or when you export and share a report yourself.</li>
              <li>• Saved credentials can be deleted below at any time.</li>
            </ul>
          </div>
          <div className="space-y-2">
            <div className="text-xs font-semibold uppercase tracking-wide text-muted">Data controls</div>
            <div className="flex flex-wrap gap-2">
              <Button variant="secondary" size="sm" onClick={() => openReset({ reports: true })}>Clear scan history</Button>
              <Button variant="secondary" size="sm" onClick={() => openReset({ aiHistory: true })}>Clear AI history</Button>
              <Button variant="secondary" size="sm" onClick={() => openReset({ benchmarks: true })}>Clear benchmark results</Button>
              <Button variant="danger" size="sm" icon={<KeyRound size={13} />} onClick={() => openReset({ credentials: true })}>Delete all saved API keys</Button>
              <Button variant="secondary" size="sm" onClick={() => openReset({ settings: true })}>Reset settings</Button>
              <Button variant="danger" size="sm" icon={<TriangleAlert size={13} />} onClick={() => openReset({ reports: true, aiHistory: true, benchmarks: true, settings: true })}>Reset application data…</Button>
            </div>
            <InfoNote className="mt-2" tone="info">
              Reset application data can also delete saved credentials if you tick that option in the dialog. It never touches files outside the FixPilot data folders.
            </InfoNote>
          </div>
        </div>
      </Card>

      {/* About */}
      <Card>
        <SectionTitle title="About FixPilot" />
        <div className="grid gap-x-8 gap-y-1 text-[13px] md:grid-cols-2">
          <div className="flex justify-between border-b border-line/60 py-2"><span className="text-muted">Application</span><span className="text-ink">{appInfo?.name ?? "FixPilot"} {appInfo?.version ?? ""}</span></div>
          <div className="flex justify-between border-b border-line/60 py-2"><span className="text-muted">Tagline</span><span className="text-ink">{appInfo?.tagline ?? "Your computer. Fully understood."}</span></div>
          <div className="flex justify-between border-b border-line/60 py-2"><span className="text-muted">Platform module</span><span className="text-ink">{appInfo?.platform ?? "—"}</span></div>
          <div className="flex justify-between border-b border-line/60 py-2"><span className="text-muted">Hardware scan time</span><span className="text-ink">{hardware ? formatDateTime(hardware.collectedAt) : "—"}</span></div>
        </div>
        <p className="mt-3 text-xs leading-relaxed text-muted">
          FixPilot uses Tauri 2, Rust native platform modules, React, TypeScript and Tailwind CSS. It needs no account, no cloud service and no internet connection for core features. Supported systems: Windows 10/11, Ubuntu, Linux Mint, Fedora, macOS 13 or newer.
        </p>
      </Card>

      {/* Reset modal */}
      <Modal
        open={resetOpen}
        title="Confirm data action"
        onClose={() => { if (!resetting) setResetOpen(false); }}
        footer={
          <>
            <Button variant="secondary" onClick={() => setResetOpen(false)} disabled={resetting}>Close</Button>
            <Button variant="danger" icon={resetting ? <Spinner /> : <Trash2 size={14} />} onClick={() => void applyReset()} disabled={resetting || !anyResetSelected}>
              {resetting ? "Working…" : "Apply"}
            </Button>
          </>
        }
      >
        <div className="space-y-2">
          <p className="mb-2 text-[13px] leading-relaxed text-muted">Select what to remove or reset. Saved API keys are deleted only when you select the credentials option.</p>
          <Toggle checked={resetOpts.reports} onChange={(v) => setResetOpts((o) => ({ ...o, reports: v }))} label="Diagnostic reports and scan history" description="Deletes all saved diagnostic reports on this computer." />
          <Toggle checked={resetOpts.aiHistory} onChange={(v) => setResetOpts((o) => ({ ...o, aiHistory: v }))} label="AI analysis history" description="Deletes all saved AI analyses." />
          <Toggle checked={resetOpts.benchmarks} onChange={(v) => setResetOpts((o) => ({ ...o, benchmarks: v }))} label="Benchmark results" description="Deletes saved benchmark results." />
          <Toggle checked={resetOpts.settings} onChange={(v) => setResetOpts((o) => ({ ...o, settings: v }))} label="Settings" description="Resets theme, monitoring interval and AI provider settings (except the save-history switch)." />
          <Toggle checked={resetOpts.credentials} onChange={(v) => setResetOpts((o) => ({ ...o, credentials: v }))} label="Saved API keys" description={`Deletes all FixPilot API keys from ${storeName}.`} />
          {resetOutcome && (
            <div className="mt-3 rounded-xl border border-ok/30 bg-ok/10 p-3 text-[13px]">
              <div className="font-semibold text-ok">Completed</div>
              {resetOutcome.removed.length > 0 && <ul className="mt-1 list-disc pl-5 text-ink">{resetOutcome.removed.map((r, i) => <li key={i}>{r}</li>)}</ul>}
              {resetOutcome.deletedKeys.length > 0 && <div className="mt-1 text-ink">Deleted keys: {resetOutcome.deletedKeys.map(providerDisplay).join(", ")}</div>}
              {resetOutcome.messages.length > 0 && <div className="mt-1 text-muted">{resetOutcome.messages.join(" ")}</div>}
            </div>
          )}
        </div>
      </Modal>
    </div>
  );
}
