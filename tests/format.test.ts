import { describe, expect, it } from "vitest";
import { clamp, formatBps, formatBytes, formatDuration, formatLevel, formatPercent } from "../src/lib/format";

describe("format", () => {
  it("formats bytes and rates", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(10 * 1024 * 1024)).toBe("10.0 MB");
    expect(formatBps(2048)).toBe("2.0 KB/s");
    expect(formatBytes(Number.NaN)).toBe("—");
  });

  it("formats durations", () => {
    expect(formatDuration(0)).toBe("0:00");
    expect(formatDuration(65_000)).toBe("1:05");
    expect(formatDuration(3_661_000)).toBe("1:01:01");
    expect(formatDuration(-1)).toBe("0:00");
  });

  it("shows 0..1 audio levels as percentages", () => {
    expect(formatLevel(0.7)).toBe("70%");
    expect(formatLevel(0)).toBe("0%");
    expect(formatLevel(1)).toBe("100%");
  });

  it("clamps and rounds percents", () => {
    expect(clamp(12, 0, 10)).toBe(10);
    expect(clamp(Number.NaN, 0, 1)).toBe(0);
    expect(formatPercent(12.4)).toBe("12%");
  });
});
