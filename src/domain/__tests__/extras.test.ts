import { describe, expect, it } from "vitest";
import type { ExtraFileView } from "../../types";
import {
  EXTRA_CATEGORIES,
  EXTRA_FILTER_OPTIONS,
  countExtrasByClassification,
  filterExtras,
} from "../extras";

function makeExtra(
  overrides: Partial<ExtraFileView> & {
    id: number;
    classification: ExtraFileView["classification"];
  }
): ExtraFileView {
  const { id, classification, ...rest } = overrides;
  return {
    id,
    systemId: 1,
    systemName: "Nintendo - SNES",
    filePath: "C:\\ROMs\\SNES\\extra.sfc",
    fileName: "extra.sfc",
    archiveMember: null,
    fileSize: 1024,
    crc: "1234abcd",
    sha1: null,
    reason: "Unmatched",
    classification,
    matchedSystemName: null,
    matchedGameName: null,
    ...rest,
  };
}

describe("EXTRA_CATEGORIES & EXTRA_FILTER_OPTIONS", () => {
  it("includes all 8 extra classifications plus the all option", () => {
    expect(EXTRA_CATEGORIES).toHaveLength(8);
    expect(EXTRA_FILTER_OPTIONS[0]).toEqual({ key: "all", label: "All" });
    expect(EXTRA_FILTER_OPTIONS).toHaveLength(9);
  });
});

describe("countExtrasByClassification", () => {
  it("counts extras grouped by classification", () => {
    const extras = [
      makeExtra({ id: 1, classification: "duplicate" }),
      makeExtra({ id: 2, classification: "duplicate" }),
      makeExtra({ id: 3, classification: "wrong_system" }),
      makeExtra({ id: 4, classification: "bios" }),
    ];

    expect(countExtrasByClassification(extras)).toEqual({
      duplicate: 2,
      wrong_system: 1,
      bios: 1,
    });
  });
});

describe("filterExtras", () => {
  const extras = [
    makeExtra({
      id: 1,
      classification: "wrong_system",
      fileName: "Sonic (USA).md",
      systemName: "Nintendo - SNES",
      matchedSystemName: "Sega - Mega Drive - Genesis",
      matchedGameName: "Sonic The Hedgehog (USA, Europe)",
    }),
    makeExtra({
      id: 2,
      classification: "duplicate",
      fileName: "Super Mario World (Copy).sfc",
      systemName: "Nintendo - SNES",
    }),
    makeExtra({
      id: 3,
      classification: "hack",
      fileName: "Chrono Trigger [T-En].sfc",
      systemName: "Nintendo - SNES",
    }),
  ];

  it("filters by classification and search query across filenames and matched fields", () => {
    expect(filterExtras(extras, "all", "")).toHaveLength(3);
    expect(filterExtras(extras, "duplicate", "").map((e) => e.id)).toEqual([2]);
    expect(filterExtras(extras, "all", "mega drive").map((e) => e.id)).toEqual([1]);
    expect(filterExtras(extras, "all", "hedgehog").map((e) => e.id)).toEqual([1]);
    expect(filterExtras(extras, "hack", "chrono").map((e) => e.id)).toEqual([3]);
    expect(filterExtras(extras, "duplicate", "chrono")).toEqual([]);
  });
});
