import { useEffect, useRef, useState } from "react";
import { AlertTriangle, Clock, Cpu, Gauge, HardDrive, MemoryStick, Play, Square, Trash2 } from "lucide-react";
import { useApp } from "../state/AppContext";
import { api } from "../lib/api";
import { runGpuBenchmark } from "../lib/gpuBenchmark";
import { Badge, Button, Card, EmptyState, InfoNote, Modal, PageHeader, SectionTitle, Spinner, Table, cx } from "../components/ui";
import { formatDateTime, formatDuration } from "../lib/format";
import type { BenchmarkResult, BenchmarkMetric } from "../types";

type Kind = "cpu" | "ram" | "storage" | "gpu";

const BENCHMARKS: { kind: Kind; title: string; icon: typeof Cpu; duration: string; text: string; runner: string }[] = [
  {
    kind: "cpu",
    title: "CPU benchmark",
    icon: Cpu,
    duration: "≈ 6 seconds",
    text: "Measures integer throughput (xorshift and multiply-add mix). A single-core phase runs first, then all logical processors together. Shows single-core score, multi-core score and scaling.",
    runner: "Native Rust worker threads",
  },
  {
    kind: "ram",
    title: "RAM benchmark",
    icon: MemoryStick,
    duration: "≈ 3 seconds",
    text: "Copies 32–128 MiB buffers (based on installed memory) between two arrays and measures copy bandwidth, then verifies the copied data.",
    runner: "Native Rust, one thread",
  },
  {
    kind: "storage",
    title: "Storage benchmark",
    icon: HardDrive,
    duration: "≈ 3–8 seconds",
    text: "Writes a 64 MiB temporary file in the system temp folder, flushes it to disk, reads it back and deletes it. Non-destructive: no existing files are touched.",
    runner: "Native Rust",
  },
  {
    kind: "gpu",
    title: "GPU benchmark",
    icon: Gauge,
    duration: "≈ 7 seconds",
    text: "Renders a heavy WebGL fragment shader (300 loop iterations per pixel) off-screen in the app window and measures completed frames per second. Results depend on the GPU, its driver and the WebView.",
    runner: "WebGL in the app window",
  },
];

interface RunningState {
  kind: Kind;
  elapsedMs: number;
  detail: string;
}

export default function Performance() {
  const { benchmarks, reloadBenchmarks, refreshSystem, toast } = useApp();
  const [confirmKind, setConfirmKind] = useState<Kind | null>(null);
  const [running, setRunning] = useState<RunningState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [expanded, setExpanded] = useState<string | null>(null);
  const gpuSignal = useRef<{ cancelled: boolean } | null>(null);

  // Elapsed timer for the running test.
  useEffect(() => {
    if (!running) return;
    const started = performance.now() - running.elapsedMs;
    const id = window.setInterval(() => {
      setRunning((cur) => (cur ? { ...cur, elapsedMs: performance.now() - started } : cur));
    }, 100);
    return () => window.clearInterval(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [running?.kind]);

  const saveResult = async (result: BenchmarkResult) => {
    const saved = await api.saveBenchmarkResult(result);
    await reloadBenchmarks();
    toast(`${saved.label}: ${saved.score.toFixed(1)} ${saved.scoreUnit}`, "ok");
  };

  const start = async (kind: Kind) => {
    setConfirmKind(null);
    setError(null);
    setRunning({ kind, elapsedMs: 0, detail: kind === "gpu" ? "Starting WebGL…" : "Running…" });
    try {
      if (kind === "gpu") {
        const signal = { cancelled: false };
        gpuSignal.current = signal;
        const out = await runGpuBenchmark({
          durationMs: 7000,
          signal,
          onProgress: (frames) => setRunning((cur) => (cur ? { ...cur, detail: `${frames} frames rendered` } : cur)),
        });
        gpuSignal.current = null;
        const metrics: BenchmarkMetric[] = [
          { label: "Frame rate", value: `${out.fps.toFixed(2)} frames/s` },
          { label: "Shader throughput", value: `${out.gops.toFixed(1)} G iterations/s` },
          { label: "Frames rendered", value: `${out.frames} in ${out.seconds.toFixed(2)} s` },
          { label: "Render resolution", value: `${out.width} × ${out.height}` },
          { label: "Work per pixel", value: `${out.iterationsPerPixel} loop iterations per frame` },
          { label: "WebGL renderer", value: out.renderer },
          { label: "WebGL vendor", value: out.vendor },
        ];
        if (out.stopped) metrics.push({ label: "State", value: "Stopped early by user; score covers the completed time" });
        await saveResult({
          id: "",
          kind: "gpu",
          label: "GPU benchmark (WebGL)",
          score: Math.round(out.fps * 100) / 100,
          scoreUnit: "frames/s",
          durationMs: Math.round(out.seconds * 1000),
          stopped: out.stopped,
          metrics,
          conditions: [
            "Test: WebGL fragment shader workload in the FixPilot app window",
            `Renderer: ${out.renderer}`,
            `Resolution: ${out.width} × ${out.height}`,
            "Frame rate depends on the GPU, its driver, the WebView version, power mode and background load.",
            "FixPilot version 1.0.0",
          ],
          createdAt: new Date().toISOString(),
        });
      } else {
        const result = await api.runBenchmark(kind);
        await reloadBenchmarks();
        toast(`${result.label}: ${result.score.toFixed(1)} ${result.scoreUnit}${result.stopped ? " (stopped early)" : ""}`, "ok");
      }
      void refreshSystem(false);
    } catch (e) {
      setError(e instanceof Error ? e.message : typeof e === "string" ? e : JSON.stringify(e));
    } finally {
      gpuSignal.current = null;
      setRunning(null);
    }
  };

  const stop = async () => {
    if (!running) return;
    if (running.kind === "gpu") {
      if (gpuSignal.current) gpuSignal.current.cancelled = true;
      setRunning((cur) => (cur ? { ...cur, detail: "Stopping…" } : cur));
    } else {
      try {
        await api.stopBenchmark();
        setRunning((cur) => (cur ? { ...cur, detail: "Stopping…" } : cur));
      } catch (e) {
        toast(`Could not stop the test: ${String(e)}`, "danger");
      }
    }
  };

  const removeBenchmark = async (id: string) => {
    try {
      await api.deleteBenchmark(id);
      await reloadBenchmarks();
      toast("Benchmark result deleted.", "ok");
    } catch (e) {
      toast(`Could not delete result: ${String(e)}`, "danger");
    }
  };

  const confirmInfo = BENCHMARKS.find((b) => b.kind === confirmKind);

  return (
    <div className="space-y-5">
      <PageHeader
        title="Performance"
        subtitle="Optional benchmark modules. Tests are short, non-destructive and only run when you start them. You can stop any test. Results are saved locally and never uploaded."
      />

      {error && <InfoNote tone="danger">Benchmark failed: {error}</InfoNote>}
      {running && (
        <InfoNote tone="warn">
          A test is running ({BENCHMARKS.find((x) => x.kind === running.kind)?.title ?? running.kind}). The computer can feel slower and fans can become louder. Do not close FixPilot until the test ends or you stop it.
        </InfoNote>
      )}

      <div className="grid gap-4 lg:grid-cols-2">
        {BENCHMARKS.map((b) => {
          const Icon = b.icon;
          const isRunning = running?.kind === b.kind;
          const blocked = running !== null && !isRunning;
          const latest = benchmarks.find((x) => x.kind === b.kind);
          return (
            <Card key={b.kind} className={cx(isRunning && "border-accent/50 ring-1 ring-accent/25")}>
              <div className="flex items-start justify-between gap-3">
                <div className="flex items-start gap-3">
                  <div className="rounded-xl border border-line bg-raised p-2.5 text-accent">
                    <Icon size={20} />
                  </div>
                  <div>
                    <h3 className="text-[15px] font-semibold text-ink">{b.title}</h3>
                    <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[11px] text-muted">
                      <span className="inline-flex items-center gap-1"><Clock size={11} /> {b.duration}</span>
                      <span>·</span>
                      <span>{b.runner}</span>
                    </div>
                  </div>
                </div>
                {latest && (
                  <div className="text-right">
                    <div className="text-lg font-semibold tabular-nums text-ink">{latest.score.toFixed(latest.kind === "gpu" ? 2 : 1)}</div>
                    <div className="text-[10px] uppercase tracking-wide text-muted">{latest.scoreUnit}</div>
                  </div>
                )}
              </div>
              <p className="mt-3 text-[13px] leading-relaxed text-muted">{b.text}</p>

              {isRunning && (
                <div className="mt-4 rounded-xl border border-accent/30 bg-accent/10 p-3">
                  <div className="flex items-center justify-between text-xs font-medium text-accent">
                    <span className="inline-flex items-center gap-2"><Spinner /> {running.detail}</span>
                    <span className="tabular-nums">{formatDuration(running.elapsedMs / 1000)}</span>
                  </div>
                  <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-accent/15">
                    <div className="h-full w-1/3 animate-pulse rounded-full bg-accent" />
                  </div>
                </div>
              )}

              <div className="mt-4 flex flex-wrap items-center gap-2">
                {isRunning ? (
                  <Button variant="danger" icon={<Square size={13} />} onClick={() => void stop()}>
                    Stop test
                  </Button>
                ) : (
                  <Button variant="primary" icon={<Play size={14} />} onClick={() => setConfirmKind(b.kind)} disabled={blocked} title={blocked ? "Stop the running test first" : undefined}>
                    Run benchmark
                  </Button>
                )}
                {latest && !isRunning && (
                  <Button variant="ghost" size="sm" onClick={() => setExpanded((cur) => (cur === b.kind ? null : b.kind))}>
                    {expanded === b.kind ? "Hide last result" : "Show last result"}
                  </Button>
                )}
                {latest && <span className="ml-auto text-[11px] text-muted">{formatDateTime(latest.createdAt)}</span>}
              </div>

              {latest && expanded === b.kind && !isRunning && (
                <div className="fp-fade mt-4 space-y-3 border-t border-line pt-4">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Badge tone="accent">{latest.score.toFixed(latest.kind === "gpu" ? 2 : 1)} {latest.scoreUnit}</Badge>
                    <Badge tone="muted">Duration {formatDuration(latest.durationMs / 1000)}</Badge>
                    {latest.stopped && <Badge tone="warn">Stopped early</Badge>}
                  </div>
                  <div className="grid gap-x-6 gap-y-1 sm:grid-cols-2">
                    {latest.metrics.map((m, i) => (
                      <div key={i} className="flex justify-between gap-3 border-b border-line/60 py-1.5 text-xs">
                        <span className="text-muted">{m.label}</span>
                        <span className="min-w-0 break-words text-right text-ink">{m.value}</span>
                      </div>
                    ))}
                  </div>
                  <div>
                    <div className="mb-1 text-[11px] font-semibold uppercase tracking-wide text-muted">Test conditions</div>
                    <ul className="space-y-1">
                      {latest.conditions.map((c, i) => (
                        <li key={i} className="text-[11px] leading-relaxed text-muted">• {c}</li>
                      ))}
                    </ul>
                  </div>
                </div>
              )}
            </Card>
          );
        })}
      </div>

      <Card>
        <SectionTitle title="Benchmark history" subtitle="Saved on this computer only. Delete any entry you do not need." />
        {benchmarks.length ? (
          <Table head={["Test", "Score", "Duration", "When", "State", ""]}>
            {benchmarks.map((b) => (
              <tr key={b.id}>
                <td className="px-3 py-2 font-medium text-ink">{b.label}</td>
                <td className="px-3 py-2 text-right tabular-nums">
                  {b.score.toFixed(b.kind === "gpu" ? 2 : 1)} <span className="text-xs text-muted">{b.scoreUnit}</span>
                </td>
                <td className="px-3 py-2 text-right tabular-nums">{formatDuration(b.durationMs / 1000)}</td>
                <td className="px-3 py-2 text-right text-xs text-muted">{formatDateTime(b.createdAt)}</td>
                <td className="px-3 py-2 text-right">{b.stopped ? <Badge tone="warn">Stopped early</Badge> : <Badge tone="ok">Complete</Badge>}</td>
                <td className="px-3 py-2 text-right">
                  <button type="button" onClick={() => void removeBenchmark(b.id)} className="rounded-lg p-1.5 text-muted hover:bg-danger/10 hover:text-danger" title="Delete this result" aria-label="Delete this result">
                    <Trash2 size={14} />
                  </button>
                </td>
              </tr>
            ))}
          </Table>
        ) : (
          <EmptyState icon={<Gauge size={20} />} title="No benchmark results yet" text="Run a benchmark above. Results show the score, duration, test conditions and history." />
        )}
      </Card>

      <Modal
        open={confirmKind !== null}
        title={`Start ${confirmInfo?.title ?? "benchmark"}?`}
        onClose={() => setConfirmKind(null)}
        footer={
          <>
            <Button variant="secondary" onClick={() => setConfirmKind(null)}>
              Cancel
            </Button>
            <Button variant="primary" icon={<Play size={14} />} onClick={() => confirmKind && void start(confirmKind)}>
              Start test
            </Button>
          </>
        }
      >
        {confirmInfo && (
          <div className="space-y-3 text-[13px] leading-relaxed text-ink">
            <div className="flex items-start gap-2.5 rounded-xl border border-warn/30 bg-warn/10 p-3 text-warn">
              <AlertTriangle size={17} className="mt-0.5 shrink-0" />
              <div>
                This test puts a heavy load on your computer for about {confirmInfo.duration.replace("≈ ", "")}. The computer can become slow to respond and fans can become louder.
              </div>
            </div>
            <p>{confirmInfo.text}</p>
            <ul className="list-disc space-y-1 pl-5 text-muted">
              <li>Save open work and close heavy programs before you start.</li>
              <li>Keep the computer plugged in and on a hard, ventilated surface.</li>
              <li>You can stop the test at any time with the Stop button.</li>
              <li>No system settings, drivers or existing files are changed.</li>
            </ul>
          </div>
        )}
      </Modal>
    </div>
  );
}
