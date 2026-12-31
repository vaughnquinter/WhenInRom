import { describe, expect, it } from "vitest";
import { getSystemVisual } from "../systemVisuals";

describe("getSystemVisual", () => {
  it("resolves known catalog ids and system names", () => {
    expect(getSystemVisual("Nintendo - Super Nintendo Entertainment System", "snes").code).toBe(
      "SNES"
    );
    expect(getSystemVisual("Sony - PlayStation").silhouette).toBe("ps1");
    expect(getSystemVisual("Sega - Dreamcast").silhouette).toBe("dreamcast");
    expect(getSystemVisual("Nintendo - GameCube", "gc").code).toBe("GC");
  });

  it("falls back cleanly for custom systems", () => {
    const custom = getSystemVisual("Custom - Homebrew");
    expect(custom.code.length).toBeGreaterThan(0);
    expect(custom.silhouette).toBe("cartridge");
  });
});
