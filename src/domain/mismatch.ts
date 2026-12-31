import type { RomEntryView } from "../types";
import { formatBytes } from "./formatters";

export interface SizeDeltaInfo {
  label: string;
  isExact: boolean;
  headerHint: string | null;
}

export interface MismatchDiagnosis {
  severity: "unverified" | "mismatch";
  badgeLabel: "Unverified" | "Hash Mismatch";
  headline: string;
  explanation: string;
  suggestion: string;
  matchMethodLabel: string | null;
  fuzzyWarning: boolean;
  sizeDelta: SizeDeltaInfo | null;
  actualFileName: string | null;
}

const UNVERIFIED_REASONS = new Set(["unhashed_format", "chd_container", "hash_skipped_large"]);

const MATCH_METHOD_LABELS: Record<string, string> = {
  exact_sha1: "Exact SHA-1",
  exact_md5: "Exact MD5",
  exact_crc: "Exact CRC32",
  exact_headerless: "Headerless hash",
  exact_hash: "Exact hash",
  disc_header: "Disc header",
  rom_name: "ROM filename",
  stem: "Filename stem",
  title_fuzzy: "Fuzzy title",
};

const KNOWN_HEADERS: Record<number, string> = {
  16: "iNES / FDS header",
  64: "Atari Lynx header",
  128: "Atari 7800 header",
  512: "SNES copier header",
};

export function isUnverifiedReason(reason: string | null | undefined): boolean {
  return typeof reason === "string" && UNVERIFIED_REASONS.has(reason);
}

export function formatMatchMethodLabel(method: string | null | undefined): string | null {
  if (!method) return null;
  return MATCH_METHOD_LABELS[method] ?? method;
}

export function extractFileNameFromMatchedPath(
  matchedPath: string | null | undefined
): string | null {
  if (!matchedPath) return null;
  const archiveSep = matchedPath.indexOf(" :: ");
  const target = archiveSep >= 0 ? matchedPath.slice(archiveSep + 4) : matchedPath;
  const parts = target.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? null;
}

export function formatSizeDelta(
  expected: number | null | undefined,
  actual: number | null | undefined
): SizeDeltaInfo | null {
  if (expected == null || actual == null) return null;
  const diff = actual - expected;
  if (diff === 0) {
    return {
      label: "Exact size match",
      isExact: true,
      headerHint: null,
    };
  }
  const absDiff = Math.abs(diff);
  const sign = diff > 0 ? "+" : "-";
  const headerHint = KNOWN_HEADERS[absDiff] ?? null;
  const formatted = absDiff < 1024 ? `${absDiff} B` : formatBytes(absDiff);
  return {
    label: `${sign}${formatted}`,
    isExact: false,
    headerHint,
  };
}

export function describeMismatchTooltip(
  mismatchReason?: string | null,
  matchMethod?: string | null
): string {
  const via = formatMatchMethodLabel(matchMethod);
  const viaSuffix = via ? ` (matched via ${via})` : "";
  switch (mismatchReason) {
    case "unhashed_format":
      return `Format not raw-hashed during quick scan${viaSuffix}`;
    case "chd_container":
      return `CHD whole-disc hash does not directly match track hashes${viaSuffix}`;
    case "hash_skipped_large":
      return `Large file (>32 MB) skipped hashing during scan${viaSuffix}`;
    case "header_mismatch":
      return `Likely ROM header difference compared to the DAT${viaSuffix}`;
    case "content_mismatch":
      return `Exact size matches, but file hash differs from the DAT${viaSuffix}`;
    case "size_and_hash_mismatch":
      return `Both file size and hash differ from the DAT${viaSuffix}`;
    case "duplicate_hash_fallback":
      return `Duplicate copy matched by name — original already claimed${viaSuffix}`;
    case "hash_mismatch":
      return `Computed file hash does not match the DAT${viaSuffix}`;
    default:
      return via
        ? `Matched via ${via} — file hash does not match the DAT`
        : "Matched by filename — file hash does not match the DAT";
  }
}

function inferLegacyReason(rom: RomEntryView): string {
  const hasAnyHash = Boolean(rom.matchedCrc || rom.matchedMd5 || rom.matchedSha1);
  const fmt = (rom.verifiedFormat ?? "").toLowerCase();
  const actualName = extractFileNameFromMatchedPath(rom.matchedFilePath)?.toLowerCase() ?? "";

  if (fmt === "chd" || actualName.endsWith(".chd")) {
    return "chd_container";
  }
  if (!hasAnyHash) {
    if (
      fmt === "rvz" ||
      fmt === "cso" ||
      actualName.endsWith(".rvz") ||
      actualName.endsWith(".wia") ||
      actualName.endsWith(".cso") ||
      actualName.endsWith(".ciso") ||
      actualName.endsWith(".nkit.iso")
    ) {
      return "unhashed_format";
    }
    if (rom.matchedFileSize != null && rom.matchedFileSize > 33_554_432) {
      return "hash_skipped_large";
    }
    return "unhashed_format";
  }
  if (rom.size != null && rom.matchedFileSize != null) {
    const absDiff = Math.abs(rom.matchedFileSize - rom.size);
    if (KNOWN_HEADERS[absDiff]) {
      return "header_mismatch";
    }
    if (rom.matchedFileSize === rom.size) {
      return "content_mismatch";
    }
    return "size_and_hash_mismatch";
  }
  return "hash_mismatch";
}

export function describeRomMismatch(rom: RomEntryView): MismatchDiagnosis | null {
  if (rom.status !== "bad_hash") return null;

  const reason = rom.mismatchReason ?? inferLegacyReason(rom);
  const unverified = isUnverifiedReason(reason);
  const sizeDelta = formatSizeDelta(rom.size, rom.matchedFileSize);
  const actualFileName = extractFileNameFromMatchedPath(rom.matchedFilePath);
  const matchMethodLabel = formatMatchMethodLabel(rom.matchMethod);
  const fuzzyWarning = rom.matchMethod === "title_fuzzy";

  let headline = "Computed hash does not match DAT";
  let explanation =
    "The computed file hash did not match this DAT entry, and the DAT does not specify an expected file size.";
  let suggestion = "Copy the on-disk hash to check which dump or revision you have.";

  switch (reason) {
    case "unhashed_format":
      headline = "Format not raw-hashed during scan";
      explanation =
        "Compressed disc formats like RVZ, WIA, CISO, and NKit are matched by disc header or filename during quick scans instead of hashing raw ISO bytes.";
      suggestion = "Click Verify to check container integrity with DolphinTool.";
      break;
    case "chd_container":
      headline = "CHD container (whole-disc hash)";
      explanation =
        "CHD stores a single whole-disc SHA-1, which does not directly match Redump multi-track BIN/CUE hashes during scanning.";
      suggestion = "Click Verify to confirm container integrity with chdman.";
      break;
    case "hash_skipped_large":
      headline = "Size mismatch — hashing skipped (>32 MB)";
      explanation =
        "Full hashing was skipped during quick scan because the file is larger than 32 MB and its size did not match any DAT entry.";
      suggestion = "Click Verify to compute full CRC32, MD5, and SHA-1 hashes on demand.";
      break;
    case "header_mismatch": {
      const hintParts = [sizeDelta?.label, sizeDelta?.headerHint].filter(Boolean).join(" · ");
      headline = hintParts
        ? `Likely ROM header mismatch (${hintParts})`
        : "Likely ROM header mismatch";
      const isSevenZ = (rom.verifiedFormat ?? "").toLowerCase() === "7z";
      explanation = isSevenZ
        ? "The file size differs by a known ROM header size. Entries inside .7z archives are not header-stripped during quick scans."
        : "The file appears to include or lack a copier/iNES header compared to the expected DAT entry.";
      suggestion = "Click Verify to test headerless hashing or repack without the extra header.";
      break;
    }
    case "content_mismatch":
      headline = "Exact size matches, but hash differs";
      explanation =
        "The file size matches the DAT exactly, but the contents differ — commonly a patched, translated, hacked, or corrupted dump.";
      suggestion =
        "Copy the on-disk hash to identify this dump or replace it with a verified copy.";
      break;
    case "size_and_hash_mismatch":
      headline = "File size and hash both differ";
      explanation =
        "Both the file size and computed hash differ from the DAT. This is likely a different revision, a trimmed/overdumped image, or the wrong file.";
      suggestion = "Check the Parent / Clone family above or verify the dump on disk.";
      break;
    case "duplicate_hash_fallback":
      headline = "Duplicate copy matched by name";
      explanation =
        "Another file with this exact hash already claimed a matching ROM entry, so this copy fell back to filename/title matching.";
      suggestion = "Check for duplicate files in this system folder and remove extras if unneeded.";
      break;
    default:
      break;
  }

  return {
    severity: unverified ? "unverified" : "mismatch",
    badgeLabel: unverified ? "Unverified" : "Hash Mismatch",
    headline,
    explanation,
    suggestion,
    matchMethodLabel,
    fuzzyWarning,
    sizeDelta,
    actualFileName,
  };
}
