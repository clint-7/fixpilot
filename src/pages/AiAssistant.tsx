import { useMemo, useState } from "react";
import { Bot, CheckCircle2, Eye, History, Lock, RefreshCw, Send, Settings as SettingsIcon, ShieldCheck, Trash2, WifiOff } from "lucide-react";
import { useApp } from "../state/AppContext";
import { api } from "../lib/api";
import { AiAnalysisView, providerDisplay } from "../components/AiAnalysisView";
import { Badge, Button, Card, EmptyState, InfoNote, PageHeader, SectionTitle, Spinner, Toggle, cx } from "../components/ui";
import { formatBytes, formatDateTime, relativeTime } from "../lib/format";
import type { AiAnalysis, AiPayloadPreview, AiShareOptions } from "../types";

const DEFAULT_OPTIONS: AiShareOptions = {
  includeHardware: true,
  includeMemoryModules: false,
  includeStorage: false,
  includeNetwork: false,
  includeProcesses: false,
  includeStartupApps: false,
  includeServices: false,
  includeSystemErrors: false,
  includeHostname: false,
  includeSerials: false,
};

const OPTION_ROWS: { key: keyof AiShareOptions; label: string; description: string }[] = [
  { key: "includeMemoryModules", label: "Memory module details", description: "Part numbers, slot names and per-module speeds" },
  { key: "includeStorage", label: "Storage devices and health", description: "Drive models, capacity, free space, SMART health and temperatures" },
  { key: "includeProcesses", label: "Running processes", description: "Top 15 processes with name, PID, CPU and memory use" },
  { key: "includeStartupApps", label: "Startup applications", description: "Names and commands; user names in paths are replaced with [user]" },
  { key: "includeSystemErrors", label: "Recent system errors", description: "First 15 error events, shortened; passwords and tokens are removed" },
  { key: "includeServices", label: "Background services", description: "First 40 automatic services with status" },
  { key: "includeNetwork", label: "Network adapters and configuration", description: "MAC addresses, IP addresses, gateways and DNS servers" },
  { key: "includeHostname", label: "Computer host name", description: "The name of this computer on the network" },
  { key: "includeSerials", label: "Hardware identifiers", description: "Firmware UUID and processor ID" },
];

export default function AiAssistant() {
  const { settings, keyStatus, aiHistory, reloadAiHistory, deleteAiEntry, toast, setPage, report, runDiagnostics } = useApp();
  const [options, setOptions] = useState<AiShareOptions>(DEFAULT_OPTIONS);
  const [preview, setPreview] = useState<AiPayloadPreview | null>(null);
  const [preparing, setPreparing] = useState(false);
  const [confirmed, setConfirmed] = useState(false);
  const [question, setQuestion] = useState("");
  const [sending, setSending] = useState(false);
  const [result, setResult] = useState<AiAnalysis | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [showJson, setShowJson] = useState(true);

  const provider = settings.ai.provider;
  const local = provider === "ollama";
  const needsKey = !local;
  const hasKey = Boolean(keyStatus[provider]);
  const canRun = !needsKey || hasKey;
  const model = settings.ai.model.trim();
  const historyCount = aiHistory.length;

  const includedAlways = useMemo(
    () => ["Hardware summary (CPU, GPU, memory totals, motherboard, displays, battery, sensors)", "Diagnostic findings and monitoring statistics from the last scan"],
    [],
  );

  const setOption = (key: keyof AiShareOptions, value: boolean) => {
    setOptions((prev) => ({ ...prev, [key]: value }));
    setPreview(null);
    setConfirmed(false);
  };

  const prepare = async () => {
    setPreparing(true);
    setError(null);
    try {
      if (!report) {
        await runDiagnostics();
      }
      const p = await api.prepareAiPayload(options);
      setPreview(p);
      setConfirmed(false);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setPreparing(false);
    }
  };

  const send = async () => {
    if (!preview || !confirmed || sending) return;
    setSending(true);
    setError(null);
    try {
      const res = await api.aiAnalyze(preview.payloadJson, question.trim() || null);
      setResult(res);
      await reloadAiHistory();
      toast(local ? "Local model analysis ready. No data left this computer." : "AI analysis received and validated.", "ok");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSending(false);
    }
  };

  const removeHistory = async (id: string) => {
    await deleteAiEntry(id);
    if (result?.id === id) setResult(null);
  };

  return (
    <div className="space-y-5">
      <PageHeader
        title="AI Assistant"
        subtitle="Optional. FixPilot never sends anything automatically. You choose what to share, see the exact information, and confirm it before it goes to your AI provider."
        actions={
          <>
            <Badge tone={local ? "ok" : "info"}>{local ? <><ShieldCheck size={12} /> Local model · stays on this computer</> : <><Lock size={12} /> External provider · HTTPS</>}</Badge>
            <Button variant="secondary" icon={<SettingsIcon size={14} />} onClick={() => setPage("settings")}>AI settings</Button>
          </>
        }
      />

      {!canRun && (
        <InfoNote tone="warn">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span>
              No API key is saved for {providerDisplay(provider)}. Core diagnostics and monitoring work without AI. Add your own key in Settings to use this page.
            </span>
            <Button size="sm" variant="primary" onClick={() => setPage("settings")}>Open AI settings</Button>
          </div>
        </InfoNote>
      )}
      {canRun && !model && (
        <InfoNote tone="warn">
          <span className="flex flex-wrap items-center justify-between gap-2">
            No model name is set for {providerDisplay(provider)}. Choose a model in Settings before you send.
            <Button size="sm" variant="secondary" onClick={() => setPage("settings")}>Open AI settings</Button>
          </span>
        </InfoNote>
      )}

      <div className="grid gap-4 xl:grid-cols-3">
        <div className="space-y-4 xl:col-span-2">
          {/* Step 1: question */}
          <Card>
            <SectionTitle title="1 · Ask a question (optional)" subtitle="Leave this empty to get a general analysis of the last diagnostic scan, or ask about a specific finding." />
            <textarea
              value={question}
              onChange={(e) => setQuestion(e.target.value.slice(0, 2000))}
              rows={3}
              placeholder="For example: Why does my computer slow down while gaming? Is my drive failing?"
              className="w-full resize-y rounded-xl border border-line bg-raised px-3.5 py-2.5 text-sm text-ink placeholder:text-muted/70 outline-none focus:border-accent focus:ring-2 focus:ring-accent/25"
            />
            <div className="mt-1 text-right text-[11px] text-muted">{question.length} / 2000</div>
          </Card>

          {/* Step 2: share options */}
          <Card>
            <SectionTitle title="2 · Choose what to share" subtitle="Sensitive categories are off by default. Changing an option requires a new preview." />
            <div className="divide-y divide-line/60">
              <div className="flex items-center justify-between gap-4 py-2.5">
                <div>
                  <div className="text-sm font-medium text-ink">Hardware summary and diagnostic findings</div>
                  <div className="mt-0.5 text-xs text-muted">CPU, GPU, memory totals, motherboard, displays, battery, sensors, findings, monitoring statistics. Always included with diagnostics.</div>
                </div>
                <Badge tone="accent">Required</Badge>
              </div>
              {OPTION_ROWS.map((row) => (
                <Toggle key={row.key} checked={options[row.key]} onChange={(v) => setOption(row.key, v)} label={row.label} description={row.description} />
              ))}
            </div>
            <div className="mt-3 flex flex-wrap items-center gap-2">
              <Button variant="primary" icon={preparing ? <Spinner /> : <Eye size={14} />} onClick={() => void prepare()} disabled={preparing}>
                {preparing ? "Preparing…" : preview ? "Refresh preview" : "Prepare what will be shared"}
              </Button>
              {preview && !confirmed && <span className="text-xs text-muted">Review the information below, then confirm before sending.</span>}
            </div>
          </Card>

          {/* Step 3: preview + confirm */}
          {preview && (
            <Card className="fp-fade border-accent/40">
              <SectionTitle
                title="3 · Review and confirm"
                subtitle="This is the exact information that will be sent. Nothing else leaves FixPilot."
                right={<Badge tone={preview.local ? "ok" : "info"}>{preview.local ? "Sent to local Ollama" : `Sent to ${providerDisplay(provider)}`}</Badge>}
              />
              <div className="grid gap-4 lg:grid-cols-2">
                <div>
                  <div className="mb-1.5 flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wide text-ok"><CheckCircle2 size={13} /> Included</div>
                  <ul className="space-y-1.5">
                    {includedAlways.slice(0, 1).map((s, i) => (
                      <li key={`a${i}`} className="flex gap-2 text-[13px] text-ink"><span className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-ok" />{s}</li>
                    ))}
                    {preview.summary.filter((s) => !s.startsWith("Hardware summary")).map((s, i) => (
                      <li key={i} className="flex gap-2 text-[13px] text-ink"><span className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-ok" />{s}</li>
                    ))}
                  </ul>
                </div>
                <div>
                  <div className="mb-1.5 text-xs font-semibold uppercase tracking-wide text-muted">Not shared</div>
                  {preview.excludedCategories.length ? (
                    <ul className="space-y-1.5">
                      {preview.excludedCategories.map((s, i) => (
                        <li key={i} className="flex gap-2 text-[13px] text-muted"><span className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-muted" />{s}</li>
                      ))}
                    </ul>
                  ) : (
                    <p className="text-[13px] text-muted">All categories above are selected. Review the JSON carefully.</p>
                  )}
                  <p className="mt-3 text-[11px] leading-relaxed text-muted">API keys, passwords, tokens and user names in file paths are never added. Free-text fields are scrubbed again right before sending.</p>
                </div>
              </div>

              <div className="mt-4">
                <button type="button" onClick={() => setShowJson((v) => !v)} className="mb-2 text-xs font-medium text-accent hover:underline">
                  {showJson ? "Hide the full payload" : "Show the full payload"}
                </button>
                {showJson && (
                  <pre className="max-h-72 overflow-auto whitespace-pre-wrap break-all rounded-xl border border-line bg-raised p-3.5 font-mono text-[11px] leading-relaxed text-ink">{preview.payloadJson}</pre>
                )}
                <div className="mt-1.5 text-right text-[11px] text-muted">Payload size: {formatBytes(preview.sizeBytes)} ({preview.sizeBytes.toLocaleString()} characters)</div>
              </div>

              <label className={cx("mt-3 flex cursor-pointer items-start gap-2.5 rounded-xl border p-3 text-[13px]", confirmed ? "border-accent/50 bg-accent/10" : "border-line bg-raised")}>
                <input type="checkbox" className="mt-0.5 h-4 w-4 accent-current" checked={confirmed} onChange={(e) => setConfirmed(e.target.checked)} />
                <span className="text-ink">
                  I reviewed this information and agree to send it {preview.local ? "to the local Ollama model on this computer" : `over HTTPS directly to ${providerDisplay(provider)} (${settings.ai.baseUrl || "provider default endpoint"})`}. I understand that AI analysis can be wrong and does not replace the evidence in Diagnostics.
                </span>
              </label>

              {error && <InfoNote tone="danger" className="mt-3">{error}</InfoNote>}

              <div className="mt-4 flex flex-wrap items-center gap-2">
                <Button variant="primary" icon={sending ? <Spinner /> : <Send size={14} />} onClick={() => void send()} disabled={!confirmed || sending || !canRun || !model}>
                  {sending ? "Waiting for the model…" : local ? "Send to local model" : "Confirm and send to AI"}
                </Button>
                <Button variant="ghost" onClick={() => { setPreview(null); setConfirmed(false); }} disabled={sending}>
                  Cancel
                </Button>
                {!canRun && <span className="text-xs text-warn">Add an API key in Settings to send.</span>}
                {canRun && !model && <span className="text-xs text-warn">Set a model in Settings to send.</span>}
              </div>
            </Card>
          )}

          {error && !preview && <InfoNote tone="danger">{error}</InfoNote>}

          {/* Result */}
          {result && (
            <Card className="fp-fade">
              <SectionTitle title="AI analysis" subtitle="Validated reply from the model. Facts and hypotheses are kept separate." right={<Button variant="ghost" size="sm" icon={<RefreshCw size={13} />} onClick={() => { setResult(null); setError(null); }}>New analysis</Button>} />
              <AiAnalysisView analysis={result} />
            </Card>
          )}

          {sending && (
            <Card>
              <div className="flex items-center gap-3 text-sm text-muted">
                <Spinner className="text-accent" /> Waiting for {providerDisplay(provider)} to answer. A local model can take a minute to load on the first request.
              </div>
            </Card>
          )}

          {!result && !sending && (
            <InfoNote tone="info">
              <strong>What the AI can and cannot do:</strong> it explains findings, separates facts from hypotheses and suggests safe checks. It cannot run commands, change settings, edit the registry, install drivers, delete files or repair your computer. It receives only the payload you confirm above.
            </InfoNote>
          )}
        </div>

        {/* History */}
        <div className="space-y-4">
          <Card>
            <SectionTitle
              title="AI history"
              subtitle={settings.ai.saveHistory ? `Saved locally · ${historyCount} item${historyCount === 1 ? "" : "s"}` : "Saving is turned off in Settings"}
              right={<History size={17} className="text-muted" />}
            />
            {aiHistory.length === 0 ? (
              <EmptyState icon={<Bot size={20} />} title="No saved analyses" text={settings.ai.saveHistory ? "AI analyses you request are saved on this computer." : "Turn on “Save AI analysis history” in Settings to keep results on this computer. Nothing is saved to the cloud."} />
            ) : (
              <div className="space-y-2">
                {aiHistory.map((h) => (
                  <div key={h.id} className={cx("rounded-xl border p-3 transition", result?.id === h.id ? "border-accent/50 bg-accent/5" : "border-line bg-raised/50")}>
                    <div className="flex items-center gap-1.5">
                      <Badge tone={h.local ? "ok" : "info"}>{h.local ? "Local" : "External"}</Badge>
                      {h.severity !== "unknown" && <Badge tone={h.severity === "critical" ? "danger" : h.severity === "warning" ? "warn" : "muted"}>{h.severity}</Badge>}
                      <span className="ml-auto text-[11px] text-muted">{relativeTime(h.createdAt)}</span>
                    </div>
                    <button type="button" onClick={() => setResult(h)} className="mt-1.5 line-clamp-2 text-left text-[13px] font-medium text-ink hover:text-accent">
                      {h.problemIdentification || (h.parsed ? "Analysis" : "Unstructured reply")}
                    </button>
                    <div className="mt-1.5 flex items-center justify-between gap-2">
                      <span className="truncate text-[11px] text-muted" title={formatDateTime(h.createdAt)}>{providerDisplay(h.provider)} · {h.model}</span>
                      <button type="button" onClick={() => void removeHistory(h.id)} className="rounded-md p-1 text-muted hover:bg-danger/10 hover:text-danger" title="Delete this analysis" aria-label="Delete this analysis">
                        <Trash2 size={13} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </Card>
          <Card>
            <SectionTitle title="Data path" />
            {local ? (
              <ul className="space-y-2 text-[13px] leading-relaxed text-muted">
                <li className="flex gap-2 text-ink"><ShieldCheck size={15} className="mt-0.5 shrink-0 text-ok" /> You use a local Ollama model. Diagnostic data stays on this computer.</li>
                <li>Requests go only to the local Ollama address in Settings (default http://127.0.0.1:11434).</li>
                <li>If Ollama is not running, start it from its app or with <span className="font-mono text-xs">ollama serve</span>.</li>
              </ul>
            ) : (
              <ul className="space-y-2 text-[13px] leading-relaxed text-muted">
                <li className="flex gap-2 text-ink"><WifiOff size={15} className="mt-0.5 shrink-0 text-info" /> Requests go directly from this computer to {providerDisplay(provider)} over HTTPS. FixPilot has no cloud proxy and no server that sees your data.</li>
                <li>The API key is stored in your operating system's secure credential store, not in settings files.</li>
                <li>Your provider's privacy policy applies to data you confirm and send.</li>
              </ul>
            )}
          </Card>
        </div>
      </div>
    </div>
  );
}
