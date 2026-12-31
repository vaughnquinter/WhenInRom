import type { IngestOptions, IngestPreview, IngestPreviewItem } from "../types";

export type EffectivePreviewState = "ready" | "already_placed" | "skipped" | "unmatched";

export type IngestActionLabel = "Move" | "Copy" | "Unzip" | "Extract";

export interface EvaluatedIngestItem {
  item: IngestPreviewItem;
  effectiveState: EffectivePreviewState;
  effectiveReason: string | null;
  actionLabel: IngestActionLabel | null;
  computedTargetName: string | null;
  selectable: boolean;
  selected: boolean;
  hasConflict: boolean;
  willTrashSourceArchive: boolean;
}

export interface IngestPreviewCounts {
  total: number;
  ready: number;
  selectedReady: number;
  alreadyPlaced: number;
  skipped: number;
  unmatched: number;
  verifiedReady: number;
  unverifiedOrMismatchReady: number;
  archiveCount: number;
  singleArchiveCount: number;
  sidecarCount: number;
  filteredBy1g1rCount: number;
  totalSelectedBytes: number;
  systemNames: string[];
}

export interface EvaluatedIngestPreview {
  items: EvaluatedIngestItem[];
  counts: IngestPreviewCounts;
}

const DISC_CONTAINERS = new Set(["chd", "rvz", "wia", "cso", "zso", "ciso"]);

function sanitizeBaseName(name: string): string {
  const parts = name.split(/[/\\]/);
  const base = parts[parts.length - 1] ?? name;
  return base.replace(/[<>:"/\\|?*]/g, "_").trim();
}

function getExtLower(name: string): string {
  const idx = name.lastIndexOf(".");
  if (idx < 0 || idx === name.length - 1) return "";
  return name.slice(idx + 1).toLowerCase();
}

export function computeCanonicalTargetName(
  canonicalRomName: string,
  gameName: string | null | undefined,
  actualExt: string
): string {
  const cleanRom = sanitizeBaseName(canonicalRomName);
  const extLower = actualExt.replace(/^\./, "").toLowerCase();
  if (!extLower) return cleanRom;
  const romExt = getExtLower(cleanRom);
  if (romExt === extLower) return cleanRom;

  if (DISC_CONTAINERS.has(extLower) && gameName) {
    const cleanGame = sanitizeBaseName(gameName);
    if (cleanGame) {
      return `${cleanGame}.${extLower}`;
    }
  }
  const dot = cleanRom.lastIndexOf(".");
  const stem = dot > 0 ? cleanRom.slice(0, dot) : cleanRom;
  return `${stem}.${extLower}`;
}

export function evaluateIngestPreview(
  preview: IngestPreview,
  options: IngestOptions,
  deselectedIds: Set<number>
): EvaluatedIngestPreview {
  const isCopy = options.transferMode === "copy";
  const evaluated: EvaluatedIngestItem[] = [];
  const activeParentIds = new Set<number>();

  let ready = 0;
  let selectedReady = 0;
  let alreadyPlaced = 0;
  let skipped = 0;
  let unmatched = 0;
  let verifiedReady = 0;
  let unverifiedOrMismatchReady = 0;
  let archiveCount = 0;
  let singleArchiveCount = 0;
  let sidecarCount = 0;
  let filteredBy1g1rCount = 0;
  let totalSelectedBytes = 0;
  const systemsSet = new Set<string>();

  for (const item of preview.items) {
    if (item.isSidecar) {
      sidecarCount += 1;
      continue;
    }
    if (
      item.archiveKind === "single_zip" ||
      item.archiveKind === "single_7z" ||
      item.archiveKind === "nested_zip"
    ) {
      archiveCount += 1;
    }
    if (item.archiveKind === "single_zip" || item.archiveKind === "single_7z") {
      singleArchiveCount += 1;
    }
    if (item.filteredBy1g1r) {
      filteredBy1g1rCount += 1;
    }

    const willExtract =
      item.archiveKind === "multi_zip" ||
      (options.extractArchives &&
        (item.archiveKind === "single_zip" ||
          item.archiveKind === "single_7z" ||
          item.archiveKind === "nested_zip"));

    const willTrashSourceArchive =
      !isCopy &&
      options.extractArchives &&
      (item.archiveKind === "single_zip" || item.archiveKind === "single_7z");

    const baseTargetName = willExtract ? (item.archiveMemberName ?? item.fileName) : item.fileName;

    const computedTargetName =
      item.matchStatus === "unmatched"
        ? null
        : options.renameToCanonical && item.canonicalRomName
          ? computeCanonicalTargetName(
              item.canonicalRomName,
              item.gameName,
              getExtLower(baseTargetName)
            )
          : baseTargetName;

    const hasConflict = (() => {
      if (item.alreadyInTargetFolder || item.matchStatus === "unmatched") return false;
      if (willExtract) {
        return options.renameToCanonical
          ? item.existingUnzippedCanonicalConflict
          : item.existingUnzippedConflict;
      }
      return options.renameToCanonical ? item.existingCanonicalConflict : item.existingConflict;
    })();

    const actionLabel: IngestActionLabel | null =
      item.matchStatus === "unmatched" || item.alreadyInTargetFolder
        ? null
        : item.archiveKind === "multi_zip" ||
            (item.archiveKind === "nested_zip" && !options.extractArchives)
          ? "Extract"
          : willExtract
            ? "Unzip"
            : isCopy
              ? "Copy"
              : "Move";

    let effectiveState: EffectivePreviewState;
    let effectiveReason: string | null = null;
    let selectable = true;

    if (item.matchStatus === "unmatched") {
      effectiveState = "unmatched";
      effectiveReason = item.skipReason ?? "No match found in any imported DAT";
      selectable = false;
      unmatched += 1;
    } else if (item.skipReason) {
      effectiveState = "skipped";
      effectiveReason = item.skipReason;
      selectable = false;
      skipped += 1;
    } else if (options.apply1g1rFilter && item.filteredBy1g1r) {
      effectiveState = "skipped";
      effectiveReason = "Filtered by 1G1R (not preferred region/revision)";
      selectable = false;
      skipped += 1;
    } else if (options.verifiedOnly && item.matchStatus !== "have") {
      effectiveState = "skipped";
      effectiveReason = "Skipped (verified hash matches only)";
      selectable = false;
      skipped += 1;
    } else if (item.alreadyInTargetFolder) {
      effectiveState = "already_placed";
      effectiveReason =
        item.matchStatus === "have"
          ? "Already in linked system folder"
          : "Already in linked system folder (fallback match)";
      selectable = false;
      alreadyPlaced += 1;
    } else if (hasConflict && options.conflictPolicy === "skip") {
      effectiveState = "skipped";
      effectiveReason = "File already exists in destination folder";
      selectable = false;
      skipped += 1;
    } else {
      effectiveState = "ready";
      if (hasConflict && options.conflictPolicy === "overwrite") {
        effectiveReason = "Will replace existing file (sent to Recycle Bin)";
      } else if (hasConflict && options.conflictPolicy === "keep_both") {
        effectiveReason = "Will save with numbered suffix to keep both";
      } else if (item.willCreateTargetFolder && willTrashSourceArchive) {
        effectiveReason =
          "Will create linked system folder; extracts ROM and sends original archive to Recycle Bin";
      } else if (willTrashSourceArchive) {
        effectiveReason = "Extracts ROM; original archive sent to Recycle Bin";
      } else if (item.willCreateTargetFolder) {
        effectiveReason = "Will create linked system folder on disk";
      }
      ready += 1;
      if (item.matchStatus === "have") verifiedReady += 1;
      else unverifiedOrMismatchReady += 1;
      if (item.systemName) systemsSet.add(item.systemName);
    }

    const selected = selectable && !deselectedIds.has(item.id);
    if (selected) {
      selectedReady += 1;
      totalSelectedBytes += item.fileSize;
      activeParentIds.add(item.id);
    }

    evaluated.push({
      item,
      effectiveState,
      effectiveReason,
      actionLabel,
      computedTargetName,
      selectable,
      selected,
      hasConflict,
      willTrashSourceArchive,
    });
  }

  for (const item of preview.items) {
    if (!item.isSidecar) continue;
    const parentActive = item.pairedParentId != null && activeParentIds.has(item.pairedParentId);
    const hasConflict = item.existingConflict;
    let effectiveState: EffectivePreviewState = "ready";
    let effectiveReason: string | null = "Disc sidecar paired with ROM";
    let selectable = true;

    if (!options.includeSidecars) {
      effectiveState = "skipped";
      effectiveReason = "Sidecars excluded";
      selectable = false;
      skipped += 1;
    } else if (!parentActive) {
      effectiveState = "skipped";
      effectiveReason = "Paired ROM is not selected";
      selectable = false;
      skipped += 1;
    } else if (hasConflict && options.conflictPolicy === "skip") {
      effectiveState = "skipped";
      effectiveReason = "Sidecar already exists in destination folder";
      selectable = false;
      skipped += 1;
    } else {
      ready += 1;
      if (item.systemName) systemsSet.add(item.systemName);
    }

    const selected = selectable && !deselectedIds.has(item.id);
    if (selected) {
      selectedReady += 1;
      totalSelectedBytes += item.fileSize;
    }

    evaluated.push({
      item,
      effectiveState,
      effectiveReason,
      actionLabel: isCopy ? "Copy" : "Move",
      computedTargetName: item.fileName,
      selectable,
      selected,
      hasConflict,
      willTrashSourceArchive: false,
    });
  }

  return {
    items: evaluated,
    counts: {
      total: preview.items.length,
      ready,
      selectedReady,
      alreadyPlaced,
      skipped,
      unmatched,
      verifiedReady,
      unverifiedOrMismatchReady,
      archiveCount,
      singleArchiveCount,
      sidecarCount,
      filteredBy1g1rCount,
      totalSelectedBytes,
      systemNames: Array.from(systemsSet).sort(),
    },
  };
}
