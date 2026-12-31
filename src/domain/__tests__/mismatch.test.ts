import { describe, expect, it } from "vitest";
import type { RomEntryView } from "../../types";
import {
  describeRomMismatch,
  extractFileNameFromMatchedPath,
  formatSizeDelta,
  isUnverifiedReason,
} from "../mismatch";

function makeRom(overrides: Partial<RomEntryView> = {}): RomEntryView {
  return {
    id: 1,
    systemId: 1,
    systemName: "SNES",
    gameName: "EarthBound (USA)",
    romName: "EarthBound (USA).sfc",
    region: "USA",
    size: 3_145_728,
    crc: "dc9bb451",
    md5: null,
    sha1: null,
    status: "bad_hash",
    classification: "retail",
    matchedFilePath: "R:\\SNES\\EarthBound (USA).sfc",
    matchedFileSize: 3_145_728,
    matchedCrc: "deadbeef",
    matchedMd5: null,
    matchedSha1: null,
    verifiedFormat: "loose",
    matchMethod: "rom_name",
    mismatchReason: "content_mismatch",
    ...overrides,
  };
}

describe("mismatch domain helpers", () => {
  it("distinguishes unverified reasons from true mismatches", () => {
    expect(isUnverifiedReason("unhashed_format")).toBe(true);
    expect(isUnverifiedReason("chd_container")).toBe(true);
    expect(isUnverifiedReason("hash_skipped_large")).toBe(true);
    expect(isUnverifiedReason("content_mismatch")).toBe(false);
    expect(isUnverifiedReason("header_mismatch")).toBe(false);
    expect(isUnverifiedReason(null)).toBe(false);
  });

  it("formats size deltas including known ROM headers", () => {
    expect(formatSizeDelta(1024, 1024)).toEqual({
      label: "Exact size match",
      isExact: true,
      headerHint: null,
    });
    expect(formatSizeDelta(40_960, 40_976)).toEqual({
      label: "+16 B",
      isExact: false,
      headerHint: "iNES / FDS header",
    });
    expect(formatSizeDelta(1_048_576, 1_048_064)).toEqual({
      label: "-512 B",
      isExact: false,
      headerHint: "SNES copier header",
    });
    expect(formatSizeDelta(1_048_576, 5_242_880)?.isExact).toBe(false);
    expect(formatSizeDelta(1_048_576, 5_242_880)?.label).toBe("+4.0 MB");
  });

  it("extracts filename from loose Windows paths and archive member paths", () => {
    expect(extractFileNameFromMatchedPath("C:\\ROMs\\SNES\\Game.sfc")).toBe("Game.sfc");
    expect(extractFileNameFromMatchedPath("C:\\ROMs\\SNES\\Pack.zip :: sub/Game.sfc")).toBe(
      "Game.sfc"
    );
    expect(extractFileNameFromMatchedPath(null)).toBeNull();
  });

  it("returns null for non-bad_hash ROMs", () => {
    expect(describeRomMismatch(makeRom({ status: "have" }))).toBeNull();
    expect(describeRomMismatch(makeRom({ status: "missing" }))).toBeNull();
  });

  it("describes content mismatch, header mismatch, and unverified formats", () => {
    const content = describeRomMismatch(makeRom());
    expect(content?.severity).toBe("mismatch");
    expect(content?.headline).toBe("Exact size matches, but hash differs");
    expect(content?.matchMethodLabel).toBe("ROM filename");

    const header = describeRomMismatch(
      makeRom({
        size: 3_145_728,
        matchedFileSize: 3_145_728 + 512,
        verifiedFormat: "7z",
        mismatchReason: "header_mismatch",
      })
    );
    expect(header?.headline).toContain("+512 B");
    expect(header?.headline).toContain("SNES copier header");
    expect(header?.explanation).toContain(".7z");

    const rvz = describeRomMismatch(
      makeRom({
        verifiedFormat: "rvz",
        matchedFilePath: "R:\\GC\\Metroid Prime (USA).rvz",
        matchedCrc: null,
        matchMethod: "disc_header",
        mismatchReason: "unhashed_format",
      })
    );
    expect(rvz?.severity).toBe("unverified");
    expect(rvz?.badgeLabel).toBe("Unverified");
    expect(rvz?.matchMethodLabel).toBe("Disc header");

    const chd = describeRomMismatch(
      makeRom({
        verifiedFormat: "chd",
        matchedFilePath: "R:\\PSX\\Ridge Racer (USA).chd",
        matchedCrc: null,
        matchMethod: "title_fuzzy",
        mismatchReason: "chd_container",
      })
    );
    expect(chd?.severity).toBe("unverified");
    expect(chd?.fuzzyWarning).toBe(true);
  });

  it("infers reasonable diagnosis for legacy pre-v4 rows without mismatchReason", () => {
    const legacyRvz = describeRomMismatch(
      makeRom({
        verifiedFormat: "rvz",
        matchedCrc: null,
        matchedMd5: null,
        matchedSha1: null,
        mismatchReason: null,
      })
    );
    expect(legacyRvz?.severity).toBe("unverified");

    const legacyLarge = describeRomMismatch(
      makeRom({
        verifiedFormat: "loose",
        matchedFileSize: 40_000_000,
        matchedCrc: null,
        matchedMd5: null,
        matchedSha1: null,
        mismatchReason: null,
      })
    );
    expect(legacyLarge?.severity).toBe("unverified");
    expect(legacyLarge?.headline).toContain(">32 MB");

    const legacyHeader = describeRomMismatch(
      makeRom({
        size: 1_048_576,
        matchedFileSize: 1_049_088,
        mismatchReason: null,
      })
    );
    expect(legacyHeader?.severity).toBe("mismatch");
    expect(legacyHeader?.headline).toContain("SNES copier header");
  });
});
