import { useState } from "react";
import { ChevronDown, ChevronUp, ShieldAlert, Wrench } from "lucide-react";
import type { Finding } from "../types";
import { formatDateTime } from "../lib/format";
import { Badge, ClassificationBadge, SeverityBadge, cx } from "./ui";

export function FindingCard({ finding, defaultOpen = false }: { finding: Finding; defaultOpen?: boolean }) {
  const [open, setOpen] = useState(defaultOpen);
  const accent = finding.severity === "critical" ? "border-l-danger" : finding.severity === "warning" ? "border-l-warn" : "border-l-info";

  return (
    <div className={cx("rounded-2xl border border-l-4 border-line bg-surface shadow-card", accent)}>
      <button type="button" onClick={() => setOpen((v) => !v)} className="flex w-full items-start gap-3 px-4 py-3.5 text-left">
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-1.5">
            <SeverityBadge severity={finding.severity} />
            <ClassificationBadge classification={finding.classification} />
            <Badge tone="muted">{finding.component}</Badge>
            <Badge tone="muted" title="How strongly the available evidence supports this finding">
              Confidence {finding.confidence}%
            </Badge>
          </div>
          <h3 className="mt-2 text-[15px] font-semibold tracking-tight text-ink">{finding.title}</h3>
          <p className="mt-1 text-[13px] leading-relaxed text-muted">{finding.description}</p>
        </div>
        <span className="mt-1 shrink-0 rounded-lg p-1 text-muted">{open ? <ChevronUp size={16} /> : <ChevronDown size={16} />}</span>
      </button>
      {open && (
        <div className="fp-fade space-y-4 border-t border-line px-4 py-4">
          <div className="grid gap-4 lg:grid-cols-2">
            <div>
              <div className="mb-1.5 flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wide text-muted">
                <ShieldAlert size={13} /> Supporting evidence
              </div>
              <ul className="space-y-1.5">
                {finding.evidence.map((e, i) => (
                  <li key={i} className="flex gap-2 text-[13px] leading-relaxed text-ink">
                    <span className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-accent" />
                    <span className="min-w-0 break-words">{e}</span>
                  </li>
                ))}
              </ul>
            </div>
            <div>
              <div className="mb-1.5 flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wide text-muted">
                <Wrench size={13} /> Recommended actions
              </div>
              <ol className="space-y-1.5">
                {finding.recommendedActions.map((a, i) => (
                  <li key={i} className="flex gap-2 text-[13px] leading-relaxed text-ink">
                    <span className="mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-accent/15 text-[10px] font-semibold text-accent">{i + 1}</span>
                    <span className="min-w-0">{a}</span>
                  </li>
                ))}
              </ol>
            </div>
          </div>
          {finding.possibleCauses.length > 0 && (
            <div>
              <div className="mb-1.5 text-xs font-semibold uppercase tracking-wide text-muted">Possible causes</div>
              <ul className="grid gap-1.5 md:grid-cols-2">
                {finding.possibleCauses.map((c, i) => (
                  <li key={i} className="flex gap-2 text-[13px] leading-relaxed text-ink">
                    <span className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-muted" />
                    <span className="min-w-0">{c}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1 border-t border-line pt-3 text-[11px] text-muted">
            <span>Rule: <span className="font-mono">{finding.ruleId}</span></span>
            <span>Component: {finding.component}</span>
            <span>Detected: {formatDateTime(finding.timestamp)}</span>
            <span>Finding ID: <span className="font-mono">{finding.id.slice(0, 8)}</span></span>
          </div>
        </div>
      )}
    </div>
  );
}
