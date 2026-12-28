import { AlertTriangle, HardDrive, RefreshCw, ShieldCheck, Thermometer } from "lucide-react";
import { useApp } from "../state/AppContext";
import { Badge, Button, Card, EmptyState, InfoNote, KV, PageHeader, ProgressBar, SectionTitle, Spinner, StatTile } from "../components/ui";
import { formatBytes, formatPercent, formatTemp } from "../lib/format";
import type { StorageDevice } from "../types";

function DriveCard({ drive }: { drive: StorageDevice }) {
  const used = drive.capacityBytes !== null && drive.freeBytes !== null ? drive.capacityBytes - drive.freeBytes : null;
  const usedPct = used !== null && drive.capacityBytes ? (used / drive.capacityBytes) * 100 : null;
  const freePct = usedPct !== null ? 100 - usedPct : null;
  const smartBad = drive.predictionFailure === true || (drive.smartStatus ? /fail|bad|unhealthy/i.test(drive.smartStatus) : false);
  const smartKnown = drive.smartStatus !== null || drive.predictionFailure !== null;
  const healthTone = smartBad ? "danger" : drive.healthPercent !== null && drive.healthPercent < 50 ? "warn" : drive.healthPercent !== null ? "ok" : "muted";
  const hasWarnings = drive.warnings.length > 0 || smartBad;

  return (
    <Card>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex min-w-0 items-start gap-3">
          <div className="rounded-xl border border-line bg-raised p-2.5 text-accent">
            <HardDrive size={20} />
          </div>
          <div className="min-w-0">
            <h3 className="truncate text-[15px] font-semibold text-ink">{drive.model ?? drive.name}</h3>
            <div className="mt-0.5 text-xs text-muted">
              {[drive.manufacturer, drive.kind, drive.interface ? drive.interface.toUpperCase() : null, drive.mountPoint].filter(Boolean).join(" · ") || drive.name}
            </div>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {drive.predictionFailure === true && (
            <Badge tone="danger">
              <AlertTriangle size={12} /> Failure predicted
            </Badge>
          )}
          <Badge tone={smartBad ? "danger" : smartKnown ? "ok" : "muted"}>
            <ShieldCheck size={12} /> {drive.smartStatus ?? "Health unknown"}
          </Badge>
        </div>
      </div>

      {hasWarnings && (
        <InfoNote tone={smartBad ? "danger" : "warn"} className="mt-4">
          {drive.predictionFailure === true || smartBad
            ? "This drive reports a failure warning. Back up important files now and plan a replacement."
            : "This drive has health warnings. See the list below."}
          {drive.warnings.length > 0 && (
            <ul className="mt-1.5 list-disc pl-4">
              {drive.warnings.map((w, i) => (
                <li key={i}>{w}</li>
              ))}
            </ul>
          )}
        </InfoNote>
      )}

      <div className="mt-4">
        <div className="flex items-center justify-between text-[13px]">
          <span className="text-ink">{used !== null ? `${formatBytes(used)} used` : "Usage not available"}</span>
          <span className="text-muted">{drive.capacityBytes !== null ? `${formatBytes(drive.freeBytes)} free of ${formatBytes(drive.capacityBytes)}` : ""}</span>
        </div>
        {usedPct !== null && (
          <>
            <ProgressBar value={usedPct} tone={freePct !== null && freePct < 10 ? "danger" : usedPct >= 85 ? "warn" : "accent"} className="mt-2 h-2" />
            <div className="mt-1 text-[11px] text-muted">{freePct !== null ? `${freePct.toFixed(1)}% free` : ""}</div>
          </>
        )}
      </div>

      <dl className="mt-4 grid gap-x-8 gap-y-0 md:grid-cols-2">
        <KV label="Drive" value={drive.name} mono />
        <KV label="Manufacturer" value={drive.manufacturer} />
        <KV label="Capacity" value={formatBytes(drive.capacityBytes)} />
        <KV label="Available space" value={formatBytes(drive.freeBytes)} />
        <KV label="File system" value={drive.fileSystem} />
        <KV label="Mount point" value={drive.mountPoint} mono />
        <KV label="Interface" value={drive.interface ? drive.interface.toUpperCase() : "Not available"} />
        <KV label="Firmware" value={drive.firmware} />
        <KV label="SMART status" value={drive.smartStatus} />
        <KV label="Health (remaining endurance)" value={drive.healthPercent !== null ? `${formatPercent(drive.healthPercent)} remaining` : "Not available"} />
        <KV label="Endurance used" value={drive.percentageUsed !== null ? `${formatPercent(drive.percentageUsed)} used` : "Not available"} />
        <KV label="Temperature" value={drive.temperatureC !== null ? formatTemp(drive.temperatureC) : "Not available"} />
        <KV label="Power-on hours" value={drive.powerOnHours !== null ? `${drive.powerOnHours.toLocaleString()} h` : "Not available"} />
        <KV label="Media errors" value={drive.mediaErrors ?? "Not available"} />
        <KV label="Read errors (total)" value={drive.readErrors ?? "Not available"} />
        <KV label="Write errors (total)" value={drive.writeErrors ?? "Not available"} />
        <KV label="Removable" value={drive.isRemovable === null ? "Not available" : drive.isRemovable ? "Yes" : "No"} />
      </dl>

      {drive.details.length > 0 && (
        <ul className="mt-3 space-y-1 border-t border-line pt-3">
          {drive.details.map((d, i) => (
            <li key={i} className="text-xs text-muted">• {d}</li>
          ))}
        </ul>
      )}
      {drive.healthPercent !== null && (
        <div className="mt-3 flex items-center gap-2 text-xs text-muted">
          <Thermometer size={12} /> Health {healthTone === "ok" ? "looks good" : "needs attention"} — remaining endurance {drive.healthPercent.toFixed(0)}%.
        </div>
      )}
    </Card>
  );
}

export default function Storage() {
  const { hardware, hardwareLoading, refreshHardware, setPage } = useApp();
  const drives = hardware?.storage ?? [];
  const totalCap = drives.reduce((a, d) => a + (d.capacityBytes ?? 0), 0);
  const totalFree = drives.reduce((a, d) => a + (d.freeBytes ?? 0), 0);
  const warned = drives.filter((d) => d.predictionFailure === true || d.warnings.length > 0 || (d.smartStatus ? /fail|bad|unhealthy/i.test(d.smartStatus) : false));
  const hottest = drives.reduce<number | null>((m, d) => (d.temperatureC !== null ? (m === null ? d.temperatureC : Math.max(m, d.temperatureC)) : m), null);
  const storageGaps = (hardware?.dataGaps ?? []).filter((g) => /storage|smart|nvme|drive|disk/i.test(g));

  return (
    <div className="space-y-5">
      <PageHeader
        title="Storage"
        subtitle="Drive capacity, free space, SMART / NVMe health, temperature and endurance where the operating system exposes them. Health warnings come from the drive's own counters."
        actions={
          <>
            <Button variant="secondary" icon={<RefreshCw size={14} />} onClick={() => setPage("performance")}>
              Storage benchmark
            </Button>
            <Button variant="secondary" icon={hardwareLoading ? <Spinner /> : <RefreshCw size={14} />} onClick={() => void refreshHardware(true)} disabled={hardwareLoading}>
              Rescan
            </Button>
          </>
        }
      />

      {hardware && (
        <div className="grid grid-cols-2 gap-3.5 lg:grid-cols-4">
          <StatTile label="Drives" value={`${drives.length}`} sub={`${drives.filter((d) => d.kind === "SSD").length} SSD · ${drives.filter((d) => d.kind === "HDD").length} HDD`} icon={<HardDrive size={16} />} />
          <StatTile label="Total capacity" value={formatBytes(totalCap)} sub={`${formatBytes(totalFree)} free`} icon={<HardDrive size={16} />} tone="info" />
          <StatTile label="Health warnings" value={`${warned.length}`} sub={warned.length ? warned.map((d) => d.model ?? d.name).slice(0, 2).join(", ") : "No drive reports a warning"} icon={<AlertTriangle size={16} />} tone={warned.length ? "danger" : "ok"} />
          <StatTile label="Hottest drive" value={hottest !== null ? formatTemp(hottest) : "Not available"} sub={hottest === null ? "Drive temperature sensors not exposed" : hottest >= 70 ? "Above the safe range" : "Within the normal range"} icon={<Thermometer size={16} />} tone={hottest === null ? "muted" : hottest >= 70 ? "danger" : hottest >= 60 ? "warn" : "ok"} />
        </div>
      )}

      {!hardware ? (
        <Card>
          <div className="flex items-center gap-3 text-sm text-muted">
            {hardwareLoading ? <Spinner className="text-accent" /> : <AlertTriangle size={16} />} {hardwareLoading ? "Scanning storage devices…" : "Hardware data is not available yet."}
          </div>
        </Card>
      ) : drives.length === 0 ? (
        <EmptyState icon={<HardDrive size={22} />} title="No storage devices detected" text="Storage devices could not be listed on this computer. On Linux, install util-linux (lsblk). On Windows, the Storage PowerShell module is required." />
      ) : (
        <div className="space-y-4">
          {drives.map((d, i) => (
            <DriveCard key={`${d.name}-${i}`} drive={d} />
          ))}
        </div>
      )}

      {storageGaps.length > 0 && (
        <Card>
          <SectionTitle title="Storage data limits" />
          <ul className="space-y-1.5">
            {storageGaps.map((g, i) => (
              <li key={i} className="flex gap-2 text-[13px] leading-relaxed text-muted">
                <span className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-muted" />
                {g}
              </li>
            ))}
          </ul>
        </Card>
      )}

      <InfoNote tone="info">
        FixPilot reads SMART and NVMe data only when the operating system allows it without administrator rights. A missing health status does not mean a drive is bad; it means the drive did not report its health.
      </InfoNote>
    </div>
  );
}
