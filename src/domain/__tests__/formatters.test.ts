import { describe, expect, it } from "vitest";
import { formatBytes, formatPercent, getPercentColorClass } from "../../api";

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
