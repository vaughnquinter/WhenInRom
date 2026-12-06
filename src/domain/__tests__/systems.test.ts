import { describe, expect, it } from "vitest";
import type { SystemSummary } from "../../types";
import {
  computeCollectionStats,
  filterVisibleSystems,
  groupByManufacturer,
  sortSystems,
  splitSystemName,
} from "../systems";

function makeSystem(
  overrides: Partial<SystemSummary> & { id: number; name: string }
): SystemSummary {
  const { id, name, ...rest } = overrides;
  return {
    id,
    name,
    description: "",
    version: "1.0",
    datPath: "dats/test.dat",
    romFolder: "C:\\ROMs\\Test",
    lastScanned: null,
    totalRoms: 100,
    haveCount: 0,
    missingCount: 100,
    badHashCount: 0,
    extraCount: 0,
    folderHasFiles: false,
    subcategories: [],
    ...rest,
  };
}

describe("splitSystemName", () => {
  it("splits manufacturer and console on the first separator", () => {
    expect(splitSystemName("Nintendo - Super Nintendo Entertainment System")).toEqual({
      manufacturer: "Nintendo",
      consoleName: "Super Nintendo Entertainment System",
      hasManufacturer: true,
    });
  });

  it("handles names with no separator or multiple separators", () => {
    expect(splitSystemName("Arcade")).toEqual({
      manufacturer: "Other",
      consoleName: "Arcade",
      hasManufacturer: false,
    });
    expect(splitSystemName("Sony - PlayStation - Classics")).toEqual({
      manufacturer: "Sony",
      consoleName: "PlayStation - Classics",
      hasManufacturer: true,
    });
  });
});

describe("filterVisibleSystems", () => {
  const populated = makeSystem({
    id: 1,
    name: "Nintendo - NES",
    folderHasFiles: true,
    haveCount: 0,
  });
  const emptyLinked = makeSystem({
    id: 2,
    name: "Nintendo - SNES",
    romFolder: "C:\\ROMs\\SNES",
    folderHasFiles: false,
    haveCount: 0,
  });
  const unlinked = makeSystem({
    id: 3,
    name: "Sega - Genesis",
    romFolder: null,
    folderHasFiles: false,
    haveCount: 0,
  });
  const hasMatchedWithoutFlag = makeSystem({
    id: 4,
    name: "Sony - PSP",
    romFolder: "C:\\ROMs\\PSP",
    folderHasFiles: false,
    haveCount: 12,
  });

  it("returns all systems when showEmptyFolders is true", () => {
    expect(
      filterVisibleSystems(
        [populated, emptyLinked, unlinked, hasMatchedWithoutFlag],
        true
      )
    ).toHaveLength(4);
  });

  it("hides only linked empty folders with zero haveCount when showEmptyFolders is false", () => {
    const visible = filterVisibleSystems(
      [populated, emptyLinked, unlinked, hasMatchedWithoutFlag],
      false
    );
    expect(visible.map((s) => s.id)).toEqual([1, 3, 4]);
  });
});

describe("groupByManufacturer", () => {
  it("groups alphabetically, sorts consoles inside groups, and puts Other last", () => {
    const groups = groupByManufacturer([
      makeSystem({ id: 1, name: "Sony - PlayStation" }),
      makeSystem({ id: 2, name: "Arcade" }),
      makeSystem({ id: 3, name: "Nintendo - Super Nintendo" }),
      makeSystem({ id: 4, name: "Nintendo - Game Boy" }),
    ]);

    expect(groups.map((g) => g.manufacturer)).toEqual([
      "Nintendo",
      "Sony",
      "Other",
    ]);
    expect(groups[0]?.items.map((i) => i.consoleName)).toEqual([
      "Game Boy",
      "Super Nintendo",
    ]);
  });
});

describe("sortSystems", () => {
  const sysA = makeSystem({
    id: 1,
    name: "Sega - Saturn",
    totalRoms: 200,
    haveCount: 100,
  });
  const sysB = makeSystem({
    id: 2,
    name: "Atari - 2600",
    totalRoms: 50,
    haveCount: 45,
  });
  const sysC = makeSystem({
    id: 3,
    name: "Nintendo - NES",
    totalRoms: 0,
    haveCount: 0,
  });

  it("filters by substring and sorts by name, pct, or total", () => {
    expect(sortSystems([sysA, sysB, sysC], "name").map((s) => s.id)).toEqual([
      2, 3, 1,
    ]);
    expect(sortSystems([sysA, sysB, sysC], "pct").map((s) => s.id)).toEqual([
      2, 1, 3,
    ]);
    expect(sortSystems([sysA, sysB, sysC], "total").map((s) => s.id)).toEqual([
      1, 2, 3,
    ]);
    expect(
      sortSystems([sysA, sysB, sysC], "name", "sega").map((s) => s.id)
    ).toEqual([1]);
  });
});

describe("computeCollectionStats", () => {
  it("aggregates totals, hidden count, and completion percentage", () => {
    const all = [
      makeSystem({
        id: 1,
        name: "Nintendo - NES",
        totalRoms: 100,
        haveCount: 75,
        missingCount: 20,
        badHashCount: 5,
        extraCount: 3,
      }),
      makeSystem({
        id: 2,
        name: "Sega - Genesis",
        totalRoms: 100,
        haveCount: 0,
        missingCount: 100,
        badHashCount: 0,
        extraCount: 1,
      }),
    ];
    const visible = [all[0]!];
    const stats = computeCollectionStats(all, visible);

    expect(stats).toEqual({
      hiddenEmptyCount: 1,
      totalRoms: 100,
      totalHave: 75,
      totalMissing: 20,
      totalBadHash: 5,
      totalExtras: 3,
      completionPct: "75.0",
      haveBarWidth: 75,
    });
  });
});
