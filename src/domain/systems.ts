import type { SystemSummary } from "../types";
import { formatPercent } from "./formatters";

export type SystemSortKey = "name" | "pct" | "total";

export interface SplitSystemNameResult {
  manufacturer: string;
  consoleName: string;
  hasManufacturer: boolean;
}

export interface ManufacturerGroup {
  manufacturer: string;
  items: { sys: SystemSummary; consoleName: string }[];
}

export interface CollectionStats {
  hiddenEmptyCount: number;
  totalRoms: number;
  totalHave: number;
  totalMissing: number;
  totalBadHash: number;
  totalExtras: number;
  completionPct: string;
  haveBarWidth: number;
}

export function splitSystemName(name: string): SplitSystemNameResult {
  const idx = name.indexOf(" - ");
  if (idx > 0) {
    const manufacturer = name.slice(0, idx).trim();
    const consoleName = name.slice(idx + 3).trim();
    if (manufacturer && consoleName) {
      return { manufacturer, consoleName, hasManufacturer: true };
    }
  }
  return { manufacturer: "Other", consoleName: name.trim(), hasManufacturer: false };
}

export function filterVisibleSystems(
  systems: SystemSummary[],
  showEmptyFolders: boolean
): SystemSummary[] {
  if (showEmptyFolders) {
    return systems;
  }
  return systems.filter(
    (s) => !s.romFolder || s.folderHasFiles || s.haveCount > 0
  );
}

export function groupByManufacturer(
  systems: SystemSummary[]
): ManufacturerGroup[] {
  const map = new Map<string, { sys: SystemSummary; consoleName: string }[]>();
  for (const sys of systems) {
    const { manufacturer, consoleName } = splitSystemName(sys.name);
    const list = map.get(manufacturer) ?? [];
    list.push({ sys, consoleName });
    map.set(manufacturer, list);
  }
  return Array.from(map.entries())
    .sort(([a], [b]) => {
      if (a === "Other" && b !== "Other") return 1;
      if (b === "Other" && a !== "Other") return -1;
      return a.localeCompare(b);
    })
    .map(([manufacturer, items]) => ({
      manufacturer,
      items: [...items].sort((a, b) =>
        a.consoleName.localeCompare(b.consoleName)
      ),
    }));
}

export function sortSystems(
  systems: SystemSummary[],
  sortBy: SystemSortKey,
  filterText = ""
): SystemSummary[] {
  const q = filterText.trim().toLowerCase();
  const list = q
    ? systems.filter((s) => s.name.toLowerCase().includes(q))
    : systems;

  return [...list].sort((a, b) => {
    if (sortBy === "pct") {
      const pctA = a.totalRoms > 0 ? a.haveCount / a.totalRoms : 0;
      const pctB = b.totalRoms > 0 ? b.haveCount / b.totalRoms : 0;
      return pctB - pctA || a.name.localeCompare(b.name);
    }
    if (sortBy === "total") {
      return b.totalRoms - a.totalRoms || a.name.localeCompare(b.name);
    }
    return a.name.localeCompare(b.name);
  });
}

export function computeCollectionStats(
  allSystems: SystemSummary[],
  visibleSystems: SystemSummary[] = allSystems
): CollectionStats {
  const hiddenEmptyCount = Math.max(0, allSystems.length - visibleSystems.length);
  let totalRoms = 0;
  let totalHave = 0;
  let totalMissing = 0;
  let totalBadHash = 0;
  let totalExtras = 0;

  for (const s of visibleSystems) {
    totalRoms += s.totalRoms;
    totalHave += s.haveCount;
    totalMissing += s.missingCount;
    totalBadHash += s.badHashCount;
    totalExtras += s.extraCount;
  }

  return {
    hiddenEmptyCount,
    totalRoms,
    totalHave,
    totalMissing,
    totalBadHash,
    totalExtras,
    completionPct: formatPercent(totalHave, totalRoms, 1),
    haveBarWidth: totalRoms > 0 ? (totalHave / totalRoms) * 100 : 0,
  };
}
