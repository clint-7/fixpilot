import { BookOpen, CheckCircle2, ClipboardCheck, FlaskConical, HelpCircle, Lightbulb, ShieldAlert, ShieldCheck, Wrench } from "lucide-react";
import type { ReactNode } from "react";
import type { AiAnalysis } from "../types";
import { formatDateTime } from "../lib/format";
import { Badge, ClassificationBadge, InfoNote, SeverityBadge, cx } from "./ui";

export function providerDisplay(provider: string): string {
  switch (provider) {
    case "openai":
      return "OpenAI";
    case "anthropic":
      return "Anthropic";
    case "gemini":
      return "Google Gemini";
    case "openai_compatible":
      return "OpenAI-compatible endpoint";
    case "ollama":
      return "Ollama (local)";
    default:
      return provider;
  }
}

function ListBlock({ title, items, icon, tone = "accent" }: { title: string; items: string[]; icon: ReactNode; tone?: "accent" | "ok" | "warn" | "danger" | "info" | "muted" }) {
  if (!items.length) return null;
  const bullet: Record<string, string> = {
    accent: "bg-accent",
    ok: "bg-ok",
    warn: "bg-warn",
    danger: "bg-danger",
    info: "bg-info",
    muted: "bg-muted",
  };
  return (
    <div>
      <div className="mb-2 flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wide text-muted">
        {icon}
        {title}
      </div>
      <ul className="space-y-1.5">
        {items.map((item, i) => (
          <li key={i} className="flex gap-2 text-[13px] leading-relaxed text-ink">
            <span className={cx("mt-[7px] h-1.5 w-1.5 shrink-0 rounded-full", bullet[tone])} />
            <span className="min-w-0 break-words">{item}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

export function AiAnalysisView({ analysis, compact = false }: { analysis: AiAnalysis; compact?: boolean }) {
  const sev = analysis.severity === "critical" || analysis.severity === "warning" || analysis.severity === "info" ? analysis.severity : null;
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-1.5">
        <Badge tone={analysis.local ? "ok" : "info"}>{analysis.local ? "Local model · data stayed on this computer" : "External provider · data was sent over HTTPS"}</Badge>
        <Badge tone="muted">{providerDisplay(analysis.provider)}</Badge>
        <Badge tone="muted" className="max-w-[220px] truncate" title={analysis.model}>
          {analysis.model}
        </Badge>
        {analysis.confidence !== null && (
          <Badge tone={analysis.confidence >= 75 ? "ok" : analysis.confidence >= 50 ? "warn" : "muted"} title="The model's own confidence in its analysis">
            Model confidence {analysis.confidence}%
          </Badge>
        )}
        {!compact && <span className="ml-auto text-[11px] text-muted">{formatDateTime(analysis.createdAt)}</span>}
      </div>

      {!analysis.parsed ? (
        <div className="space-y-3">
          <InfoNote tone="warn">
            The model reply was not in the structured format FixPilot asks for. The text below is shown as received and is not verified. Treat it as a hypothesis only.
          </InfoNote>
          <pre className="max-h-96 overflow-auto whitespace-pre-wrap break-words rounded-xl border border-line bg-raised p-4 font-mono text-xs leading-relaxed text-ink">{analysis.rawText}</pre>
        </div>
      ) : (
        <>
          <div className="rounded-xl border border-line bg-raised/70 p-4">
            <div className="mb-2 flex flex-wrap items-center gap-2">
              <span className="text-xs font-semibold uppercase tracking-wide text-muted">Problem identification</span>
              {sev && <SeverityBadge severity={sev} />}
              {analysis.severity === "unknown" && <Badge tone="muted">Severity unknown</Badge>}
            </div>
            <p className="whitespace-pre-wrap text-sm leading-relaxed text-ink">{analysis.problemIdentification || "No identification was returned."}</p>
          </div>

          <InfoNote tone="info">
            <strong>Facts</strong> come directly from the shared data. <strong>Hypotheses</strong> are possible explanations that still need a test. AI analysis can be wrong; confirm before you change anything.
          </InfoNote>

          <div className="grid gap-5 lg:grid-cols-2">
            <ListBlock title="Facts from the data" items={analysis.facts} icon={<CheckCircle2 size={13} />} tone="ok" />
            <ListBlock title="Hypotheses (not confirmed)" items={analysis.hypotheses} icon={<HelpCircle size={13} />} tone="warn" />
            <ListBlock title="Supporting evidence" items={analysis.evidence} icon={<ShieldAlert size={13} />} tone="info" />
            <ListBlock title="Possible root causes" items={analysis.possibleRootCauses} icon={<Lightbulb size={13} />} tone="accent" />
          </div>

          <ListBlock title="Additional tests to confirm or reject" items={analysis.additionalTests} icon={<FlaskConical size={13} />} tone="info" />
          <ListBlock title="Safe troubleshooting steps (you stay in control)" items={analysis.troubleshooting} icon={<Wrench size={13} />} tone="accent" />
          <ListBlock title="Relevant documentation" items={analysis.documentation} icon={<BookOpen size={13} />} tone="muted" />

          <div className="rounded-xl border border-warn/25 bg-warn/10 p-4">
            <div className="mb-2 flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wide text-warn">
              <ShieldCheck size={13} /> Limitations and uncertainties
            </div>
            <ul className="space-y-1.5">
              {analysis.limitations.map((l, i) => (
                <li key={i} className="flex gap-2 text-[13px] leading-relaxed text-ink">
                  <span className="mt-[7px] h-1.5 w-1.5 shrink-0 rounded-full bg-warn" />
                  <span>{l}</span>
                </li>
              ))}
            </ul>
          </div>
          <div className="flex items-start gap-2 text-[11px] text-muted">
            <ClipboardCheck size={13} className="mt-0.5 shrink-0" />
            FixPilot's AI assistant only explains data. It cannot run commands, change settings, install drivers or repair the computer. A recommendation for a confirmed local finding is always shown in the Diagnostics page.
          </div>
          {sev && (
            <div className="text-[11px] text-muted">
              Mapping note: the AI's severity ({analysis.severity}) is the model's opinion. FixPilot's own <ClassificationBadge classification={sev === "critical" ? "confirmed" : sev === "warning" ? "warning" : "potential"} /> rules are computed separately without AI.
            </div>
          )}
        </>
      )}
    </div>
  );
}
