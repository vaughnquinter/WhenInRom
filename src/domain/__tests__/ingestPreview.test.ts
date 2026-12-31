import { describe, expect, it } from "vitest";
import type { IngestOptions, IngestPreview, IngestPreviewItem } from "../../types";
import { computeCanonicalTargetName, evaluateIngestPreview } from "../ingestPreview";

function makeItem(overrides: Partial<IngestPreviewItem> = {}): IngestPreviewItem {
  return {
    id: 0,
    fileName: "ct.sfc",
    sourcePath: "D:\\Drop\\ct.sfc",
    archiveKind: "none",
    archiveMemberName: null,
    isSidecar: false,
    pairedParentId: null,
    fileSize: 1024,
    crc: "2d206bf7",
    md5: null,
    sha1: null,
    romId: 1,
    systemId: 1,
    systemName: "Nintendo - SNES",
    gameName: "Chrono Trigger (USA)",
    canonicalRomName: "Chrono Trigger (USA).sfc",
    targetFolder: "R:\\SNES",
    matchStatus: "have",
    matchMethod: "exact_crc",
    mismatchReason: null,
    alreadyInTargetFolder: false,
    willCreateTargetFolder: false,
    filteredBy1g1r: false,
    existingConflict: false,
    existingCanonicalConflict: false,
    existingUnzippedConflict: false,
    existingUnzippedCanonicalConflict: false,
    skipReason: null,
    ...overrides,
  };
}

const DEFAULT_OPTS: IngestOptions = {
  transferMode: "move",
  extractArchives: false,
  renameToCanonical: false,
  verifiedOnly: false,
  conflictPolicy: "skip",
  includeSidecars: true,
  apply1g1rFilter: true,
};

describe("ingestPreview helpers", () => {
  it("preserves container extensions on canonical rename", () => {
    expect(
      computeCanonicalTargetName("Chrono Trigger (USA).sfc", "Chrono Trigger (USA)", "zip")
    ).toBe("Chrono Trigger (USA).zip");
    expect(
      computeCanonicalTargetName("Ridge Racer (USA) (Track 1).bin", "Ridge Racer (USA)", "chd")
    ).toBe("Ridge Racer (USA).chd");
    expect(
      computeCanonicalTargetName("Chrono Trigger (USA).sfc", "Chrono Trigger (USA)", "sfc")
    ).toBe("Chrono Trigger (USA).sfc");
  });

  it("switches between Move, Copy, Unzip, and canonical rename live", () => {
    const preview: IngestPreview = {
      planId: "p1",
      totalFiles: 1,
      defaultApply1g1r: true,
      items: [
        makeItem({
          fileName: "short.zip",
          archiveKind: "single_zip",
          archiveMemberName: "inner.sfc",
          canonicalRomName: "Super Metroid (USA).sfc",
          gameName: "Super Metroid (USA)",
        }),
      ],
    };

    const keptZip = evaluateIngestPreview(
      preview,
      { ...DEFAULT_OPTS, transferMode: "copy", renameToCanonical: true },
      new Set()
    );
    expect(keptZip.items[0]?.actionLabel).toBe("Copy");
    expect(keptZip.items[0]?.computedTargetName).toBe("Super Metroid (USA).zip");
    expect(keptZip.items[0]?.willTrashSourceArchive).toBe(false);

    const unzippedMove = evaluateIngestPreview(
      preview,
      { ...DEFAULT_OPTS, transferMode: "move", extractArchives: true, renameToCanonical: true },
      new Set()
    );
    expect(unzippedMove.items[0]?.actionLabel).toBe("Unzip");
    expect(unzippedMove.items[0]?.computedTargetName).toBe("Super Metroid (USA).sfc");
    expect(unzippedMove.items[0]?.willTrashSourceArchive).toBe(true);
  });

  it("applies conflict policies, verifiedOnly, 1G1R filter, and deselection", () => {
    const preview: IngestPreview = {
      planId: "p2",
      totalFiles: 3,
      defaultApply1g1r: true,
      items: [
        makeItem({ id: 0, existingConflict: true }),
        makeItem({ id: 1, matchStatus: "bad_hash", mismatchReason: "content_mismatch" }),
        makeItem({ id: 2, filteredBy1g1r: true }),
      ],
    };

    const strict = evaluateIngestPreview(
      preview,
      { ...DEFAULT_OPTS, conflictPolicy: "skip", verifiedOnly: true, apply1g1rFilter: true },
      new Set()
    );
    expect(strict.counts.ready).toBe(0);
    expect(strict.counts.skipped).toBe(3);

    const permissive = evaluateIngestPreview(
      preview,
      { ...DEFAULT_OPTS, conflictPolicy: "keep_both", verifiedOnly: false, apply1g1rFilter: false },
      new Set([1])
    );
    expect(permissive.counts.ready).toBe(3);
    expect(permissive.counts.selectedReady).toBe(2);
    expect(permissive.items[0]?.effectiveReason).toContain("numbered suffix");
  });

  it("tracks paired sidecars based on includeSidecars and parent selection", () => {
    const preview: IngestPreview = {
      planId: "p3",
      totalFiles: 1,
      defaultApply1g1r: false,
      items: [
        makeItem({ id: 0, fileName: "game.bin" }),
        makeItem({
          id: 1,
          fileName: "game.cue",
          isSidecar: true,
          pairedParentId: 0,
          matchStatus: "sidecar",
        }),
      ],
    };

    const withParent = evaluateIngestPreview(preview, DEFAULT_OPTS, new Set());
    expect(withParent.counts.selectedReady).toBe(2);

    const withoutParent = evaluateIngestPreview(preview, DEFAULT_OPTS, new Set([0]));
    expect(withoutParent.counts.selectedReady).toBe(0);

    const sidecarsOff = evaluateIngestPreview(
      preview,
      { ...DEFAULT_OPTS, includeSidecars: false },
      new Set()
    );
    expect(sidecarsOff.counts.selectedReady).toBe(1);
  });

  it("marks items whose linked system folder will be created as ready", () => {
    const preview: IngestPreview = {
      planId: "p4",
      totalFiles: 1,
      defaultApply1g1r: false,
      items: [
        makeItem({
          id: 0,
          fileName: "Aaahh!!! Real Monsters (USA).zip",
          archiveKind: "single_zip",
          archiveMemberName: "Aaahh!!! Real Monsters (USA).md",
          willCreateTargetFolder: true,
          skipReason: null,
        }),
      ],
    };

    const evaluated = evaluateIngestPreview(preview, DEFAULT_OPTS, new Set());
    expect(evaluated.counts.ready).toBe(1);
    expect(evaluated.counts.skipped).toBe(0);
    expect(evaluated.items[0]?.effectiveState).toBe("ready");
    expect(evaluated.items[0]?.selectable).toBe(true);
    expect(evaluated.items[0]?.selected).toBe(true);
    expect(evaluated.items[0]?.effectiveReason).toBe("Will create linked system folder on disk");
  });
});
