import { useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, CheckCircle2, ChevronDown, ChevronUp, Info, ShieldAlert, Stethoscope, XCircle } from "lucide-react";
import { useApp } from "../state/AppContext";
import { FindingCard } from "../components/FindingCard";
import { Badge, Button, Card, EmptyState, InfoNote, PageHeader, SectionTitle, Spinner, Tabs } from "../components/ui";
import { formatDateTime, formatDuration } from "../lib/format";

type Filter = "all" | "confirmed" | "warning" | "potential";

export default function Diagnostics() {
  const { report, diagnosticsRunning, diagnosticsError, runDiagnostics, hardware, samples, monitoringPaused } = useApp();
  const [filter, setFilter] = useState<Filter>("all");
  const [gapsOpen, setGapsOpen] = useState(false);
  const autoRan = useRef(false);

  // Run a first scan when the page is opened and no scan exists yet.
  useEffect(() => {
    if (autoRan.current || report || diagnosticsRunning) return;
    autoRan.current = true;
    void runDiagnostics();
  }, [report, diagnosticsRunning, runDiagnostics]);

  const counts = useMemo(() => {
    const f = report?.findings ?? [];
    return {
      all: f.length,
      confirmed: f.filter((x) => x.classification === "confirmed").length,
      warning: f.filter((x) => x.classification === "warning").length,
      potential: f.filter((x) => x.classification === "potential").length,
    };
  }, [report]);

  const findings = useMemo(() => {
    const f = report?.findings ?? [];
    if (filter === "all") return f;
    return f.filter((x) => x.classification === filter);
  }, [report, filter]);

  const dataGaps = useMemo(() => {
    const gaps = new Set<string>([...(report?.dataGaps ?? []), ...(hardware?.dataGaps ?? [])]);
    return Array.from(gaps);
  }, [report, hardware]);

  return (
    <div className="space-y-5">
      <PageHeader
        title="Diagnostics"
        subtitle={`A local rules engine checks this computer for evidence-backed problems. ${report?.checksRun ?? 13} checks ran; rules without enough data stay silent and list their limits below. AI is not used.`}
        actions={
          <Button variant="primary" icon={diagnosticsRunning ? <Spinner /> : <Stethoscope size={15} />} onClick={() => void runDiagnostics()} disabled={diagnosticsRunning}>
            {diagnosticsRunning ? "Scanning…" : report ? "Scan again" : "Run diagnostics"}
          </Button>
        }
      />

      {diagnosticsError && <InfoNote tone="danger">The scan failed: {diagnosticsError}</InfoNote>}

      {diagnosticsRunning && !report ? (
        <Card>
          <div className="flex items-center gap-3 py-6 text-sm text-muted">
            <Spinner className="text-accent" /> Collecting hardware and system data and running the diagnostic rules…
          </div>
        </Card>
      ) : !report ? (
        <EmptyState icon={<ShieldAlert size={22} />} title="No diagnostic scan yet" text="Run a scan to check temperatures, load, memory, storage health, drivers, system errors, battery, network and startup applications." action={<Button variant="primary" onClick={() => void runDiagnostics()} icon={<Stethoscope size={15} />}>Run diagnostics</Button>} />
      ) : (
        <>
          {/* Summary cards */}
          <div className="grid grid-cols-2 gap-3.5 lg:grid-cols-5">
            <Card padded={false} className="p-4">
              <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wide text-muted"><XCircle size={14} className="text-danger" /> Critical</div>
              <div className="mt-2 text-2xl font-semibold tabular-nums text-ink">{report.summary.critical}</div>
              <div className="mt-0.5 text-xs text-muted">Confirmed problems that need action</div>
            </Card>
            <Card padded={false} className="p-4">
              <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wide text-muted"><AlertTriangle size={14} className="text-warn" /> Warnings</div>
              <div className="mt-2 text-2xl font-semibold tabular-nums text-ink">{report.findings.filter((f) => f.severity === "warning").length}</div>
              <div className="mt-0.5 text-xs text-muted">Thresholds crossed or possible faults</div>
            </Card>
            <Card padded={false} className="p-4">
              <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wide text-muted"><Info size={14} className="text-info" /> Info</div>
              <div className="mt-2 text-2xl font-semibold tabular-nums text-ink">{report.summary.info}</div>
              <div className="mt-0.5 text-xs text-muted">Maintenance hints and observations</div>
            </Card>
            <Card padded={false} className="p-4">
              <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wide text-muted"><CheckCircle2 size={14} className="text-ok" /> Checks passed</div>
              <div className="mt-2 text-2xl font-semibold tabular-nums text-ink">{Math.max(0, report.checksRun - new Set(report.findings.map((f) => f.ruleId)).size)}</div>
              <div className="mt-0.5 text-xs text-muted">of {report.checksRun} rules found nothing</div>
            </Card>
            <Card padded={false} className="p-4">
              <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wide text-muted"><Stethoscope size={14} className="text-accent" /> Scan time</div>
              <div className="mt-2 text-sm font-semibold text-ink">{formatDateTime(report.generatedAt)}</div>
              <div className="mt-1 text-xs text-muted">
                {report.monitoring.sampleCount > 0 ? `${report.monitoring.sampleCount} samples over ${formatDuration(report.monitoring.windowSeconds)}` : "No monitoring samples yet"}
                {monitoringPaused ? " · monitoring paused" : ""}
              </div>
            </Card>
          </div>

          <InfoNote tone="info">
            <strong>How to read this:</strong> <em>Confirmed problem</em> means direct evidence exists (a failure flag, error code or critical measurement). <em>Warning</em> means a threshold was crossed with strong evidence. <em>Potential problem</em> means the evidence is indirect and needs a check. Every finding lists its evidence, causes, confidence and safe next steps.
          </InfoNote>

          <div className="flex flex-wrap items-center justify-between gap-3">
            <Tabs
              active={filter}
              onChange={(id) => setFilter(id as Filter)}
              tabs={[
                { id: "all", label: "All findings", count: counts.all },
                { id: "confirmed", label: "Confirmed problems", count: counts.confirmed },
                { id: "warning", label: "Warnings", count: counts.warning },
                { id: "potential", label: "Potential problems", count: counts.potential },
              ]}
            />
            <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-muted">
              <Badge tone="muted">{samples.length} live samples this session</Badge>
              <Badge tone="muted">{hardware?.dataGaps.length ?? 0} hardware data limits</Badge>
            </div>
          </div>

          {findings.length > 0 ? (
            <div className="space-y-3">
              {findings.map((f, i) => (
                <FindingCard key={f.id} finding={f} defaultOpen={i === 0 && filter === "all"} />
              ))}
            </div>
          ) : report.findings.length === 0 ? (
            <EmptyState icon={<CheckCircle2 size={22} />} title="No problems found" text="Every diagnostic rule that had enough data passed. Checks that could not run are listed under “Checks that could not run” so you know what was not verified." />
          ) : (
            <EmptyState icon={<CheckCircle2 size={22} />} title="No findings in this group" text="Choose another group or view all findings." />
          )}

          {report.monitoring.sampleCount > 0 && (
            <Card>
              <SectionTitle title="Monitoring evidence used by this scan" subtitle="Values from the current session used by load, memory, temperature and throttle rules" />
              <dl className="grid grid-cols-2 gap-x-8 gap-y-0 md:grid-cols-3">
                <div className="flex justify-between border-b border-line/60 py-2 text-sm"><dt className="text-muted">CPU average</dt><dd className="tabular-nums">{report.monitoring.cpuAvgPercent.toFixed(1)}%</dd></div>
                <div className="flex justify-between border-b border-line/60 py-2 text-sm"><dt className="text-muted">CPU peak</dt><dd className="tabular-nums">{report.monitoring.cpuMaxPercent.toFixed(1)}%</dd></div>
                <div className="flex justify-between border-b border-line/60 py-2 text-sm"><dt className="text-muted">Samples above 90%</dt><dd className="tabular-nums">{report.monitoring.cpuSamplesAbove90}</dd></div>
                <div className="flex justify-between border-b border-line/60 py-2 text-sm"><dt className="text-muted">Memory peak</dt><dd className="tabular-nums">{report.monitoring.memMaxPercent.toFixed(1)}%</dd></div>
                <div className="flex justify-between border-b border-line/60 py-2 text-sm"><dt className="text-muted">Lowest available memory</dt><dd className="tabular-nums">{report.monitoring.memMinAvailablePercent !== null ? `${report.monitoring.memMinAvailablePercent.toFixed(1)}%` : "—"}</dd></div>
                <div className="flex justify-between border-b border-line/60 py-2 text-sm"><dt className="text-muted">Peak CPU temperature</dt><dd className="tabular-nums">{report.monitoring.cpuTempMaxC !== null ? `${report.monitoring.cpuTempMaxC.toFixed(1)} °C` : "Not measured"}</dd></div>
                <div className="flex justify-between border-b border-line/60 py-2 text-sm"><dt className="text-muted">Peak GPU temperature</dt><dd className="tabular-nums">{report.monitoring.gpuTempMaxC !== null ? `${report.monitoring.gpuTempMaxC.toFixed(1)} °C` : "Not measured"}</dd></div>
                <div className="flex justify-between border-b border-line/60 py-2 text-sm"><dt className="text-muted">Suspected throttling</dt><dd>{report.monitoring.cpuThrottleSuspected ? "Yes (possible)" : "Not indicated"}</dd></div>
                <div className="flex justify-between border-b border-line/60 py-2 text-sm"><dt className="text-muted">Swap peak use</dt><dd className="tabular-nums">{report.monitoring.swapUsedPercentMax !== null ? `${report.monitoring.swapUsedPercentMax.toFixed(1)}%` : "—"}</dd></div>
              </dl>
              {report.monitoring.sampleCount < 3 && (
                <InfoNote tone="warn" className="mt-3">Fewer than 3 monitoring samples were available when the scan ran. Rules that watch load over time (CPU load, sustained memory pressure, throttling) may need a longer session to be reliable.</InfoNote>
              )}
            </Card>
          )}

          {dataGaps.length > 0 && (
            <Card>
              <button type="button" onClick={() => setGapsOpen((v) => !v)} className="flex w-full items-start justify-between gap-3 text-left">
                <div>
                  <div className="text-sm font-semibold text-ink">Checks that could not run ({dataGaps.length} data limits)</div>
                  <div className="mt-0.5 text-xs text-muted">These checks did not have the data they need. FixPilot does not guess missing readings.</div>
                </div>
                {gapsOpen ? <ChevronUp size={16} className="shrink-0 text-muted" /> : <ChevronDown size={16} className="shrink-0 text-muted" />}
              </button>
              {gapsOpen && (
                <ul className="mt-3 space-y-1.5 border-t border-line pt-3">
                  {dataGaps.map((g, i) => (
                    <li key={i} className="flex gap-2 text-[13px] leading-relaxed text-muted">
                      <span className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-muted" />
                      {g}
                    </li>
                  ))}
                </ul>
              )}
            </Card>
          )}
        </>
      )}
    </div>
  );
}
