import { useId } from "react";

export interface ChartSeries {
  label: string;
  color: string;
  values: (number | null)[];
  fill?: boolean;
}

interface ChartProps {
  series: ChartSeries[];
  height?: number;
  min?: number;
  max?: number;
  unit?: string;
  showAxis?: boolean;
  showLegend?: boolean;
  emptyText?: string;
}

const W = 600;

function buildSegments(values: (number | null)[], min: number, max: number, height: number): string[] {
  const n = values.length;
  if (!n) return [];
  const span = max - min || 1;
  const x = (i: number) => (n === 1 ? W : (i / (n - 1)) * W);
  const y = (v: number) => height - ((Math.min(max, Math.max(min, v)) - min) / span) * height;
  const segments: string[] = [];
  let d = "";
  values.forEach((v, i) => {
    if (v === null || !Number.isFinite(v)) {
      if (d) {
        segments.push(d);
        d = "";
      }
      return;
    }
    d += `${d ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)} `;
  });
  if (d) segments.push(d);
  return segments;
}

function niceMax(series: ChartSeries[], given?: number): number {
  if (given !== undefined) return given;
  let m = 0;
  for (const s of series) for (const v of s.values) if (v !== null && Number.isFinite(v)) m = Math.max(m, v);
  if (m <= 0) return 100;
  return m * 1.15;
}

export function LineChart({ series, height = 170, min = 0, max, unit = "", showAxis = true, showLegend = true, emptyText = "Waiting for samples…" }: ChartProps) {
  const gid = useId().replace(/:/g, "");
  const padLeft = showAxis ? 38 : 0;
  const padBottom = showAxis ? 18 : 0;
  const hasData = series.some((s) => s.values.some((v) => v !== null && Number.isFinite(v)));
  const yMax = niceMax(series, max);
  const ticks = [0, 0.25, 0.5, 0.75, 1].map((t) => min + (yMax - min) * t);
  const count = Math.max(1, ...series.map((s) => s.values.length));

  const fmtTick = (v: number) => {
    if (yMax >= 1000) return `${(v / 1000).toFixed(1)}k`;
    if (yMax >= 100) return v.toFixed(0);
    return v.toFixed(1);
  };

  return (
    <div className="w-full">
      <div className="relative w-full" style={{ height }}>
        {hasData ? (
          <svg viewBox={`0 0 ${padLeft + W} ${height + padBottom}`} preserveAspectRatio="none" className="h-full w-full overflow-visible" role="img" aria-label={series.map((s) => s.label).join(", ")}>
            <defs>
              {series.map((s, si) => (
                <linearGradient key={si} id={`${gid}-f${si}`} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor={s.color} stopOpacity="0.28" />
                  <stop offset="100%" stopColor={s.color} stopOpacity="0.02" />
                </linearGradient>
              ))}
            </defs>
            <g transform={`translate(${padLeft},0)`}>
              {showAxis &&
                ticks.map((t, i) => {
                  const y = height - ((t - min) / (yMax - min || 1)) * height;
                  return (
                    <g key={i}>
                      <line x1="0" x2={W} y1={y} y2={y} stroke="rgb(var(--line))" strokeOpacity="0.55" strokeDasharray={i === 0 ? undefined : "3 5"} vectorEffect="non-scaling-stroke" />
                      <text x="-8" y={y + 3} textAnchor="end" fontSize="10" fill="rgb(var(--muted))" style={{ fontVariantNumeric: "tabular-nums" }}>
                        {fmtTick(t)}
                      </text>
                    </g>
                  );
                })}
              {series.map((s, si) => {
                const segs = buildSegments(s.values, min, yMax, height);
                return (
                  <g key={si}>
                    {s.fill &&
                      segs.map((d, di) => {
                        // Close each segment to the baseline for a soft area fill.
                        const coords = d.trim().split(/\s+/);
                        const first = coords[0];
                        const last = coords[coords.length - 1];
                        if (!first || !last) return null;
                        const firstX = first.slice(1).split(",")[0];
                        const lastX = last.slice(1).split(",")[0];
                        return <path key={di} d={`${d} L${lastX},${height} L${firstX},${height} Z`} fill={`url(#${gid}-f${si})`} stroke="none" />;
                      })}
                    {segs.map((d, di) => (
                      <path key={di} d={d} fill="none" stroke={s.color} strokeWidth="2" strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
                    ))}
                  </g>
                );
              })}
              {series.map((s, si) => {
                const lastIdx = [...s.values].reverse().findIndex((v) => v !== null && Number.isFinite(v));
                if (lastIdx < 0) return null;
                const idx = s.values.length - 1 - lastIdx;
                const v = s.values[idx] as number;
                const cx = count === 1 ? W : (idx / (count - 1)) * W;
                const cy = height - ((Math.min(yMax, Math.max(min, v)) - min) / (yMax - min || 1)) * height;
                return <circle key={si} cx={cx} cy={cy} r="3" fill={s.color} stroke="rgb(var(--surface))" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />;
              })}
            </g>
            {showAxis && <line x1={padLeft} x2={padLeft + W} y1={height} y2={height} stroke="rgb(var(--line))" vectorEffect="non-scaling-stroke" />}
          </svg>
        ) : (
          <div className="flex h-full items-center justify-center rounded-xl border border-dashed border-line bg-raised/40 text-xs text-muted">{emptyText}</div>
        )}
        {showAxis && unit && hasData && (
          <span className="pointer-events-none absolute left-0 top-0 -translate-y-4 text-[10px] text-muted">{unit}</span>
        )}
      </div>
      {showLegend && (
        <div className="mt-2 flex flex-wrap gap-x-4 gap-y-1">
          {series.map((s, i) => {
            const last = [...s.values].reverse().find((v) => v !== null && Number.isFinite(v));
            return (
              <div key={i} className="flex items-center gap-1.5 text-xs">
                <span className="inline-block h-2 w-2 rounded-full" style={{ background: s.color }} />
                <span className="text-muted">{s.label}</span>
                {last !== undefined && last !== null && (
                  <span className="font-medium tabular-nums text-ink">
                    {last.toFixed(yMax >= 100 ? 0 : 1)}
                    {unit && unit !== "°C" && unit !== "%" ? ` ${unit}` : unit}
                  </span>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
