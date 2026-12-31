import { FolderInput, FolderSearch, RefreshCw } from "lucide-react";
import { formatBytes, getPercentColorClass } from "../../domain/formatters";
import type { CollectionStats } from "../../domain/systems";
import type { LibraryMode } from "../../types";

interface OverviewHeroProps {
  visibleCount: number;
  hasAnyLinkedFolder: boolean;
  stats: CollectionStats;
  totalMatchedSize: number;
  totalPartial: number;
  totalBadHash: number;
  libraryMode: LibraryMode;
  mainRomFolder: string;
  isScanning: boolean;
  onImportFolder: () => void;
  onConnectExternalFolders: () => void;
  onScanAll: () => void;
}

export function OverviewHero({
  visibleCount,
  hasAnyLinkedFolder,
  stats,
  totalMatchedSize,
  totalPartial,
  totalBadHash,
  libraryMode,
  mainRomFolder,
  isScanning,
  onImportFolder,
  onConnectExternalFolders,
  onScanAll,
}: OverviewHeroProps) {
  const denom = stats.totalRoms > 0 ? stats.totalRoms : 1;
  const havePct = (stats.totalHave / denom) * 100;
  const partialPct = (totalPartial / denom) * 100;
  const badPct = (totalBadHash / denom) * 100;

  return (
    <div
      className="rounded-2xl border border-border-subtle p-5 lg:p-6 space-y-4"
      style={{
        background:
          "radial-gradient(circle at 0% 0%, rgba(99, 102, 241, 0.14), transparent 55%), var(--color-surface-card)",
      }}
    >
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="min-w-0 space-y-1">
          <div className="flex flex-wrap items-center gap-2.5">
            <h1 className="text-xl lg:text-2xl font-semibold tracking-tight text-ink-primary">
              ROM Library
            </h1>
            <span
              title={mainRomFolder || undefined}
              className={`px-2 py-0.5 rounded-full border text-[10px] font-semibold ${
                libraryMode === "managed"
                  ? "bg-indigo-500/12 border-indigo-500/30 text-indigo-400"
                  : "bg-emerald-500/12 border-emerald-500/30 text-emerald-500"
              }`}
            >
              {libraryMode === "managed" ? "Managed Vault" : "External Library"}
            </span>
          </div>
          <p className="text-xs text-ink-secondary tabular-nums">
            {visibleCount} console{visibleCount === 1 ? "" : "s"} ·{" "}
            {stats.totalHave.toLocaleString()} / {stats.totalRoms.toLocaleString()} games owned
            {totalMatchedSize > 0 ? ` · ${formatBytes(totalMatchedSize)} on disk` : ""}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2 shrink-0">
          <button
            type="button"
            onClick={onScanAll}
            disabled={isScanning || !hasAnyLinkedFolder}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 disabled:pointer-events-none text-white text-xs font-semibold transition-colors cursor-pointer shadow-sm"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${isScanning ? "animate-spin" : ""}`} />
            Scan All
          </button>
          {libraryMode === "external" && (
            <button
              type="button"
              onClick={onConnectExternalFolders}
              disabled={isScanning}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-ink-primary text-xs font-medium transition-colors cursor-pointer"
            >
              <FolderSearch className="w-3.5 h-3.5 text-emerald-500" />
              Connect Folders
            </button>
          )}
          <button
            type="button"
            onClick={onImportFolder}
            disabled={isScanning}
            className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-ink-primary text-xs font-medium transition-colors cursor-pointer"
          >
            <FolderInput className="w-3.5 h-3.5 text-ink-secondary" />
            Import Folder
          </button>
        </div>
      </div>

      {/* Slim Integrated Progress Bar */}
      <div className="flex flex-wrap items-center gap-3 pt-1">
        <div className="flex-1 min-w-[200px] h-2 rounded-full bg-surface-hover overflow-hidden flex">
          <div className="h-full bg-emerald-500 transition-all" style={{ width: `${havePct}%` }} />
          {partialPct > 0 && (
            <div className="h-full bg-sky-500 transition-all" style={{ width: `${partialPct}%` }} />
          )}
          {badPct > 0 && (
            <div className="h-full bg-rose-500 transition-all" style={{ width: `${badPct}%` }} />
          )}
        </div>

        <span
          className={`text-sm font-bold tabular-nums shrink-0 ${getPercentColorClass(
            stats.totalHave,
            stats.totalRoms
          )}`}
        >
          {stats.completionPct}%
        </span>

        <div className="flex flex-wrap items-center gap-3 text-[11px] text-ink-muted tabular-nums shrink-0">
          <span className="inline-flex items-center gap-1.5">
            <span className="w-1.5 h-1.5 rounded-full bg-emerald-500" />
            Verified {stats.totalHave.toLocaleString()}
          </span>
          {totalPartial > 0 && (
            <span className="inline-flex items-center gap-1.5">
              <span className="w-1.5 h-1.5 rounded-full bg-sky-500" />
              Partial {totalPartial.toLocaleString()}
            </span>
          )}
          {totalBadHash > 0 && (
            <span className="inline-flex items-center gap-1.5">
              <span className="w-1.5 h-1.5 rounded-full bg-rose-500" />
              Issues {totalBadHash.toLocaleString()}
            </span>
          )}
          <span className="inline-flex items-center gap-1.5">
            <span className="w-1.5 h-1.5 rounded-full bg-border-strong" />
            Missing {stats.totalMissing.toLocaleString()}
          </span>
        </div>
      </div>
    </div>
  );
}
