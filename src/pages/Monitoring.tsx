import type { ReactNode } from "react";
import { Activity, BatteryCharging, Cpu, Fan, Gauge, HardDrive, MemoryStick, Network, Pause, Play, Thermometer, Timer, Trash2, Waves, Zap } from "lucide-react";
import { useApp } from "../state/AppContext";
import { LineChart } from "../components/Chart";
import { Badge, Button, Card, EmptyState, InfoNote, PageHeader, ProgressBar, SectionTitle, StatTile, levelTone } from "../components/ui";
import { formatDuration, formatMHz, formatPercent, formatRate, formatTempShort, formatUptime, formatWatts } from "../lib/format";
import { seriesStats, tail } from "../lib/summary";

const C = {
  teal: "#2dd4bf",
  blue: "#60a5fa",
  amber: "#f59e0b",
  rose: "#fb7185",
  violet: "#a78bfa",
  green: "#34d399",
  cyan: "#22d3ee",
  orange: "#fb923c",
};

const CHART_POINTS = 180;

function ChartCard({
  title,
  subtitle,
  icon,
  series,
  unit,
  max,
  height = 165,
  stats,
  emptyNote,
}: {
  title: string;
  subtitle?: string;
  icon: ReactNode;
  series: { label: string; color: string; values: (number | null)[]; fill?: boolean }[];
  unit?: string;
  max?: number;
  height?: number;
  stats?: ReactNode;
  emptyNote?: string;
}) {
  const hasData = series.some((s) => s.values.some((v) => v !== null && Number.isFinite(v)));
  return (
    <Card>
      <SectionTitle title={title} subtitle={subtitle} right={<span className="rounded-lg border border-line bg-raised p-1.5 text-muted">{icon}</span>} />
      {stats && <div className="mb-3 flex flex-wrap items-center gap-1.5">{stats}</div>}
      <LineChart series={series} unit={unit} max={max} height={height} showLegend={series.length > 0 && hasData} showAxis={hasData} emptyText={emptyNote ?? "Waiting for sensor data…"} />
    </Card>
  );
}

function statBadges(series: { label: string; values: (number | null)[] }[], unit: string, digits = 1): ReactNode {
  return series.map((s) => {
    const st = seriesStats(s.values);
    const fmt = (v: number | null) => (v === null ? "—" : `${v.toFixed(digits)}${unit ? ` ${unit}` : ""}`);
    return (
      <span key={s.label} className="flex flex-wrap gap-1.5">
        <Badge tone="muted">now {fmt(st.current)}</Badge>
        <Badge tone="muted">peak {fmt(st.max)}</Badge>
        <Badge tone="muted">avg {fmt(st.avg)}</Badge>
      </span>
    );
  });
}

export default function Monitoring() {
  const { samples, latest, monitoringPaused, setMonitoringPaused, clearSamples, monitoringError, settings, updateSettings, hardware } = useApp();
  const view = tail(samples, CHART_POINTS);
  const sessionSeconds = samples.length > 1 ? (new Date(samples[samples.length - 1].timestamp).getTime() - new Date(samples[0].timestamp).getTime()) / 1000 : 0;

  const cpu = view.map((s) => s.cpuUtilizationPercent);
  const mem = view.map((s) => s.memoryUtilizationPercent);
  const cpuTemp = view.map((s) => s.cpuTemperatureC);
  const gpuUtil = view.map((s) => s.gpu?.utilizationPercent ?? null);
  const gpuTemp = view.map((s) => s.gpu?.temperatureC ?? null);
  const netRx = view.map((s) => s.networkReceivedBytesPerSec / 1024);
  const netTx = view.map((s) => s.networkTransmittedBytesPerSec / 1024);
  const diskR = view.map((s) => s.diskReadBytesPerSec / 1_048_576);
  const diskW = view.map((s) => s.diskWriteBytesPerSec / 1_048_576);
  const cpuPower = view.map((s) => s.cpuPowerWatts);
  const gpuPower = view.map((s) => s.gpu?.powerWatts ?? null);
  const batteryPower = view.map((s) => s.batteryPowerWatts);
  const batteryPct = view.map((s) => s.batteryPercent);
  const cpuClock = view.map((s) => s.cpuFrequencyMhz);
  const gpuClock = view.map((s) => s.gpu?.coreClockMhz ?? null);

  // Extra temperature probes (deduplicated labels across the newest samples).
  const probeLabels: string[] = [];
  for (const s of [...view].reverse()) for (const t of s.temperatures) if (probeLabels.length < 3 && !probeLabels.includes(t.label)) probeLabels.push(t.label);
  const probeSeries = probeLabels.map((label, i) => ({ label, color: [C.amber, C.rose, C.violet][i % 3], values: view.map((s) => s.temperatures.find((t) => t.label === label)?.valueC ?? null) }));

  const fanLabels: string[] = [];
  for (const s of [...view].reverse()) for (const f of s.fans) if (fanLabels.length < 3 && !fanLabels.includes(f.label)) fanLabels.push(f.label);
  const fanSeries = fanLabels.map((label, i) => ({ label, color: [C.cyan, C.green, C.violet][i % 3], values: view.map((s) => s.fans.find((f) => f.label === label)?.rpm ?? null) }));

  const hasTemp = cpuTemp.some((v) => v !== null) || gpuTemp.some((v) => v !== null) || probeLabels.length > 0;
  const hasPower = cpuPower.some((v) => v !== null) || gpuPower.some((v) => v !== null) || batteryPower.some((v) => v !== null);
  const hasClock = cpuClock.some((v) => v !== null) || gpuClock.some((v) => v !== null);
  const hasBattery = batteryPct.some((v) => v !== null) || latest?.batteryStatus;

  const peakCpu = samples.length ? Math.max(...samples.map((s) => s.cpuUtilizationPercent)) : 0;
  const peakMem = samples.length ? Math.max(...samples.map((s) => s.memoryUtilizationPercent)) : 0;
  const peakRx = samples.length ? Math.max(...samples.map((s) => s.networkReceivedBytesPerSec)) : 0;
  const peakTx = samples.length ? Math.max(...samples.map((s) => s.networkTransmittedBytesPerSec)) : 0;

  return (
    <div className="space-y-5">
      <PageHeader
        title="Live Monitoring"
        subtitle={`Live system values with ${samples.length} sample${samples.length === 1 ? "" : "s"} in this session${sessionSeconds > 0 ? ` over ${formatDuration(sessionSeconds)}` : ""}. Sampling pauses automatically when the window is hidden.`}
        actions={
          <>
            <label className="flex items-center gap-2 text-xs text-muted">
              Interval
              <select className="rounded-lg border border-line bg-raised px-2.5 py-1.5 text-xs text-ink outline-none focus:border-accent" value={settings.samplingIntervalMs} onChange={(e) => void updateSettings({ samplingIntervalMs: Number(e.target.value) })}>
                {[1000, 2000, 3000, 5000, 10000].map((ms) => (
                  <option key={ms} value={ms}>
                    {ms / 1000} s
                  </option>
                ))}
              </select>
            </label>
            <Button variant={monitoringPaused ? "primary" : "secondary"} icon={monitoringPaused ? <Play size={14} /> : <Pause size={14} />} onClick={() => setMonitoringPaused(!monitoringPaused)}>
              {monitoringPaused ? "Resume" : "Pause"}
            </Button>
            <Button variant="ghost" icon={<Trash2 size={14} />} onClick={clearSamples} disabled={!samples.length} title="Clear session history">
              Clear
            </Button>
          </>
        }
      />

      {monitoringError && <InfoNote tone="danger">A monitoring sample failed: {monitoringError}</InfoNote>}
      {monitoringPaused && <InfoNote tone="warn">Monitoring is paused. No samples are being collected. Live values stay at the last reading.</InfoNote>}

      <div className="grid grid-cols-2 gap-3.5 md:grid-cols-4 xl:grid-cols-6">
        <StatTile label="CPU" value={latest ? formatPercent(latest.cpuUtilizationPercent, 0) : "—"} sub={`Peak ${peakCpu.toFixed(0)}% · ${latest?.cpuPerCore.length ?? hardware?.cpu.logicalCores ?? 0} threads`} icon={<Cpu size={16} />} tone={levelTone(latest?.cpuUtilizationPercent ?? 0)} />
        <StatTile label="Memory" value={latest ? formatPercent(latest.memoryUtilizationPercent, 0) : "—"} sub={`Peak ${peakMem.toFixed(0)}% · ${latest ? formatPercent(((latest.memoryTotalBytes - latest.memoryUsedBytes) / Math.max(1, latest.memoryTotalBytes)) * 100, 0) : "—"} free`} icon={<MemoryStick size={16} />} tone={levelTone(latest?.memoryUtilizationPercent ?? 0)} />
        <StatTile label="GPU" value={latest?.gpu?.utilizationPercent !== undefined && latest?.gpu?.utilizationPercent !== null ? formatPercent(latest.gpu.utilizationPercent, 0) : "Not available"} sub={latest?.gpu?.name ?? "No live GPU counter"} icon={<Gauge size={16} />} tone={levelTone(latest?.gpu?.utilizationPercent ?? 0)} />
        <StatTile label="CPU temperature" value={latest?.cpuTemperatureC !== null && latest?.cpuTemperatureC !== undefined ? formatTempShort(latest.cpuTemperatureC) : "Not available"} sub={latest?.cpuFrequencyMhz ? formatMHz(latest.cpuFrequencyMhz) : "Clock not reported"} icon={<Thermometer size={16} />} tone={latest?.cpuTemperatureC ? (latest.cpuTemperatureC >= 90 ? "danger" : latest.cpuTemperatureC >= 80 ? "warn" : "ok") : "muted"} />
        <StatTile label="Network" value={formatRate(latest?.networkReceivedBytesPerSec)} sub={`Send ${formatRate(latest?.networkTransmittedBytesPerSec)}`} icon={<Network size={16} />} tone="info" />
        <StatTile label="Disk activity" value={formatRate(latest ? latest.diskReadBytesPerSec + latest.diskWriteBytesPerSec : null)} sub={`Read ${formatRate(latest?.diskReadBytesPerSec)} · Write ${formatRate(latest?.diskWriteBytesPerSec)}`} icon={<HardDrive size={16} />} tone="accent" />
      </div>

      {samples.length === 0 ? (
        <EmptyState icon={<Activity size={22} />} title={monitoringPaused ? "Monitoring is paused" : "Collecting the first samples…"} text={monitoringPaused ? "Resume monitoring to collect live values and build session history." : "Live values appear after the first sampling interval."} />
      ) : (
        <>
          <div className="grid gap-4 lg:grid-cols-2">
            <ChartCard
              title="CPU utilization"
              subtitle="All logical processors, %"
              icon={<Cpu size={16} />}
              series={[{ label: "CPU", color: C.teal, values: cpu, fill: true }]}
              unit="%"
              max={100}
              stats={statBadges([{ label: "CPU", values: cpu }], "%", 0)}
            />
            <ChartCard
              title="Memory utilization"
              subtitle="Used physical memory, %"
              icon={<MemoryStick size={16} />}
              series={[{ label: "Memory", color: C.blue, values: mem, fill: true }]}
              unit="%"
              max={100}
              stats={statBadges([{ label: "Memory", values: mem }], "%", 0)}
            />
          </div>

          {/* Per-core */}
          {latest && latest.cpuPerCore.length > 0 && (
            <Card>
              <SectionTitle title="Per-core utilization" subtitle={`Current values for ${latest.cpuPerCore.length} logical processors`} right={<Badge tone="muted"><Timer size={12} /> {formatUptime(latest.uptimeSeconds)} uptime</Badge>} />
              <div className="grid grid-cols-2 gap-x-5 gap-y-2.5 sm:grid-cols-3 lg:grid-cols-4">
                {latest.cpuPerCore.map((v, i) => (
                  <div key={i} className="flex items-center gap-2.5">
                    <span className="w-9 shrink-0 text-[11px] font-medium text-muted">CPU {i}</span>
                    <ProgressBar value={v} tone={levelTone(v)} className="flex-1" />
                    <span className="w-10 shrink-0 text-right text-xs tabular-nums text-ink">{v.toFixed(0)}%</span>
                  </div>
                ))}
              </div>
            </Card>
          )}

          <div className="grid gap-4 lg:grid-cols-2">
            <ChartCard
              title="GPU utilization"
              subtitle="Graphics engine activity, %"
              icon={<Gauge size={16} />}
              series={[{ label: "GPU", color: C.violet, values: gpuUtil, fill: true }]}
              unit="%"
              max={100}
              stats={statBadges([{ label: "GPU", values: gpuUtil }], "%", 0)}
              emptyNote="No live GPU utilization counter is available on this computer. See Settings → data limits."
            />
            <ChartCard
              title="Temperatures"
              subtitle="°C · CPU, GPU and other sensors"
              icon={<Thermometer size={16} />}
              series={[
                { label: "CPU", color: C.rose, values: cpuTemp, fill: true },
                ...(gpuTemp.some((v) => v !== null) ? [{ label: "GPU", color: C.orange, values: gpuTemp }] : []),
                ...probeSeries,
              ]}
              unit="°C"
              stats={statBadges([{ label: "CPU", values: cpuTemp }, ...(gpuTemp.some((v) => v !== null) ? [{ label: "GPU", values: gpuTemp }] : [])], "°C")}
              emptyNote="No readable temperature sensor was found on this computer."
            />
          </div>

          <div className="grid gap-4 lg:grid-cols-2">
            <ChartCard
              title="Network traffic"
              subtitle="KB/s received and sent"
              icon={<Network size={16} />}
              series={[
                { label: "Received", color: C.cyan, values: netRx, fill: true },
                { label: "Sent", color: C.green, values: netTx },
              ]}
              unit="KB/s"
              stats={
                <>
                  <Badge tone="muted">↓ peak {formatRate(peakRx)}</Badge>
                  <Badge tone="muted">↑ peak {formatRate(peakTx)}</Badge>
                </>
              }
            />
            <ChartCard
              title="Storage activity"
              subtitle="MB/s read and written to all drives"
              icon={<HardDrive size={16} />}
              series={[
                { label: "Read", color: C.blue, values: diskR, fill: true },
                { label: "Write", color: C.amber, values: diskW },
              ]}
              unit="MB/s"
              stats={statBadges([{ label: "Read", values: diskR }, { label: "Write", values: diskW }], "MB/s")}
            />
          </div>

          <div className="grid gap-4 lg:grid-cols-2">
            <ChartCard
              title="Power consumption"
              subtitle="Watts · CPU, GPU and battery draw"
              icon={<Zap size={16} />}
              series={[
                ...(cpuPower.some((v) => v !== null) ? [{ label: "CPU package", color: C.amber, values: cpuPower }] : []),
                ...(gpuPower.some((v) => v !== null) ? [{ label: "GPU", color: C.rose, values: gpuPower }] : []),
                ...(batteryPower.some((v) => v !== null) ? [{ label: "Battery draw", color: C.green, values: batteryPower }] : []),
              ]}
              unit="W"
              stats={
                <>
                  {latest?.cpuPowerWatts !== undefined && latest?.cpuPowerWatts !== null && <Badge tone="muted">CPU now {formatWatts(latest.cpuPowerWatts)}</Badge>}
                  {latest?.batteryPowerWatts !== undefined && latest?.batteryPowerWatts !== null && <Badge tone="muted">Battery now {formatWatts(latest.batteryPowerWatts)}</Badge>}
                </>
              }
              emptyNote={hasPower ? "Waiting for samples…" : "Power sensors are not exposed on this computer."}
            />
            <ChartCard
              title="Clock speeds"
              subtitle="MHz · CPU average and GPU core"
              icon={<Waves size={16} />}
              series={[
                ...(cpuClock.some((v) => v !== null) ? [{ label: "CPU", color: C.teal, values: cpuClock }] : []),
                ...(gpuClock.some((v) => v !== null) ? [{ label: "GPU core", color: C.violet, values: gpuClock }] : []),
              ]}
              unit="MHz"
              stats={
                <>
                  {latest?.cpuFrequencyMhz ? <Badge tone="muted">CPU now {formatMHz(latest.cpuFrequencyMhz)}</Badge> : null}
                  {hardware?.cpu.maxFrequencyMhz ? <Badge tone="muted">Rated max {formatMHz(hardware.cpu.maxFrequencyMhz)}</Badge> : null}
                </>
              }
              emptyNote={hasClock ? "Waiting for samples…" : "Clock speeds are not exposed on this computer."}
            />
          </div>

          <div className="grid gap-4 lg:grid-cols-2">
            <ChartCard
              title="Fan speeds"
              subtitle="RPM"
              icon={<Fan size={16} />}
              series={fanSeries}
              unit="RPM"
              emptyNote="No fan speed sensor is available. On Windows and macOS fan speeds normally need vendor tools or administrator rights."
            />
            <ChartCard
              title="Battery"
              subtitle="Charge level, %"
              icon={<BatteryCharging size={16} />}
              series={[{ label: "Battery", color: C.green, values: batteryPct, fill: true }]}
              unit="%"
              max={100}
              stats={
                <>
                  {latest?.batteryStatus && <Badge tone="muted">{latest.batteryStatus}</Badge>}
                  {latest?.batteryTimeRemainingMin !== null && latest?.batteryTimeRemainingMin !== undefined && <Badge tone="muted">≈ {Math.floor(latest.batteryTimeRemainingMin / 60)} h {latest.batteryTimeRemainingMin % 60} min left</Badge>}
                </>
              }
              emptyNote={hasBattery ? "Waiting for samples…" : "No battery was found on this computer."}
            />
          </div>

          {!hasTemp && (
            <InfoNote tone="info">
              This computer does not expose temperature sensors to normal user programs. FixPilot leaves the temperature charts empty instead of estimating values.
            </InfoNote>
          )}
        </>
      )}
    </div>
  );
}
