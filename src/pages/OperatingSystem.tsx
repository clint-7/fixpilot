import { useState } from "react";
import { AlertTriangle, Clock, Network, RefreshCw, Server, ShieldAlert, WifiOff } from "lucide-react";
import { useApp } from "../state/AppContext";
import { Badge, Button, Card, EmptyState, InfoNote, KV, PageHeader, SectionTitle, Spinner, StatTile, Table, Tabs } from "../components/ui";
import { formatBytes, formatDateTime, formatUptime } from "../lib/format";

const TABS = [
  { id: "overview", label: "Overview" },
  { id: "drivers", label: "Drivers" },
  { id: "processes", label: "Processes" },
  { id: "startup", label: "Startup apps" },
  { id: "services", label: "Services" },
  { id: "errors", label: "System errors" },
  { id: "power", label: "Power & Network" },
];

function severityTone(sev: string): "danger" | "warn" | "info" | "muted" {
  const l = sev.toLowerCase();
  if (l.includes("crit") || l.includes("fault") || l.includes("error")) return "danger";
  if (l.includes("warn")) return "warn";
  return "muted";
}

export default function OperatingSystem() {
  const { system, systemLoading, systemError, refreshSystem } = useApp();
  const [tab, setTab] = useState("overview");

  if (!system) {
    return (
      <div className="space-y-5">
        <PageHeader title="Operating System" subtitle="Operating system, kernel, drivers, running processes, startup apps, background services, errors, power and network configuration." actions={<Button variant="secondary" icon={systemLoading ? <Spinner /> : <RefreshCw size={14} />} onClick={() => void refreshSystem(true)} disabled={systemLoading}>Refresh</Button>} />
        {systemError ? <InfoNote tone="danger">System scan error: {systemError}</InfoNote> : <Card><div className="flex items-center gap-3 text-sm text-muted"><Spinner className="text-accent" /> Reading operating system details. On Windows, event log and service queries can take several seconds…</div></Card>}
      </div>
    );
  }

  const enabledStartup = system.startupApps.filter((a) => a.enabled !== false);
  const errorSources = new Map<string, number>();
  for (const e of system.systemErrors) errorSources.set(e.source, (errorSources.get(e.source) ?? 0) + 1);
  const topSource = [...errorSources.entries()].sort((a, b) => b[1] - a[1])[0];

  return (
    <div className="space-y-5">
      <PageHeader
        title="Operating System"
        subtitle="Operating system, kernel, drivers, running processes, startup apps, background services, recent errors, power and network configuration — read through native platform interfaces."
        actions={<Button variant="secondary" icon={systemLoading ? <Spinner /> : <RefreshCw size={14} />} onClick={() => void refreshSystem(true)} disabled={systemLoading}>Refresh system data</Button>}
      />
      {systemError && <InfoNote tone="danger">System scan error: {systemError}</InfoNote>}

      <div className="grid grid-cols-2 gap-3.5 lg:grid-cols-4 xl:grid-cols-6">
        <StatTile label="Uptime" value={formatUptime(system.os.uptimeSeconds)} sub={system.os.bootTime ? `Booted ${formatDateTime(system.os.bootTime)}` : undefined} icon={<Clock size={16} />} />
        <StatTile label="Drivers" value={`${system.driversTotal}`} sub={`${system.driverIssues.length} device problem(s)`} icon={<Server size={16} />} tone={system.driverIssues.length ? "danger" : "accent"} onClick={() => setTab("drivers")} />
        <StatTile label="Startup apps" value={`${enabledStartup.length}`} sub={`${system.startupApps.length} entries found`} icon={<Server size={16} />} tone={enabledStartup.length > 12 ? "warn" : "accent"} onClick={() => setTab("startup")} />
        <StatTile label="Auto services" value={`${system.services.length}`} sub="Shown in the Services tab" icon={<Server size={16} />} onClick={() => setTab("services")} />
        <StatTile label="Recent errors" value={`${system.systemErrors.length}`} sub={topSource ? `Top source: ${topSource[0]} (${topSource[1]})` : "No error events read"} icon={<ShieldAlert size={16} />} tone={system.systemErrors.length >= 3 ? "warn" : "accent"} onClick={() => setTab("errors")} />
        <StatTile label="Network" value={system.network.gatewayReachable === false ? "Gateway unreachable" : system.network.gatewayReachable === true ? "Gateway reachable" : "Not checked"} sub={system.network.defaultGateway ? `Gateway ${system.network.defaultGateway}` : "No default gateway found"} icon={<Network size={16} />} tone={system.network.gatewayReachable === false ? "danger" : system.network.gatewayReachable === true ? "ok" : "muted"} onClick={() => setTab("power")} />
      </div>

      <Tabs tabs={TABS.map((t) => ({ ...t, count: t.id === "drivers" ? system.drivers.length : t.id === "processes" ? system.processes.length : t.id === "startup" ? system.startupApps.length : t.id === "services" ? system.services.length : t.id === "errors" ? system.systemErrors.length : undefined }))} active={tab} onChange={setTab} />

      {tab === "overview" && (
        <div className="space-y-4">
          <Card>
            <SectionTitle title="Operating system" subtitle="Name, kernel and boot information" right={<Badge tone="accent">{system.os.architecture ?? "Architecture unknown"}</Badge>} />
            <dl className="grid gap-x-8 gap-y-0 md:grid-cols-2">
              <KV label="Operating system" value={system.os.name} />
              <KV label="Version" value={system.os.version} />
              <KV label="Kernel" value={system.os.kernelVersion} />
              <KV label="Architecture" value={system.os.architecture} />
              <KV label="Computer name" value={system.os.hostname} />
              <KV label="Uptime" value={formatUptime(system.os.uptimeSeconds)} />
              <KV label="Last boot" value={formatDateTime(system.os.bootTime)} />
              <KV label="Install date" value={system.os.installDate ? formatDateTime(system.os.installDate) : "Not available"} />
              <KV label="Data collected" value={formatDateTime(system.collectedAt)} />
            </dl>
          </Card>
          <Card>
            <SectionTitle title="Hardware interfaces" subtitle="Buses and device classes found by the platform" />
            {system.hardwareInterfaces.length ? (
              <ul className="grid gap-2 md:grid-cols-2">
                {system.hardwareInterfaces.map((h, i) => (
                  <li key={i} className="rounded-lg border border-line bg-raised/50 px-3 py-2 text-[13px] text-ink">{h}</li>
                ))}
              </ul>
            ) : (
              <EmptyState title="No interface summary available" />
            )}
          </Card>
          <Card>
            <SectionTitle title="Running processes" subtitle={`Top ${system.processes.length} processes by CPU at scan time`} right={<Button variant="ghost" size="sm" onClick={() => setTab("processes")}>Open table</Button>} />
            {system.processes.length ? (
              <Table head={["Process", "PID", "CPU", "Memory"]}>
                {system.processes.slice(0, 6).map((p) => (
                  <tr key={p.pid}>
                    <td className="px-3 py-2 font-medium text-ink">{p.name}</td>
                    <td className="px-3 py-2 text-right tabular-nums text-muted">{p.pid}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{p.cpuPercent.toFixed(1)}%</td>
                    <td className="px-3 py-2 text-right tabular-nums">{formatBytes(p.memoryBytes)}</td>
                  </tr>
                ))}
              </Table>
            ) : (
              <EmptyState title="No process data available" />
            )}
          </Card>
          {system.dataGaps.length > 0 && (
            <Card>
              <SectionTitle title="System data limits" subtitle="Interfaces that were unavailable or need higher permissions" />
              <ul className="space-y-1.5">
                {system.dataGaps.map((g, i) => (
                  <li key={i} className="flex gap-2 text-[13px] leading-relaxed text-muted">
                    <span className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-muted" />
                    {g}
                  </li>
                ))}
              </ul>
            </Card>
          )}
        </div>
      )}

      {tab === "drivers" && (
        <div className="space-y-4">
          {system.driverIssues.length > 0 ? (
            <Card>
              <SectionTitle title="Devices with errors" subtitle="The operating system reports these devices as not working correctly" />
              <div className="space-y-2">
                {system.driverIssues.map((d, i) => (
                  <div key={i} className="flex items-start gap-2.5 rounded-xl border border-danger/25 bg-danger/10 px-3.5 py-2.5 text-[13px]">
                    <AlertTriangle size={15} className="mt-0.5 shrink-0 text-danger" />
                    <div>
                      <div className="font-medium text-ink">{d.device}</div>
                      <div className="text-xs text-muted">Error code {d.errorCode}{d.description ? ` — ${d.description}` : ""}</div>
                    </div>
                  </div>
                ))}
              </div>
            </Card>
          ) : (
            <InfoNote tone="ok">No device reported an error code at scan time.</InfoNote>
          )}
          <Card>
            <SectionTitle title="Installed drivers" subtitle={`${system.driversTotal} driver entries found; showing ${system.drivers.length} recent or relevant entries`} />
            {system.drivers.length ? (
              <Table head={["Device / module", "Version", "Provider", "Date / details"]}>
                {system.drivers.map((d, i) => (
                  <tr key={i}>
                    <td className="max-w-[280px] truncate px-3 py-2 font-medium text-ink" title={d.name}>{d.name}</td>
                    <td className="px-3 py-2 text-right font-mono text-xs">{d.version ?? "—"}</td>
                    <td className="px-3 py-2 text-right">{d.provider ?? "—"}</td>
                    <td className="px-3 py-2 text-right text-xs text-muted">{d.date ?? "—"}</td>
                  </tr>
                ))}
              </Table>
            ) : (
              <EmptyState icon={<Server size={20} />} title="No driver list available" text={system.dataGaps.find((g) => /driver|module/i.test(g)) ?? "The platform did not return driver details."} />
            )}
          </Card>
        </div>
      )}

      {tab === "processes" && (
        <Card>
          <SectionTitle title="Running processes" subtitle="Top 25 processes by CPU use. Values are a snapshot from the last system refresh." />
          {system.processes.length ? (
            <Table head={["Process", "PID", "CPU %", "Memory"]}>
              {system.processes.map((p) => (
                <tr key={p.pid}>
                  <td className="max-w-[320px] truncate px-3 py-2 font-medium text-ink" title={p.name}>{p.name}</td>
                  <td className="px-3 py-2 text-right tabular-nums text-muted">{p.pid}</td>
                  <td className="px-3 py-2 text-right tabular-nums">{p.cpuPercent.toFixed(1)}%</td>
                  <td className="px-3 py-2 text-right tabular-nums">{formatBytes(p.memoryBytes)}</td>
                </tr>
              ))}
            </Table>
          ) : (
            <EmptyState title="No process data available" />
          )}
        </Card>
      )}

      {tab === "startup" && (
        <Card>
          <SectionTitle title="Startup applications" subtitle="Programs that start automatically when you sign in. Disable them in your operating system settings; FixPilot never changes them." />
          {system.startupApps.length ? (
            <Table head={["Name", "Command", "Location", "State"]}>
              {system.startupApps.map((a, i) => (
                <tr key={i}>
                  <td className="px-3 py-2 font-medium text-ink">{a.name}</td>
                  <td className="max-w-[320px] break-all px-3 py-2 text-right font-mono text-[11px] text-muted">{a.command ?? "—"}</td>
                  <td className="max-w-[220px] break-all px-3 py-2 text-right text-xs text-muted">{a.location ?? "—"}</td>
                  <td className="px-3 py-2 text-right">{a.enabled === false ? <Badge tone="muted">Disabled</Badge> : a.enabled === true ? <Badge tone="ok">Enabled</Badge> : <Badge tone="muted">Unknown</Badge>}</td>
                </tr>
              ))}
            </Table>
          ) : (
            <EmptyState title="No startup applications found" text={system.dataGaps.find((g) => /startup|login/i.test(g)) ?? "No auto-start entries were reported by the operating system."} />
          )}
        </Card>
      )}

      {tab === "services" && (
        <Card>
          <SectionTitle title="Background services" subtitle="Automatic services and daemons reported by the operating system" />
          {system.services.length ? (
            <Table head={["Service", "Display name", "Status", "Start mode"]}>
              {system.services.map((s, i) => (
                <tr key={i}>
                  <td className="max-w-[280px] break-all px-3 py-2 font-medium text-ink">{s.name}</td>
                  <td className="max-w-[280px] truncate px-3 py-2 text-right text-muted" title={s.displayName ?? ""}>{s.displayName ?? "—"}</td>
                  <td className="px-3 py-2 text-right">{s.status ?? "—"}</td>
                  <td className="px-3 py-2 text-right text-muted">{s.startMode ?? "—"}</td>
                </tr>
              ))}
            </Table>
          ) : (
            <EmptyState icon={<Server size={20} />} title="No services listed" text={system.dataGaps.find((g) => /service|systemd|launchd/i.test(g)) ?? "No automatic services were returned."} />
          )}
        </Card>
      )}

      {tab === "errors" && (
        <Card>
          <SectionTitle title="Recent system errors" subtitle="Critical and error-level events from the operating system" />
          {system.systemErrors.length ? (
            <div className="space-y-2">
              {system.systemErrors.map((e, i) => (
                <div key={i} className="rounded-xl border border-line bg-raised/50 px-3.5 py-2.5">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Badge tone={severityTone(e.severity)}>{e.severity}</Badge>
                    <span className="text-[13px] font-medium text-ink">{e.source}</span>
                    {e.eventId && <Badge tone="muted">Event {e.eventId}</Badge>}
                    <span className="ml-auto text-[11px] text-muted">{e.timestamp || "Time unknown"}</span>
                  </div>
                  <p className="mt-1.5 break-words text-[13px] leading-relaxed text-muted">{e.message || "(no message text)"}</p>
                </div>
              ))}
            </div>
          ) : (
            <EmptyState icon={<ShieldAlert size={20} />} title="No error events were read" text={system.dataGaps.find((g) => /event|journal|log/i.test(g)) ?? "No critical or error events were found in the recent period. syslog-style sources: journalctl -p 3 -b (Linux), System event log level 1-2 (Windows), log show --last 30m (macOS)."} />
          )}
        </Card>
      )}

      {tab === "power" && (
        <div className="space-y-4">
          <Card>
            <SectionTitle title="Power configuration" />
            <dl>
              <KV label="Active power plan / profile" value={system.power.activeScheme} />
              <KV label="Power saving or thermal limit flagged" value={system.power.batterySaver === null ? "Not available" : system.power.batterySaver ? "Yes" : "No"} />
            </dl>
            {system.power.notes.length > 0 && (
              <ul className="mt-3 space-y-1.5 border-t border-line pt-3">
                {system.power.notes.map((n, i) => (
                  <li key={i} className="text-[13px] leading-relaxed text-muted">• {n}</li>
                ))}
              </ul>
            )}
          </Card>
          <Card>
            <SectionTitle
              title="Network configuration"
              right={
                system.network.gatewayReachable === null ? (
                  <Badge tone="muted">Gateway check not available</Badge>
                ) : system.network.gatewayReachable ? (
                  <Badge tone="ok">Gateway reachable</Badge>
                ) : (
                  <Badge tone="danger"><WifiOff size={12} /> Gateway unreachable</Badge>
                )
              }
            />
            <dl className="grid gap-x-8 gap-y-0 md:grid-cols-2">
              <KV label="Default gateway" value={system.network.defaultGateway} mono />
              <KV label="DNS servers" value={system.network.dnsServers.join(", ") || "Not available"} mono />
            </dl>
            {system.network.interfaces.length > 0 ? (
              <div className="mt-3">
                <Table head={["Interface", "State", "IP addresses", "Gateway", "DNS"]}>
                  {system.network.interfaces.map((n, i) => (
                    <tr key={i}>
                      <td className="px-3 py-2 font-medium text-ink">{n.name}</td>
                      <td className="px-3 py-2 text-right">{n.up === null ? "—" : n.up ? <Badge tone="ok">Up</Badge> : <Badge tone="muted">Down</Badge>}</td>
                      <td className="px-3 py-2 text-right font-mono text-xs">{n.ipAddresses.join(", ") || "—"}</td>
                      <td className="px-3 py-2 text-right font-mono text-xs">{n.gateway ?? "—"}</td>
                      <td className="px-3 py-2 text-right font-mono text-xs">{n.dnsServers.join(", ") || "—"}</td>
                    </tr>
                  ))}
                </Table>
              </div>
            ) : (
              <EmptyState icon={<Network size={20} />} title="No network interfaces found" text={system.dataGaps.find((g) => /network/i.test(g)) ?? undefined} />
            )}
            <InfoNote className="mt-3" tone="info">
              The gateway check sends one local ping to your router. It does not test internet access, and some networks block ping. Results from the Diagnostics page use this check as evidence only.
            </InfoNote>
          </Card>
        </div>
      )}
    </div>
  );
}
