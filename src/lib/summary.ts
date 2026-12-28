import type { HardwareInfo, MonitoringSample, MonitoringSummary } from "../types";

function maxOrNull(values: (number | null | undefined)[]): number | null {
  const nums = values.filter((v): v is number => typeof v === "number" && Number.isFinite(v));
  return nums.length ? Math.max(...nums) : null;
}

function minOrNull(values: (number | null | undefined)[]): number | null {
  const nums = values.filter((v): v is number => typeof v === "number" && Number.isFinite(v));
  return nums.length ? Math.min(...nums) : null;
}

function avg(values: number[]): number {
  if (!values.length) return 0;
  return values.reduce((a, b) => a + b, 0) / values.length;
}

function round1(n: number): number {
  return Math.round(n * 10) / 10;
}

/**
 * Build the MonitoringSummary that the diagnostics engine receives.
 * It only uses real samples from the current session and never invents a value.
 */
export function summarizeSamples(samples: MonitoringSample[], hardware?: HardwareInfo | null): MonitoringSummary {
  const empty: MonitoringSummary = {
    sampleCount: 0,
    windowSeconds: 0,
    cpuAvgPercent: 0,
    cpuMaxPercent: 0,
    cpuSamplesAbove90: 0,
    cpuTempMaxC: null,
    memAvgPercent: 0,
    memMaxPercent: 0,
    memMinAvailablePercent: null,
    swapUsedPercentMax: null,
    gpuTempMaxC: null,
    gpuUtilMaxPercent: null,
    diskReadMaxMbS: null,
    diskWriteMaxMbS: null,
    diskBusyPercentMax: null,
    batteryHealthPercent: hardware?.battery?.healthPercent ?? null,
    batteryCycleCount: hardware?.battery?.cycleCount ?? null,
    cpuThrottleSuspected: false,
  };
  if (!samples.length) return empty;

  const cpu = samples.map((s) => s.cpuUtilizationPercent);
  const mem = samples.map((s) => s.memoryUtilizationPercent);
  const first = new Date(samples[0].timestamp).getTime();
  const last = new Date(samples[samples.length - 1].timestamp).getTime();
  const windowSeconds = Number.isFinite(first) && Number.isFinite(last) && last >= first ? Math.round((last - first) / 1000) : 0;

  const memMinAvailable = minOrNull(
    samples.map((s) => (s.memoryTotalBytes > 0 ? ((s.memoryTotalBytes - s.memoryUsedBytes) / s.memoryTotalBytes) * 100 : null)),
  );
  const swapMax = maxOrNull(
    samples.map((s) => (s.swapTotalBytes > 0 ? (s.swapUsedBytes / s.swapTotalBytes) * 100 : null)),
  );
  const diskRead = maxOrNull(samples.map((s) => s.diskReadBytesPerSec / 1_048_576));
  const diskWrite = maxOrNull(samples.map((s) => s.diskWriteBytesPerSec / 1_048_576));

  // Thermal throttling evidence: high CPU temperature and a clock well below the rated maximum.
  const maxFreq = hardware?.cpu?.maxFrequencyMhz ?? null;
  const throttle = samples.some((s) => {
    const temp = s.cpuTemperatureC;
    if (temp === null || temp < 85) return false;
    if (maxFreq && maxFreq > 0 && s.cpuFrequencyMhz && s.cpuFrequencyMhz < maxFreq * 0.7) return true;
    return s.cpuUtilizationPercent >= 50 && temp >= 97;
  });

  return {
    sampleCount: samples.length,
    windowSeconds,
    cpuAvgPercent: round1(avg(cpu)),
    cpuMaxPercent: round1(Math.max(...cpu)),
    cpuSamplesAbove90: cpu.filter((v) => v >= 90).length,
    cpuTempMaxC: maxOrNull(samples.map((s) => s.cpuTemperatureC)),
    memAvgPercent: round1(avg(mem)),
    memMaxPercent: round1(Math.max(...mem)),
    memMinAvailablePercent: memMinAvailable === null ? null : round1(memMinAvailable),
    swapUsedPercentMax: swapMax === null ? null : round1(swapMax),
    gpuTempMaxC: maxOrNull(samples.map((s) => s.gpu?.temperatureC ?? null)),
    gpuUtilMaxPercent: maxOrNull(samples.map((s) => s.gpu?.utilizationPercent ?? hardware?.gpus?.[0]?.utilizationPercent ?? null)),
    diskReadMaxMbS: diskRead === null ? null : round1(diskRead),
    diskWriteMaxMbS: diskWrite === null ? null : round1(diskWrite),
    diskBusyPercentMax: null,
    batteryHealthPercent: hardware?.battery?.healthPercent ?? null,
    batteryCycleCount: hardware?.battery?.cycleCount ?? null,
    cpuThrottleSuspected: throttle,
  };
}

export interface SeriesStats {
  current: number | null;
  max: number | null;
  min: number | null;
  avg: number | null;
}

export function seriesStats(values: (number | null | undefined)[]): SeriesStats {
  const nums = values.filter((v): v is number => typeof v === "number" && Number.isFinite(v));
  if (!nums.length) return { current: null, max: null, min: null, avg: null };
  return {
    current: nums[nums.length - 1],
    max: Math.max(...nums),
    min: Math.min(...nums),
    avg: round1(nums.reduce((a, b) => a + b, 0) / nums.length),
  };
}

/** Trim history to the newest N samples for chart performance. */
export function tail<T>(items: T[], max: number): T[] {
  return items.length > max ? items.slice(items.length - max) : items;
}

