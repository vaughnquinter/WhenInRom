import type { ExtraClassification, ExtraFileView } from "../types";

export interface ExtraCategoryMeta {
  key: ExtraClassification;
  label: string;
}

export const EXTRA_CATEGORIES: readonly ExtraCategoryMeta[] = [
  { key: "wrong_system", label: "Wrong System" },
  { key: "duplicate", label: "Duplicates" },
  { key: "hack", label: "Hacks & Trans" },
  { key: "disc_compressed", label: "Compressed Discs" },
  { key: "homebrew", label: "Homebrew" },
  { key: "bios", label: "BIOS" },
  { key: "prototype", label: "Prototypes" },
  { key: "unidentified", label: "Unidentified" },
];

export const EXTRA_FILTER_OPTIONS: readonly { key: string; label: string }[] = [
  { key: "all", label: "All" },
  ...EXTRA_CATEGORIES,
];

export function countExtrasByClassification(
  extras: ExtraFileView[]
): Record<string, number> {
  return extras.reduce<Record<string, number>>((acc, ex) => {
    acc[ex.classification] = (acc[ex.classification] ?? 0) + 1;
    return acc;
  }, {});
}

export function filterExtras(
  extras: ExtraFileView[],
  activeCategory: string,
  search: string
): ExtraFileView[] {
  const q = search.trim().toLowerCase();
  return extras.filter((ex) => {
    if (activeCategory !== "all" && ex.classification !== activeCategory) {
      return false;
    }
    if (!q) {
      return true;
    }
    return (
      ex.fileName.toLowerCase().includes(q) ||
      ex.systemName.toLowerCase().includes(q) ||
      (ex.matchedGameName ?? "").toLowerCase().includes(q) ||
      (ex.matchedSystemName ?? "").toLowerCase().includes(q)
    );
  });
}
