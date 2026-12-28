import { useState } from "react";
import { Activity, AlertTriangle, ArrowRight, CheckCircle2, ChevronDown, ChevronUp, Cpu, Gauge, HardDrive, MemoryStick, RefreshCw, Stethoscope, Thermometer, Clock } from "lucide-react";
import { useApp } from "../state/AppContext";
import { LineChart } from "../components/Chart";
import { FindingCard } from "../components/FindingCard";
import { ArrowLink, Badge, Button, Card, EmptyState, InfoNote, PageHeader, ProgressBar, SectionTitle, Spinner, StatTile, cx, levelTone } from "../components/ui";
import { formatBytes, formatRate, formatMHz, formatPercent, formatTempShort, formatUptime, relativeTime } from "../lib/format";
import { seriesStats, summarizeSamples, tail } from "../lib/summary";

const COLORS = { teal: "#2dd4bf", blue: "#60a5fa", amber: "#f59e0b", rose: "#fb7185" };

export default function Overview() {
  const { hardware, hardwareLoading, hardwareError, refreshHardware, system, latest, samples, report, diagnosticsRunning, runDiagnostics, setPage, monitoringPaused, diagnosticsError } = useApp();
  const [gapsOpen, setGapsOpen] = useState(false);

  const cpuModel = hardware?.cpu.model ?? "Detecting…";
  const recent = tail(samples, 90);
  const cpuSeries = recent.map((s) => s.cpuUtilizationPercent);
  const memSeries = recent.map((s) => s.memoryUtilizationPercent);
  const cpuStats = seriesStats(cpuSeries);
  const memStats = seriesStats(memSeries);
  const summary = summarizeSamples(samples, hardware);
  const osName = system?.os.name ?? hardware?.motherboard.systemModel ?? "Operating system";
  const machineName = hardware?.motherboard.systemModel ?? hardware?.motherboard.model ?? system?.os.hostname ?? "This computer";

  const cpuTemp = latest?.cpuTemperatureC ?? hardware?.cpu.temperatureC ?? null;
  const gpu = hardware?.gpus[0] ?? null;
  const gpuUtil = latest?.gpu?.utilizationPercent ?? gpu?.utilizationPercent ?? null;
  const totalStorage = (hardware?.storage ?? []).reduce((a, d) => a + (d.capacityBytes ?? 0), 0);
  const freeStorage = (hardware?.storage ?? []).reduce((a, d) => a + (d.freeBytes ?? 0), 0);
  const memPct = latest?.memoryUtilizationPercent ?? hardware?.memory.utilizationPercent ?? 0;
  const topFindings = report?.findings.slice(0, 3) ?? [];
  const dataGaps = hardware?.dataGaps ?? [];

  return (
    <div className="space-y-5">
      <PageHeader
        title="Overview"
        subtitle={`${machineName} · ${osName}`}
        actions={
          <>
            <Button variant="secondary" icon={hardwareLoading ? <Spinner /> : <RefreshCw size={14} />} onClick={() => void refreshHardware(true)} disabled={hardwareLoading}>
              Rescan hardware
            </Button>
            <Button variant="primary" icon={diagnosticsRunning ? <Spinner /> : <Stethoscope size={15} />} onClick={() => void runDiagnostics()} disabled={diagnosticsRunning}>
              {diagnosticsRunning ? "Scanning…" : "Run diagnostics"}
            </Button>
          </>
        }
      />

      {hardwareError && (
        <InfoNote tone="danger">
          Hardware scan error: {hardwareError}
        </InfoNote>
      )}

      {/* Health banner */}
      <Card className="relative overflow-hidden">
        <div className="pointer-events-none absolute -right-16 -top-20 h-56 w-56 rounded-full bg-accent/10 blur-3xl" />
        <div className="relative flex flex-wrap items-center justify-between gap-5">
          <div className="flex min-w-0 items-start gap-4">
            <div className={cx("rounded-2xl border p-3", report && report.summary.critical > 0 ? "border-danger/30 bg-danger/10 text-danger" : report && report.summary.warning > 0 ? "border-warn/30 bg-warn/10 text-warn" : "border-ok/30 bg-ok/10 text-ok")}>
              {report && report.summary.critical + report.summary.warning > 0 ? <AlertTriangle size={26} /> : <CheckCircle2 size={26} />}
            </div>
            <div className="min-w-0">
              <div className="text-xs font-medium uppercase tracking-wide text-muted">System status</div>
              {report ? (
                <>
                  <div className="mt-0.5 text-lg font-semibold tracking-tight text-ink">
                    {report.findings.length === 0
                      ? "No problems found in the checks that had data"
                      : report.summary.critical > 0
                        ? `${report.summary.critical} critical problem${report.summary.critical === 1 ? "" : "s"} need attention`
                        : report.summary.warning > 0
                          ? `${report.summary.warning} warning${report.summary.warning === 1 ? "" : "s"} found`
                          : `${report.summary.info} informational observation${report.summary.info === 1 ? "" : "s"}`}
                  </div>
                  <div className="mt-2 flex flex-wrap items-center gap-1.5">
                    <Badge tone={report.summary.critical ? "danger" : "muted"}>{report.summary.critical} critical</Badge>
                    <Badge tone={report.summary.warning ? "warn" : "muted"}>{report.summary.warning} warning</Badge>
                    <Badge tone="info">{report.summary.info} info</Badge>
                    <span className="ml-1 text-[11px] text-muted">
                      {report.checksRun} checks · ran {relativeTime(report.generatedAt)}
                    </span>
                  </div>
                </>
              ) : (
                <>
                  <div className="mt-0.5 text-lg font-semibold tracking-tight text-ink">Run a diagnostic scan to check this computer</div>
                  <p className="mt-1 max-w-xl text-[13px] text-muted">
                    FixPilot checks temperatures, load, memory pressure, disk space, drive health, drivers, system errors, battery wear, network and startup apps. Everything runs locally.
                  </p>
                </>
              )}
              {diagnosticsError && <p className="mt-2 text-xs text-danger">{diagnosticsError}</p>}
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button variant="primary" icon={diagnosticsRunning ? <Spinner /> : <Stethoscope size={15} />} onClick={() => void runDiagnostics()} disabled={diagnosticsRunning}>
              {report ? "Scan again" : "Start scan"}
            </Button>
            {report && (
              <Button variant="secondary" icon={<ArrowRight size={14} />} onClick={() => setPage("diagnostics")}>
                Open diagnostics
              </Button>
            )}
          </div>
        </div>
      </Card>

      {hardwareLoading && !hardware && (
        <Card>
          <div className="flex items-center gap-3 text-sm text-muted">
            <Spinner className="text-accent" /> Scanning hardware. On Windows this can take several seconds…
          </div>
        </Card>
      )}

      {/* Stat tiles */}
      <div className="grid grid-cols-2 gap-3.5 md:grid-cols-3 xl:grid-cols-6">
        <StatTile label="CPU" value={formatPercent(latest?.cpuUtilizationPercent, 0)} sub={`${cpuModel}${latest?.cpuFrequencyMhz ? ` · ${formatMHz(latest.cpuFrequencyMhz)}` : ""}`} icon={<Cpu size={16} />} tone={levelTone(latest?.cpuUtilizationPercent ?? 0)} onClick={() => setPage("monitoring")} />
        <StatTile label="Memory" value={formatPercent(memPct, 0)} sub={hardware ? `${formatBytes(latest?.memoryUsedBytes ?? hardware.memory.usedBytes)} of ${formatBytes(hardware.memory.totalBytes)}` : "—"} icon={<MemoryStick size={16} />} tone={levelTone(memPct)} onClick={() => setPage("monitoring")} />
        <StatTile label="GPU" value={gpuUtil !== null ? formatPercent(gpuUtil, 0) : "Not available"} sub={gpu?.model ?? "No graphics adapter detected"} icon={<Gauge size={16} />} tone={gpuUtil !== null ? levelTone(gpuUtil) : "muted"} onClick={() => setPage("hardware")} />
        <StatTile label="CPU temperature" value={cpuTemp !== null ? formatTempShort(cpuTemp) : "Not available"} sub={summary.cpuTempMaxC !== null ? `Session peak ${formatTempShort(summary.cpuTempMaxC)}` : "No temperature sensor found"} icon={<Thermometer size={16} />} tone={cpuTemp === null ? "muted" : cpuTemp >= 90 ? "danger" : cpuTemp >= 80 ? "warn" : "ok"} onClick={() => setPage("monitoring")} />
        <StatTile label="Storage" value={totalStorage > 0 ? formatBytes(freeStorage) : "—"} sub={totalStorage > 0 ? `free of ${formatBytes(totalStorage)} · ${hardware?.storage.length ?? 0} drive(s)` : "No drives detected"} icon={<HardDrive size={16} />} tone="accent" onClick={() => setPage("storage")} />
        <StatTile label="Uptime" value={latest ? formatUptime(latest.uptimeSeconds) : system ? formatUptime(system.os.uptimeSeconds) : "—"} sub={monitoringPaused ? "Monitoring paused" : `${samples.length} live samples this session`} icon={<Clock size={16} />} tone="accent" onClick={() => setPage("monitoring")} />
      </div>

      {/* Charts */}
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <SectionTitle
            title="CPU utilization"
            subtitle="Current session"
            right={
              <div className="flex gap-1.5">
                <Badge tone="muted">now {cpuStats.current !== null ? `${cpuStats.current.toFixed(0)}%` : "—"}</Badge>
                <Badge tone="muted">peak {cpuStats.max !== null ? `${cpuStats.max.toFixed(0)}%` : "—"}</Badge>
              </div>
            }
          />
          <LineChart series={[{ label: "CPU %", color: COLORS.teal, values: cpuSeries, fill: true }]} max={100} unit="%" height={150} showLegend={false} />
        </Card>
        <Card>
          <SectionTitle
            title="Memory utilization"
            subtitle="Current session"
            right={
              <div className="flex gap-1.5">
                <Badge tone="muted">now {memStats.current !== null ? `${memStats.current.toFixed(0)}%` : "—"}</Badge>
                <Badge tone="muted">peak {memStats.max !== null ? `${memStats.max.toFixed(0)}%` : "—"}</Badge>
              </div>
            }
          />
          <LineChart series={[{ label: "RAM %", color: COLORS.blue, values: memSeries, fill: true }]} max={100} unit="%" height={150} showLegend={false} />
        </Card>
      </div>

      <div className="grid gap-4 xl:grid-cols-5">
        {/* Findings preview */}
        <Card className="xl:col-span-3">
          <SectionTitle
            title="Top findings"
            subtitle={report ? `From the scan ${relativeTime(report.generatedAt)} · AI is not used for these results` : "No scan has run yet"}
            right={<ArrowLink onClick={() => setPage("diagnostics")}>All diagnostics</ArrowLink>}
          />
          {topFindings.length > 0 ? (
            <div className="space-y-3">
              {topFindings.map((f) => (
                <FindingCard key={f.id} finding={f} />
              ))}
            </div>
          ) : report ? (
            <EmptyState icon={<CheckCircle2 size={20} />} title="No problems detected" text="Every diagnostic rule that had enough data passed. Some checks may not have run because a sensor or interface was unavailable." />
          ) : (
            <EmptyState icon={<Activity size={20} />} title="Nothing scanned yet" text="Run diagnostics to check this computer. Active monitoring runs in the background meanwhile." action={<Button variant="primary" onClick={() => void runDiagnostics()} disabled={diagnosticsRunning} icon={diagnosticsRunning ? <Spinner /> : <Stethoscope size={15} />}>Run diagnostics</Button>} />
          )}
        </Card>

        {/* At a glance */}
        <Card className="xl:col-span-2">
          <SectionTitle title="Hardware at a glance" right={<ArrowLink onClick={() => setPage("hardware")}>Details</ArrowLink>} />
          <div className="space-y-3.5">
            <div>
              <div className="flex items-center justify-between text-xs text-muted"><span>Processor</span><span>{hardware?.cpu.physicalCores ?? "—"} cores / {hardware?.cpu.logicalCores ?? "—"} threads</span></div>
              <div className="mt-0.5 truncate text-sm font-medium text-ink" title={cpuModel}>{cpuModel}</div>
            </div>
            <div>
              <div className="flex items-center justify-between text-xs text-muted"><span>Memory</span><span>{hardware?.memory.memoryType ?? ""} {hardware?.memory.speedMhz ? `${hardware.memory.speedMhz} MHz` : ""}</span></div>
              <div className="mt-0.5 text-sm font-medium text-ink">{hardware ? `${formatBytes(hardware.memory.totalBytes)} total` : "Detecting…"}</div>
              <ProgressBar value={memPct} tone={levelTone(memPct)} className="mt-2" />
            </div>
            <div>
              <div className="flex items-center justify-between text-xs text-muted"><span>Graphics</span><span>{gpu?.driverVersion ? `Driver ${gpu.driverVersion}` : ""}</span></div>
              <div className="mt-0.5 truncate text-sm font-medium text-ink" title={gpu?.model ?? ""}>{gpu?.model ?? "No GPU details available"}</div>
            </div>
            <div>
              <div className="text-xs text-muted">Storage</div>
              {(hardware?.storage ?? []).length ? (
                (hardware?.storage ?? []).slice(0, 3).map((d, i) => {
                  const pct = d.capacityBytes && d.freeBytes !== null ? ((d.capacityBytes - d.freeBytes) / d.capacityBytes) * 100 : null;
                  return (
                    <div key={i} className="mt-1.5">
                      <div className="flex items-center justify-between gap-2 text-[13px]">
                        <span className="truncate font-medium text-ink">{d.model ?? d.name}</span>
                        <span className="shrink-0 text-xs text-muted">{d.freeBytes !== null ? `${formatBytes(d.freeBytes)} free` : d.kind ?? ""}</span>
                      </div>
                      {pct !== null && <ProgressBar value={pct} tone={pct >= 90 ? "danger" : pct >= 80 ? "warn" : "accent"} className="mt-1" />}
                    </div>
                  );
                })
              ) : (
                <div className="mt-0.5 text-sm text-muted">Not available</div>
              )}
            </div>
            <div className="flex items-center justify-between border-t border-line pt-3 text-xs text-muted">
              <span>Battery</span>
              <span className="text-ink">{hardware?.battery ? `${formatPercent(latest?.batteryPercent ?? hardware.battery.chargePercent, 0)}${hardware.battery.healthPercent !== null ? ` · health ${hardware.battery.healthPercent.toFixed(0)}%` : ""}` : "No battery"}</span>
            </div>
            <div className="flex items-center justify-between text-xs text-muted">
              <span>Network activity</span>
              <span className="tabular-nums text-ink">↓ {formatRate(latest?.networkReceivedBytesPerSec)} · ↑ {formatRate(latest?.networkTransmittedBytesPerSec)}</span>
            </div>
          </div>
        </Card>
      </div>

      {dataGaps.length > 0 && (
        <Card>
          <button type="button" onClick={() => setGapsOpen((v) => !v)} className="flex w-full items-center justify-between gap-3 text-left">
            <div>
              <div className="text-sm font-semibold text-ink">Hardware data limits ({dataGaps.length})</div>
              <div className="mt-0.5 text-xs text-muted">Some information cannot be read without administrator tools or vendor drivers. FixPilot never fabricates missing values.</div>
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
    </div>
  );
}
