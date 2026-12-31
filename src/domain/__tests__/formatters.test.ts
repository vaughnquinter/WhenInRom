import { describe, expect, it } from "vitest";
import {
  formatBytes,
  formatDuration,
  formatEpoch,
  formatPercent,
  formatTailPath,
  getPercentColorClass,
} from "../formatters";

describe("formatBytes", () => {
  it("handles null, undefined, and zero", () => {
    expect(formatBytes(null)).toBe("—");
    expect(formatBytes(undefined)).toBe("—");
    expect(formatBytes(0)).toBe("0 B");
  });

  it("formats byte magnitudes cleanly", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1024)).toBe("1.0 KB");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(1048576)).toBe("1.0 MB");
    expect(formatBytes(1073741824)).toBe("1.0 GB");
  });
});

describe("formatPercent", () => {
  it("returns zeroed decimals when total is zero or negative", () => {
    expect(formatPercent(0, 0)).toBe("0.00");
    expect(formatPercent(5, 0, 1)).toBe("0.0");
    expect(formatPercent(1, -4, 0)).toBe("0");
  });

  it("formats percentages with custom decimal precision", () => {
    expect(formatPercent(0, 10)).toBe("0.00");
    expect(formatPercent(1, 3)).toBe("33.33");
    expect(formatPercent(1, 3, 1)).toBe("33.3");
    expect(formatPercent(10, 10, 0)).toBe("100");
    expect(formatPercent(10, 10, 2)).toBe("100.00");
  });
});

describe("getPercentColorClass", () => {
  it("returns expected color classes by completion threshold", () => {
    expect(getPercentColorClass(10, 10)).toBe("text-amber-400 font-bold");
    expect(getPercentColorClass(9, 10)).toBe("text-emerald-400");
    expect(getPercentColorClass(7, 10)).toBe("text-sky-400");
    expect(getPercentColorClass(6, 10)).toBe("text-zinc-100");
    expect(getPercentColorClass(0, 0)).toBe("text-zinc-100");
  });
});

describe("formatTailPath", () => {
  it("keeps short paths intact and truncates deeper paths with original separator", () => {
    expect(formatTailPath("C:\\ROMs\\SNES", 3)).toBe("C:\\ROMs\\SNES");
    expect(formatTailPath("D:\\Games\\Retro\\Nintendo\\SNES", 3)).toBe("...Retro\\Nintendo\\SNES");
    expect(formatTailPath("/mnt/storage/roms/nintendo/snes", 2)).toBe("...nintendo/snes");
  });
});

describe("formatEpoch", () => {
  it("falls back to input when epoch string is invalid or non-positive", () => {
    expect(formatEpoch("not-a-number")).toBe("not-a-number");
    expect(formatEpoch("0")).toBe("0");
    expect(formatEpoch("-10")).toBe("-10");
  });

  it("formats valid epoch timestamps into a non-empty locale string", () => {
    const formatted = formatEpoch("1700000000");
    expect(formatted).not.toBe("1700000000");
    expect(formatted.length).toBeGreaterThan(0);
  });
});

describe("formatDuration", () => {
  it("formats play-time durations cleanly", () => {
    expect(formatDuration(null)).toBe("0m");
    expect(formatDuration(0)).toBe("0m");
    expect(formatDuration(30)).toBe("< 1m");
    expect(formatDuration(120)).toBe("2m");
    expect(formatDuration(3600)).toBe("1h");
    expect(formatDuration(5400)).toBe("1h 30m");
  });
});
