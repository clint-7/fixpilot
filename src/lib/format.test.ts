import { describe, expect, it } from "vitest";
import { clampPercent, formatBytes, formatRate, formatMHz, formatSpeedBits, formatTemp, formatUptime, humanize, relativeTime } from "./format";
import { summarizeSamples } from "./summary";
import type { MonitoringSample } from "../types";

function sample(overrides: Partial<MonitoringSample> = {}): MonitoringSample {
  return {
    timestamp: "2026-01-01T10:00:00Z",
    uptimeSeconds: 100,
    cpuUtilizationPercent: 10,
    cpuPerCore: [10],
    cpuFrequencyMhz: 4000,
    cpuTemperatureC: 45,
    cpuPowerWatts: null,
    memoryUsedBytes: 4 * 1024 ** 3,
    memoryTotalBytes: 16 * 1024 ** 3,
    memoryUtilizationPercent: 25,
    swapUsedBytes: 0,
    swapTotalBytes: 2 * 1024 ** 3,
    gpu: null,
    diskReadBytesPerSec: 0,
    diskWriteBytesPerSec: 0,
    networkReceivedBytesPerSec: 0,
    networkTransmittedBytesPerSec: 0,
    temperatures: [],
    fans: [],
    clocks: [],
    batteryPercent: null,
    batteryStatus: null,
    batteryPowerWatts: null,
    batteryTimeRemainingMin: null,
    ...overrides,
  };
}

describe("format helpers", () => {
  it("formats bytes with binary units", () => {
    expect(formatBytes(16 * 1024 ** 3)).toBe("16.0 GB");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(null)).toBe("Not available");
    expect(formatRate(2 * 1024 ** 2)).toBe("2.0 MB/s");
  });

  it("formats uptime and durations", () => {
    expect(formatUptime(90061)).toBe("1 d 1 h");
    expect(formatUptime(3661)).toBe("1 h 1 min");
    expect(formatUptime(75)).toBe("1 min 15 s");
    expect(formatUptime(0)).toBe("—");
  });

  it("formats frequency, temperature and link speed", () => {
    expect(formatMHz(3600)).toBe("3.60 GHz");
    expect(formatMHz(800)).toBe("800 MHz");
    expect(formatMHz(null)).toBe("Not available");
    expect(formatTemp(64.24)).toBe("64.2 °C");
    expect(formatSpeedBits(1_000_000_000)).toBe("1.0 Gbps");
    expect(formatSpeedBits(100_000_000)).toBe("100 Mbps");
  });

  it("clamps percentages and humanizes enum values", () => {
    expect(clampPercent(140)).toBe(100);
    expect(clampPercent(-3)).toBe(0);
    expect(humanize("thermal_throttling")).toBe("Thermal Throttling");
    expect(humanize(null)).toBe("Not available");
  });

  it("formats relative times", () => {
    const now = Date.parse("2026-01-01T12:00:00Z");
    expect(relativeTime("2026-01-01T11:59:30Z", now)).toBe("30 s ago");
    expect(relativeTime("2026-01-01T11:30:00Z", now)).toBe("30 min ago");
    expect(relativeTime(null, now)).toBe("—");
  });
});

describe("summarizeSamples", () => {
  it("returns an empty summary without samples", () => {
    const s = summarizeSamples([]);
    expect(s.sampleCount).toBe(0);
    expect(s.cpuTempMaxC).toBeNull();
    expect(s.cpuAvgPercent).toBe(0);
  });

  it("computes averages, peaks and window from real samples", () => {
    const samples = [
      sample({ timestamp: "2026-01-01T10:00:00Z", cpuUtilizationPercent: 20, cpuTemperatureC: 60, memoryUtilizationPercent: 40 }),
      sample({ timestamp: "2026-01-01T10:00:05Z", cpuUtilizationPercent: 95, cpuTemperatureC: 86, memoryUtilizationPercent: 50, gpu: { name: "GPU", utilizationPercent: 70, temperatureC: 75, memoryUsedBytes: null, memoryTotalBytes: null, coreClockMhz: null, memoryClockMhz: null, powerWatts: null } }),
      sample({ timestamp: "2026-01-01T10:00:10Z", cpuUtilizationPercent: 93, cpuTemperatureC: 84, memoryUtilizationPercent: 45, diskWriteBytesPerSec: 10 * 1024 * 1024, swapTotalBytes: 100, swapUsedBytes: 70 }),
    ];
    const s = summarizeSamples(samples);
    expect(s.sampleCount).toBe(3);
    expect(s.windowSeconds).toBe(10);
    expect(s.cpuAvgPercent).toBeCloseTo(69.3, 1);
    expect(s.cpuMaxPercent).toBe(95);
    expect(s.cpuSamplesAbove90).toBe(2);
    expect(s.cpuTempMaxC).toBe(86);
    expect(s.memMaxPercent).toBe(50);
    expect(s.gpuTempMaxC).toBe(75);
    expect(s.gpuUtilMaxPercent).toBe(70);
    expect(s.diskWriteMaxMbS).toBe(10);
    expect(s.swapUsedPercentMax).toBe(70);
    // 84 C with 4000 MHz is not throttling, and no hardware maximum was given.
    expect(s.cpuThrottleSuspected).toBe(false);
  });

  it("flags suspected throttling only with both high temperature and a low clock", () => {
    const hardware = { cpu: { maxFrequencyMhz: 4000 } } as never;
    const hot = [sample({ cpuTemperatureC: 92, cpuUtilizationPercent: 80 }), sample({ cpuTemperatureC: 93, cpuUtilizationPercent: 85, cpuFrequencyMhz: 2200 })];
    expect(summarizeSamples(hot, hardware).cpuThrottleSuspected).toBe(true);
    const cool = [sample({ cpuTemperatureC: 70, cpuUtilizationPercent: 80, cpuFrequencyMhz: 2200 })];
    expect(summarizeSamples(cool, hardware).cpuThrottleSuspected).toBe(false);
    const noClock = [sample({ cpuTemperatureC: 92, cpuUtilizationPercent: 30, cpuFrequencyMhz: 3900 })];
    expect(summarizeSamples(noClock, hardware).cpuThrottleSuspected).toBe(false);
  });

  it("tracks lowest available memory and battery values from hardware", () => {
    const samples = [
      sample({ memoryTotalBytes: 100, memoryUsedBytes: 95, memoryUtilizationPercent: 95 }),
      sample({ memoryTotalBytes: 100, memoryUsedBytes: 80, memoryUtilizationPercent: 80 }),
    ];
    const hardware = { battery: { healthPercent: 66, cycleCount: 500 } } as never;
    const s = summarizeSamples(samples, hardware);
    expect(s.memMinAvailablePercent).toBe(5);
    expect(s.memMaxPercent).toBe(95);
    expect(s.batteryHealthPercent).toBe(66);
    expect(s.batteryCycleCount).toBe(500);
  });
});
