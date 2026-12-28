import { useState } from "react";
import { Braces, ChevronDown, ChevronUp, Download, FileCode2, FileText, History, Inbox, Trash2 } from "lucide-react";
import { useApp } from "../state/AppContext";
import { api, pickSavePath } from "../lib/api";
import { AiAnalysisView, providerDisplay } from "../components/AiAnalysisView";
import { FindingCard } from "../components/FindingCard";
import { Badge, Button, Card, EmptyState, InfoNote, Modal, PageHeader, SectionTitle, Tabs, cx } from "../components/ui";
import { formatDateTime, relativeTime } from "../lib/format";
import type { AiAnalysis, SavedReport } from "../types";

type ExportFormat = "json" | "markdown" | "html";

export default function Reports() {
  const { reports, aiHistory, deleteReport, deleteAiEntry, toast } = useApp();
  const [tab, setTab] = useState("reports");
  const [expanded, setExpanded] = useState<string | null>(null);
  const [busyExport, setBusyExport] = useState<string | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<SavedReport | null>(null);
  const [selectedAi, setSelectedAi] = useState<AiAnalysis | null>(null);

  const doExport = async (saved: SavedReport, format: ExportFormat) => {
    setBusyExport(`${saved.id}-${format}`);
    try {
      const ext = format === "markdown" ? "md" : format;
      const stamp = saved.generatedAt.slice(0, 10);
      const dest = await pickSavePath(`FixPilot-Report-${stamp}.${ext}`);
      if (dest === null) return; // user cancelled the save dialog
      const written = await api.exportReport(saved.id, format, dest);
      toast(`Report saved to ${written}`, "ok");
    } catch (e) {
      toast(`Export failed: ${e instanceof Error ? e.message : String(e)}`, "danger");
    } finally {
      setBusyExport(null);
    }
  };

  const exportArea = async (format: ExportFormat) => {
    // Fallback export into the FixPilot exports folder without a dialog.
    setBusyExport(`all-${format}`);
    try {
      let count = 0;
      for (const saved of reports) {
        await api.exportReport(saved.id, format, null);
        count++;
      }
      toast(`${count} report${count === 1 ? "" : "s"} exported to the FixPilot exports folder.`, "ok");
    } catch (e) {
      toast(`Export failed: ${e instanceof Error ? e.message : String(e)}`, "danger");
    } finally {
      setBusyExport(null);
    }
  };

  const confirmDeleteReport = async () => {
    if (!deleteTarget) return;
    await deleteReport(deleteTarget.id);
    setDeleteTarget(null);
  };

  const removeAi = async (id: string) => {
    await deleteAiEntry(id);
    if (selectedAi?.id === id) setSelectedAi(null);
  };

  return (
    <div className="space-y-5">
      <PageHeader
        title="Reports"
        subtitle="Diagnostic reports, AI analyses and history are stored only on this computer. Export a report to share it; nothing is uploaded automatically."
        actions={
          tab === "reports" && reports.length > 0 ? (
            <>
              <Button variant="secondary" size="sm" icon={<Braces size={13} />} onClick={() => void exportArea("json")} disabled={busyExport !== null}>
                Export all as JSON
              </Button>
              <Button variant="secondary" size="sm" icon={<FileText size={13} />} onClick={() => void exportArea("markdown")} disabled={busyExport !== null}>
                Export all as Markdown
              </Button>
            </>
          ) : undefined
        }
      />

      <div className="flex flex-wrap items-center justify-between gap-3">
        <Tabs
          active={tab}
          onChange={setTab}
          tabs={[
            { id: "reports", label: "Diagnostic reports", count: reports.length },
            { id: "ai", label: "AI analyses", count: aiHistory.length },
          ]}
        />
        <div className="flex flex-wrap gap-1.5">
          <Badge tone="muted"><Inbox size={12} /> Stored locally</Badge>
          <Badge tone="muted">No cloud sync</Badge>
        </div>
      </div>

      {tab === "reports" && (
        <>
          {reports.length === 0 ? (
            <EmptyState icon={<FileText size={22} />} title="No diagnostic reports yet" text="Each diagnostic scan is saved here automatically. Run diagnostics from the Diagnostics page or the Overview to create your first report." />
          ) : (
            <div className="space-y-3">
              {reports.map((saved) => {
                const r = saved.report;
                const open = expanded === saved.id;
                return (
                  <Card key={saved.id} className="p-0" padded={false}>
                    <div className="flex flex-wrap items-start justify-between gap-3 p-4">
                      <button type="button" onClick={() => setExpanded(open ? null : saved.id)} className="flex min-w-0 flex-1 items-start gap-3 text-left">
                        <span className="mt-0.5 rounded-xl border border-line bg-raised p-2 text-accent"><FileText size={17} /></span>
                        <span className="min-w-0">
                          <span className="block text-[15px] font-semibold text-ink">
                            Diagnostic report · {formatDateTime(r.generatedAt)}
                          </span>
                          <span className="mt-0.5 block text-xs text-muted">
                            {saved.machine ?? "This computer"} · {saved.platform} · {r.checksRun} checks · {r.monitoring.sampleCount} monitoring samples
                          </span>
                          <span className="mt-2 flex flex-wrap items-center gap-1.5">
                            {r.summary.critical > 0 && <Badge tone="danger">{r.summary.critical} critical</Badge>}
                            {r.summary.warning > 0 && <Badge tone="warn">{r.summary.warning} warning</Badge>}
                            {r.summary.info > 0 && <Badge tone="info">{r.summary.info} info</Badge>}
                            {r.findings.length === 0 && <Badge tone="ok">No problems found</Badge>}
                            <Badge tone="muted">{relativeTime(r.generatedAt)}</Badge>
                          </span>
                        </span>
                      </button>
                      <div className="flex flex-wrap items-center gap-1.5">
                        <Button variant="secondary" size="sm" icon={<Braces size={13} />} onClick={() => void doExport(saved, "json")} disabled={busyExport !== null}>
                          JSON
                        </Button>
                        <Button variant="secondary" size="sm" icon={<FileText size={13} />} onClick={() => void doExport(saved, "markdown")} disabled={busyExport !== null}>
                          Markdown
                        </Button>
                        <Button variant="secondary" size="sm" icon={<FileCode2 size={13} />} onClick={() => void doExport(saved, "html")} disabled={busyExport !== null}>
                          HTML
                        </Button>
                        <button type="button" onClick={() => setDeleteTarget(saved)} className="rounded-lg border border-line p-2 text-muted transition hover:border-danger/40 hover:bg-danger/10 hover:text-danger" title="Delete this report" aria-label="Delete this report">
                          <Trash2 size={14} />
                        </button>
                        <button type="button" onClick={() => setExpanded(open ? null : saved.id)} className="rounded-lg border border-line p-2 text-muted hover:text-ink" aria-label={open ? "Collapse report" : "Expand report"}>
                          {open ? <ChevronUp size={15} /> : <ChevronDown size={15} />}
                        </button>
                      </div>
                    </div>
                    {open && (
                      <div className="fp-fade space-y-3 border-t border-line bg-raised/30 p-4">
                        {r.findings.length === 0 ? (
                          <InfoNote tone="ok">No findings. Every rule that had enough data passed at scan time.</InfoNote>
                        ) : (
                          r.findings.map((f, i) => <FindingCard key={f.id} finding={f} defaultOpen={i === 0} />)
                        )}
                        {r.dataGaps.length > 0 && (
                          <details className="rounded-xl border border-line bg-surface p-3">
                            <summary className="cursor-pointer text-xs font-medium text-muted">Data limits at scan time ({r.dataGaps.length})</summary>
                            <ul className="mt-2 space-y-1">
                              {r.dataGaps.map((g, i) => (
                                <li key={i} className="text-xs leading-relaxed text-muted">• {g}</li>
                              ))}
                            </ul>
                          </details>
                        )}
                      </div>
                    )}
                  </Card>
                );
              })}
            </div>
          )}
        </>
      )}

      {tab === "ai" && (
        <>
          {aiHistory.length === 0 ? (
            <EmptyState icon={<History size={22} />} title="No saved AI analyses" text="AI analyses are saved here only when “Save AI analysis history” is turned on in Settings and you request an analysis from the AI Assistant page." />
          ) : (
            <div className="grid gap-4 xl:grid-cols-5">
              <div className="space-y-2 xl:col-span-2">
                {aiHistory.map((h) => (
                  <div key={h.id} className={cx("rounded-2xl border p-3.5 transition", selectedAi?.id === h.id ? "border-accent/50 bg-accent/5" : "border-line bg-surface")}>
                    <button type="button" onClick={() => setSelectedAi(h)} className="w-full text-left">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <Badge tone={h.local ? "ok" : "info"}>{h.local ? "Local model" : "External API"}</Badge>
                        <Badge tone="muted">{providerDisplay(h.provider)}</Badge>
                        {!h.parsed && <Badge tone="warn">Unstructured reply</Badge>}
                        <span className="ml-auto text-[11px] text-muted">{relativeTime(h.createdAt)}</span>
                      </div>
                      <div className="mt-2 line-clamp-3 text-[13px] font-medium text-ink">{h.problemIdentification || (h.parsed ? "Analysis" : h.rawText.slice(0, 140))}</div>
                      <div className="mt-1 text-[11px] text-muted">{h.model} · {formatDateTime(h.createdAt)}</div>
                    </button>
                    <div className="mt-2 flex justify-end">
                      <button type="button" onClick={() => void removeAi(h.id)} className="rounded-md p-1 text-muted hover:bg-danger/10 hover:text-danger" title="Delete this analysis" aria-label="Delete this analysis">
                        <Trash2 size={13} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
              <div className="xl:col-span-3">
                {selectedAi ? (
                  <Card>
                    <SectionTitle title="Saved AI analysis" subtitle={`${providerDisplay(selectedAi.provider)} · ${selectedAi.model} · ${formatDateTime(selectedAi.createdAt)}`} />
                    <AiAnalysisView analysis={selectedAi} compact />
                  </Card>
                ) : (
                  <EmptyState icon={<Download size={20} />} title="Select an analysis" text="Choose a saved AI analysis on the left to read it here." />
                )}
              </div>
            </div>
          )}
        </>
      )}

      <InfoNote tone="info">
        Reports contain hardware details and system information from this computer. Review a report before you share it. You can delete any report or analysis, or clear all history in Settings → Privacy &amp; data.
      </InfoNote>

      <Modal
        open={deleteTarget !== null}
        title="Delete this report?"
        onClose={() => setDeleteTarget(null)}
        footer={
          <>
            <Button variant="secondary" onClick={() => setDeleteTarget(null)}>Cancel</Button>
            <Button variant="danger" icon={<Trash2 size={14} />} onClick={() => void confirmDeleteReport()}>Delete report</Button>
          </>
        }
      >
        <p className="text-[13px] leading-relaxed text-ink">
          This removes the saved report from this computer. Exported copies in other folders are not changed. This cannot be undone.
        </p>
      </Modal>
    </div>
  );
}
