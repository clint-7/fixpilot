import { useState } from "react";
import { Cpu, Fan, Gamepad2, HardDrive, Info, MemoryStick, Monitor, Network, RefreshCw, Volume2, BatteryCharging, CircuitBoard, Usb } from "lucide-react";
import { useApp } from "../state/AppContext";
import { Badge, Button, Card, EmptyState, InfoNote, KV, PageHeader, ProgressBar, SectionTitle, Spinner, Table, Tabs, levelTone } from "../components/ui";
import { formatBytes, formatKb, formatMHz, formatPercent, formatSpeedBits, formatTemp, formatWatts, humanize } from "../lib/format";
import type { GpuInfo, MemoryModule, SimpleDevice, StorageDevice } from "../types";

const TABS = [
  { id: "cpu", label: "CPU" },
  { id: "gpu", label: "Graphics" },
  { id: "memory", label: "Memory" },
  { id: "motherboard", label: "Motherboard" },
  { id: "storage", label: "Storage" },
  { id: "displays", label: "Displays" },
  { id: "audio", label: "Audio" },
  { id: "network", label: "Network" },
  { id: "battery", label: "Battery" },
  { id: "sensors", label: "Fans & Sensors" },
  { id: "connected", label: "Connected" },
];

function GpuCard({ gpu }: { gpu: GpuInfo }) {
  return (
    <Card>
      <SectionTitle
        title={gpu.model ?? "Graphics adapter"}
        subtitle={gpu.manufacturer ?? undefined}
        right={<Badge tone={gpu.kind === "Dedicated" ? "accent" : "muted"}>{gpu.kind ?? "Type unknown"}</Badge>}
      />
      <dl className="grid gap-x-8 gap-y-0 md:grid-cols-2">
        <KV label="Dedicated memory" value={formatBytes(gpu.dedicatedMemoryBytes)} />
        <KV label="Shared memory" value={formatBytes(gpu.sharedMemoryBytes)} />
        <KV label="Utilization" value={gpu.utilizationPercent !== null ? formatPercent(gpu.utilizationPercent, 0) : "Not available"} />
        <KV label="Temperature" value={gpu.temperatureC !== null ? formatTemp(gpu.temperatureC) : "Not available"} />
        <KV label="Core clock" value={formatMHz(gpu.coreClockMhz)} />
        <KV label="Memory clock" value={formatMHz(gpu.memoryClockMhz)} />
        <KV label="Power draw" value={formatWatts(gpu.powerWatts)} />
        <KV label="Driver version" value={gpu.driverVersion} />
        <KV label="Driver date" value={gpu.driverDate} />
      </dl>
    </Card>
  );
}

function StorageMini({ d }: { d: StorageDevice }) {
  const used = d.capacityBytes && d.freeBytes !== null ? d.capacityBytes - d.freeBytes : null;
  const pct = used !== null && d.capacityBytes ? (used / d.capacityBytes) * 100 : null;
  return (
    <div className="rounded-xl border border-line bg-raised/50 p-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="min-w-0">
          <div className="truncate text-sm font-semibold text-ink">{d.model ?? d.name}</div>
          <div className="mt-0.5 text-xs text-muted">
            {[d.kind, d.interface ? d.interface.toUpperCase() : null, d.mountPoint].filter(Boolean).join(" · ") || d.name}
          </div>
        </div>
        <div className="flex items-center gap-1.5">
          {d.predictionFailure === true && <Badge tone="danger">Failure predicted</Badge>}
          <Badge tone={d.smartStatus && /fail|bad|unhealthy/i.test(d.smartStatus) ? "danger" : d.smartStatus ? "ok" : "muted"}>{d.smartStatus ?? "Health unknown"}</Badge>
        </div>
      </div>
      <div className="mt-3 flex items-center justify-between text-xs text-muted">
        <span>{d.capacityBytes ? `${formatBytes(used)} used` : "Capacity unknown"}</span>
        <span>{d.capacityBytes ? `${formatBytes(d.freeBytes)} free of ${formatBytes(d.capacityBytes)}` : ""}</span>
      </div>
      {pct !== null && <ProgressBar value={pct} tone={pct >= 90 ? "danger" : pct >= 80 ? "warn" : "accent"} className="mt-1.5" />}
    </div>
  );
}

function DeviceTable({ devices, empty }: { devices: SimpleDevice[]; empty: string }) {
  if (!devices.length) return <EmptyState icon={<Usb size={20} />} title="No devices reported" text={empty} />;
  return (
    <Table head={["Device", "Manufacturer", "Status", "Details"]}>
      {devices.map((d, i) => (
        <tr key={i}>
          <td className="px-3 py-2 font-medium text-ink">{d.name}</td>
          <td className="px-3 py-2 text-muted">{d.manufacturer ?? "—"}</td>
          <td className="px-3 py-2 text-muted">{d.status ?? "—"}</td>
          <td className="px-3 py-2 text-muted">{d.detail ?? "—"}</td>
        </tr>
      ))}
    </Table>
  );
}

export default function Hardware() {
  const { hardware, hardwareLoading, hardwareError, refreshHardware, setPage } = useApp();
  const [tab, setTab] = useState("cpu");

  if (!hardware) {
    return (
      <div>
        <PageHeader title="Hardware" subtitle="Detailed component information read from this computer through native platform interfaces." actions={<Button variant="secondary" icon={hardwareLoading ? <Spinner /> : <RefreshCw size={14} />} onClick={() => void refreshHardware(true)} disabled={hardwareLoading}>Rescan</Button>} />
        {hardwareError ? <InfoNote tone="danger">Hardware scan error: {hardwareError}</InfoNote> : <Card><div className="flex items-center gap-3 text-sm text-muted"><Spinner className="text-accent" /> Scanning hardware. On Windows this can take several seconds…</div></Card>}
      </div>
    );
  }

  const { cpu, gpus, memory, motherboard, storage, displays, audioDevices, networkAdapters, battery, fans, sensors, connectedDevices, dataGaps } = hardware;

  return (
    <div className="space-y-5">
      <PageHeader
        title="Hardware"
        subtitle="Detailed component information read from this computer through native platform interfaces. Missing values are shown as “Not available” and are never invented."
        actions={<Button variant="secondary" icon={hardwareLoading ? <Spinner /> : <RefreshCw size={14} />} onClick={() => void refreshHardware(true)} disabled={hardwareLoading}>Rescan hardware</Button>}
      />
      {hardwareError && <InfoNote tone="danger">Hardware scan error: {hardwareError}</InfoNote>}

      <Tabs tabs={TABS} active={tab} onChange={setTab} />

      {tab === "cpu" && (
        <Card>
          <SectionTitle title={cpu.model ?? "Processor"} subtitle={cpu.manufacturer ? `${cpu.manufacturer} · ${cpu.architecture ?? ""}` : cpu.architecture ?? undefined} right={<Badge tone="accent"><Cpu size={12} /> {cpu.physicalCores ?? "—"} cores / {cpu.logicalCores ?? "—"} threads</Badge>} />
          <dl className="grid gap-x-8 gap-y-0 md:grid-cols-2">
            <KV label="Manufacturer" value={cpu.manufacturer} />
            <KV label="Model" value={cpu.model} />
            <KV label="Architecture" value={cpu.architecture} />
            <KV label="Socket" value={cpu.socket} />
            <KV label="Physical cores" value={cpu.physicalCores ?? "Not available"} />
            <KV label="Logical processors (threads)" value={cpu.logicalCores ?? "Not available"} />
            <KV label="Base frequency" value={cpu.baseFrequencyMhz ? formatMHz(cpu.baseFrequencyMhz) : "Not available"} />
            <KV label="Current frequency" value={formatMHz(cpu.currentFrequencyMhz)} />
            <KV label="Maximum frequency" value={formatMHz(cpu.maxFrequencyMhz)} />
            <KV label="Utilization at scan" value={cpu.utilizationPercent !== null ? formatPercent(cpu.utilizationPercent) : "Not available"} />
            <KV label="Temperature at scan" value={cpu.temperatureC !== null ? formatTemp(cpu.temperatureC) : "Not available"} />
            <KV label="Power consumption" value={formatWatts(cpu.powerWatts)} />
            <KV label="L2 cache" value={formatKb(cpu.cacheL2Kb)} />
            <KV label="L3 cache" value={formatKb(cpu.cacheL3Kb)} />
            <KV label="Processor ID (hardware identifier)" value={cpu.processorId} mono />
          </dl>
          <InfoNote className="mt-4">Base frequency is often not reported by firmware. Current frequency and utilization change constantly; see the Monitoring page for live values.</InfoNote>
        </Card>
      )}

      {tab === "gpu" && (
        <div className="space-y-4">
          {gpus.length ? gpus.map((g, i) => <GpuCard key={i} gpu={g} />) : <EmptyState icon={<Gamepad2 size={20} />} title="No graphics adapter details" text="No GPU was reported by the platform interfaces." />}
        </div>
      )}

      {tab === "memory" && (
        <div className="space-y-4">
          <Card>
            <SectionTitle title="Memory" subtitle={[memory.memoryType, memory.speedMhz ? `${memory.speedMhz} MHz` : null, memory.channelConfiguration].filter(Boolean).join(" · ") || undefined} right={<Badge tone={levelTone(memory.utilizationPercent)}>{formatPercent(memory.utilizationPercent, 0)} in use</Badge>} />
            <div className="mb-4">
              <div className="flex items-center justify-between text-[13px] text-ink">
                <span>{formatBytes(memory.usedBytes)} used</span>
                <span className="text-muted">{formatBytes(memory.availableBytes)} available · {formatBytes(memory.totalBytes)} total</span>
              </div>
              <ProgressBar value={memory.utilizationPercent} tone={levelTone(memory.utilizationPercent)} className="mt-2 h-2" />
            </div>
            <dl className="grid gap-x-8 gap-y-0 md:grid-cols-2">
              <KV label="Total memory" value={formatBytes(memory.totalBytes)} />
              <KV label="Used memory" value={formatBytes(memory.usedBytes)} />
              <KV label="Available memory" value={formatBytes(memory.availableBytes)} />
              <KV label="Memory utilization" value={formatPercent(memory.utilizationPercent)} />
              <KV label="Memory type" value={memory.memoryType} />
              <KV label="Speed" value={memory.speedMhz ? `${memory.speedMhz} MHz` : "Not available"} />
              <KV label="Channel configuration" value={memory.channelConfiguration} />
              <KV label="Swap / page file" value={memory.swapTotalBytes > 0 ? `${formatBytes(memory.swapUsedBytes)} used of ${formatBytes(memory.swapTotalBytes)}` : "Not available"} />
            </dl>
          </Card>
          <Card>
            <SectionTitle title="Memory modules" subtitle="Slots, speed and type as reported by the firmware" />
            {memory.modules.length ? (
              <Table head={["Slot", "Capacity", "Type", "Speed", "Configured", "Manufacturer", "Part number", "Form factor"]}>
                {memory.modules.map((m: MemoryModule, i) => (
                  <tr key={i}>
                    <td className="px-3 py-2 font-medium text-ink">{m.slot ?? "—"}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{formatBytes(m.capacityBytes)}</td>
                    <td className="px-3 py-2 text-right">{m.memoryType ?? "—"}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{m.speedMhz ? `${m.speedMhz} MHz` : "—"}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{m.configuredSpeedMhz ? `${m.configuredSpeedMhz} MHz` : "—"}</td>
                    <td className="px-3 py-2 text-right">{m.manufacturer ?? "—"}</td>
                    <td className="px-3 py-2 text-right">{m.partNumber ?? "—"}</td>
                    <td className="px-3 py-2 text-right">{m.formFactor ?? "—"}</td>
                  </tr>
                ))}
              </Table>
            ) : (
              <EmptyState icon={<MemoryStick size={20} />} title="Module details are not available" text="The firmware or operating system does not expose memory slot details to normal user programs. Total memory is still accurate." />
            )}
          </Card>
        </div>
      )}

      {tab === "motherboard" && (
        <Card>
          <SectionTitle title="Motherboard & firmware" subtitle="System board, UEFI/BIOS and machine identity" right={<CircuitBoard size={18} className="text-muted" />} />
          <dl className="grid gap-x-8 gap-y-0 md:grid-cols-2">
            <KV label="Board manufacturer" value={motherboard.manufacturer} />
            <KV label="Board model" value={motherboard.model} />
            <KV label="Board version" value={motherboard.version} />
            <KV label="BIOS / UEFI vendor" value={motherboard.biosVendor} />
            <KV label="BIOS / UEFI version" value={motherboard.biosVersion} />
            <KV label="BIOS / UEFI date" value={motherboard.biosDate} />
            <KV label="Firmware mode" value={motherboard.firmwareMode} />
            <KV label="System manufacturer" value={motherboard.systemManufacturer} />
            <KV label="System model" value={motherboard.systemModel} />
            <KV label="System UUID (hardware identifier)" value={motherboard.uuid} mono />
          </dl>
        </Card>
      )}

      {tab === "storage" && (
        <div className="space-y-4">
          {storage.length ? storage.map((d, i) => <StorageMini key={i} d={d} />) : <EmptyState icon={<HardDrive size={20} />} title="No storage devices found" text="Storage devices could not be listed on this computer." />}
          <Button variant="secondary" size="sm" onClick={() => setPage("storage")}>Open the Storage page for health details</Button>
        </div>
      )}

      {tab === "displays" && (
        <div className="grid gap-4 md:grid-cols-2">
          {displays.length ? (
            displays.map((d, i) => (
              <Card key={i}>
                <SectionTitle title={d.name} subtitle={d.manufacturer ?? undefined} right={<Monitor size={18} className="text-muted" />} />
                <dl>
                  <KV label="Resolution" value={d.width && d.height ? `${d.width} × ${d.height}` : "Not available"} />
                  <KV label="Refresh rate" value={d.refreshRateHz ? `${d.refreshRateHz.toFixed(1)} Hz` : "Not available"} />
                  <KV label="Manufacture year" value={d.year ?? "Not available"} />
                </dl>
              </Card>
            ))
          ) : (
            <div className="md:col-span-2"><EmptyState icon={<Monitor size={20} />} title="No displays reported" text="Display information was not available from the platform interfaces." /></div>
          )}
        </div>
      )}

      {tab === "audio" && (
        <Card>
          <SectionTitle title="Audio devices" />
          {audioDevices.length ? (
            <Table head={["Device", "Manufacturer", "Status", "Details"]}>
              {audioDevices.map((d, i) => (
                <tr key={i}>
                  <td className="px-3 py-2 font-medium text-ink">{d.name}</td>
                  <td className="px-3 py-2 text-muted">{d.manufacturer ?? "—"}</td>
                  <td className="px-3 py-2 text-muted">{d.status ?? "—"}</td>
                  <td className="px-3 py-2 text-muted">{d.detail ?? "—"}</td>
                </tr>
              ))}
            </Table>
          ) : (
            <EmptyState icon={<Volume2 size={20} />} title="No audio devices found" />
          )}
        </Card>
      )}

      {tab === "network" && (
        <div className="grid gap-4 lg:grid-cols-2">
          {networkAdapters.length ? (
            networkAdapters.map((a, i) => (
              <Card key={i}>
                <SectionTitle title={a.name} subtitle={a.adapterType ?? undefined} right={<Badge tone={a.connected ? "ok" : "muted"}>{a.connected === true ? "Connected" : a.connected === false ? "Disconnected" : "State unknown"}</Badge>} />
                <dl>
                  <KV label="Manufacturer" value={a.manufacturer} />
                  <KV label="MAC address" value={a.macAddress} mono />
                  <KV label="Link speed" value={formatSpeedBits(a.speedBps)} />
                  <KV label="IP addresses" value={a.ipAddresses.join(", ") || "None"} mono />
                  <KV label="Gateway" value={a.gateways.join(", ") || "None"} mono />
                  <KV label="DNS servers" value={a.dnsServers.join(", ") || "None"} mono />
                  <KV label="DHCP" value={a.dhcpEnabled === null ? "Not available" : a.dhcpEnabled ? "Enabled" : "Disabled (static)"} />
                </dl>
              </Card>
            ))
          ) : (
            <div className="lg:col-span-2"><EmptyState icon={<Network size={20} />} title="No network adapters found" text="Network adapter details were not returned by the platform interfaces." /></div>
          )}
        </div>
      )}

      {tab === "battery" && (
        battery ? (
          <Card>
            <SectionTitle title={battery.name} subtitle={battery.status ?? undefined} right={<Badge tone={battery.healthPercent !== null && battery.healthPercent < 60 ? "danger" : battery.healthPercent !== null && battery.healthPercent < 80 ? "warn" : "ok"}>{battery.healthPercent !== null ? `Health ${battery.healthPercent.toFixed(1)}%` : "Health not available"}</Badge>} />
            {battery.healthPercent !== null && (
              <div className="mb-4">
                <div className="flex items-center justify-between text-xs text-muted"><span>Battery health (full charge vs. design capacity)</span><span>{battery.healthPercent.toFixed(1)}%</span></div>
                <ProgressBar value={battery.healthPercent} tone={battery.healthPercent < 60 ? "danger" : battery.healthPercent < 80 ? "warn" : "ok"} className="mt-1.5 h-2" />
              </div>
            )}
            <dl className="grid gap-x-8 gap-y-0 md:grid-cols-2">
              <KV label="Charge level" value={battery.chargePercent !== null ? formatPercent(battery.chargePercent) : "Not available"} />
              <KV label="Status" value={battery.status} />
              <KV label="Design capacity" value={battery.designCapacityMwh ? `${battery.designCapacityMwh.toFixed(0)} mWh` : "Not available"} />
              <KV label="Full charge capacity" value={battery.fullCapacityMwh ? `${battery.fullCapacityMwh.toFixed(0)} mWh` : "Not available"} />
              <KV label="Current capacity" value={battery.currentCapacityMwh ? `${battery.currentCapacityMwh.toFixed(0)} mWh` : "Not available"} />
              <KV label="Health" value={battery.healthPercent !== null ? `${battery.healthPercent.toFixed(1)}%` : "Not available"} />
              <KV label="Cycle count" value={battery.cycleCount ?? "Not available"} />
              <KV label="Voltage" value={battery.voltageMv ? `${(battery.voltageMv / 1000).toFixed(2)} V` : "Not available"} />
              <KV label="Estimated time remaining" value={battery.estimatedTimeMin !== null ? `${Math.floor(battery.estimatedTimeMin / 60)} h ${battery.estimatedTimeMin % 60} min` : "Not available"} />
            </dl>
          </Card>
        ) : (
          <EmptyState icon={<BatteryCharging size={20} />} title="No battery found" text="This computer has no battery, or the battery is not reported by the operating system. This is normal on desktops." />
        )
      )}

      {tab === "sensors" && (
        <div className="space-y-4">
          <Card>
            <SectionTitle title="Fans" subtitle="Fan speed sensors reported by the platform" right={<Fan size={18} className="text-muted" />} />
            {fans.length ? (
              <Table head={["Fan", "Speed", "Control", "Status"]}>
                {fans.map((f, i) => (
                  <tr key={i}>
                    <td className="px-3 py-2 font-medium text-ink">{f.name}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{f.speedRpm !== null ? `${Math.round(f.speedRpm)} RPM` : "Not available"}</td>
                    <td className="px-3 py-2 text-right">{f.percent !== null ? `${f.percent.toFixed(0)}%` : "—"}</td>
                    <td className="px-3 py-2 text-right">{f.status ?? "—"}</td>
                  </tr>
                ))}
              </Table>
            ) : (
              <EmptyState icon={<Fan size={20} />} title="Fan speeds are not available" text="No fan sensor was found. On Windows and macOS, fan speeds normally need vendor tools or administrator rights." />
            )}
          </Card>
          <Card>
            <SectionTitle title="Sensors" subtitle="Temperature, power and other probes found at scan time" />
            {sensors.length ? (
              <Table head={["Sensor", "Type", "Value", "Source"]}>
                {sensors.map((s, i) => (
                  <tr key={i}>
                    <td className="px-3 py-2 font-medium text-ink">{s.name}</td>
                    <td className="px-3 py-2 text-right">{humanize(s.kind)}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{s.value.toFixed(1)} {s.unit}</td>
                    <td className="px-3 py-2 text-right text-muted">{s.source ?? "—"}</td>
                  </tr>
                ))}
              </Table>
            ) : (
              <EmptyState icon={<Info size={20} />} title="No sensors found" text="No temperature or power sensor was readable at scan time." />
            )}
          </Card>
        </div>
      )}

      {tab === "connected" && (
        <Card>
          <SectionTitle title="Connected hardware" subtitle="Devices present at scan time, grouped by bus or device class" />
          <DeviceTable devices={connectedDevices} empty="No connected devices were reported by the platform." />
        </Card>
      )}

      {dataGaps.length > 0 && (
        <Card>
          <SectionTitle title="Data limits on this computer" subtitle="Why some values are missing. FixPilot only shows what it can really read." />
          <ul className="space-y-1.5">
            {dataGaps.map((g, i) => (
              <li key={i} className="flex gap-2 text-[13px] leading-relaxed text-muted">
                <span className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-muted" />
                {g}
              </li>
            ))}
          </ul>
        </Card>
      )}
    </div>
  );
}

