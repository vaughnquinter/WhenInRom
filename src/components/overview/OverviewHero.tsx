import {
  CheckCircle2,
  FolderSearch,
  Gamepad2,
  HardDrive,
  HelpCircle,
  RefreshCw,
} from "lucide-react";
import { getPercentColorClass } from "../../domain/formatters";
import type { CollectionStats } from "../../domain/systems";

interface OverviewHeroProps {
  visibleCount: number;
  hasAnyLinkedFolder: boolean;
  stats: CollectionStats;
  oneG1rEnabled: boolean;
  showEmptyFolders: boolean;
  isScanning: boolean;
  onToggleOneG1r: () => void;
  onToggleShowEmpty: () => void;
  onPickMainFolder: () => void;
  onScanAll: () => void;
}

export function OverviewHero({
  visibleCount,
  hasAnyLinkedFolder,
  stats,
  oneG1rEnabled,
  showEmptyFolders,
  isScanning,
  onToggleOneG1r,
  onToggleShowEmpty,
  onPickMainFolder,
  onScanAll,
}: OverviewHeroProps) {
  return (
    <div className="rounded-2xl border border-border-subtle bg-surface-card/75 p-5 lg:p-6">
      <div className="flex flex-wrap xl:flex-nowrap items-center justify-between gap-5">
        <div className="flex flex-wrap sm:flex-nowrap items-center gap-3 shrink-0">
          <div className="flex flex-col gap-1.5 shrink-0">
            <button
              type="button"
              role="switch"
              aria-checked={oneG1rEnabled}
              onClick={onToggleOneG1r}
              title={
                oneG1rEnabled
                  ? "1G1R Mode active (One Game, One ROM)"
                  : "Enable 1G1R Mode (hide regional duplicates & clones)"
              }
              className={`px-2 py-1 rounded-lg border text-[11px] font-medium flex items-center justify-between gap-2 transition-colors cursor-pointer ${
                oneG1rEnabled
                  ? "bg-emerald-500/10 text-emerald-300 border-emerald-500/30"
                  : "bg-surface-elevated text-zinc-400 hover:text-zinc-200 border-border-subtle"
              }`}
            >
              <span>1G1R</span>
              <span
                className={`w-6 h-3.5 rounded-full p-0.5 transition-colors flex items-center ${
                  oneG1rEnabled ? "bg-emerald-500" : "bg-zinc-700"
                }`}
              >
                <span
                  className={`w-2.5 h-2.5 rounded-full bg-white transition-transform ${
                    oneG1rEnabled ? "translate-x-2.5" : "translate-x-0"
                  }`}
                />
              </span>
            </button>

            <button
              type="button"
              role="switch"
              aria-checked={showEmptyFolders}
              onClick={onToggleShowEmpty}
              title={
                showEmptyFolders
                  ? "Showing all tracked systems"
                  : `Showing My Systems (hiding ${stats.hiddenEmptyCount} empty)`
              }
              className={`px-2 py-1 rounded-lg border text-[11px] font-medium flex items-center justify-between gap-2 transition-colors cursor-pointer ${
                showEmptyFolders
                  ? "bg-indigo-500/10 text-indigo-300 border-indigo-500/30"
                  : "bg-surface-elevated text-zinc-400 hover:text-zinc-200 border-border-subtle"
              }`}
            >
              <span>{showEmptyFolders ? "All Systems" : "My Systems"}</span>
              <span
                className={`w-6 h-3.5 rounded-full p-0.5 transition-colors flex items-center ${
                  showEmptyFolders ? "bg-indigo-500" : "bg-zinc-700"
                }`}
              >
                <span
                  className={`w-2.5 h-2.5 rounded-full bg-white transition-transform ${
                    showEmptyFolders ? "translate-x-2.5" : "translate-x-0"
                  }`}
                />
              </span>
            </button>
          </div>

          <div className="flex flex-col gap-1.5 shrink-0">
            <button
              type="button"
              onClick={onPickMainFolder}
              disabled={isScanning}
              title="Set Main ROMs Folder"
              className="inline-flex items-center justify-center gap-1.5 px-2.5 py-1 rounded-lg bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 text-white text-[11px] font-medium transition-colors cursor-pointer"
            >
              <FolderSearch className="w-3 h-3 shrink-0" />
              ROM Folder
            </button>
            <button
              type="button"
              onClick={onScanAll}
              disabled={isScanning || !hasAnyLinkedFolder}
              title="Rescan all linked system folders"
              className="inline-flex items-center justify-center gap-1.5 px-2.5 py-1 rounded-lg bg-zinc-800/90 hover:bg-zinc-700/90 border border-border-subtle disabled:opacity-40 disabled:pointer-events-none text-zinc-100 text-[11px] font-medium transition-colors cursor-pointer"
            >
              <RefreshCw className={`w-3 h-3 shrink-0 ${isScanning ? "animate-spin" : ""}`} />
              Rescan
            </button>
          </div>

          <div className="min-w-0 pl-1">
            <h2 className="text-lg font-semibold tracking-tight text-zinc-100 leading-tight whitespace-nowrap">
              Collection Overview
            </h2>
            <p className="text-xs text-zinc-400 mt-0.5 whitespace-nowrap">
              Tracking {visibleCount} system{visibleCount === 1 ? "" : "s"} ·{" "}
              {stats.totalRoms.toLocaleString()} ROMs
            </p>
          </div>
        </div>

        <div className="flex-1 min-w-[280px] max-w-2xl mx-auto space-y-2">
          <div className="flex items-baseline justify-between gap-3">
            <span
              className={`text-3xl font-bold tracking-tight tabular-nums ${getPercentColorClass(
                stats.totalHave,
                stats.totalRoms
              )}`}
            >
              {stats.completionPct}%
            </span>
            <span className="text-xs text-zinc-400 tabular-nums">
              {stats.totalHave.toLocaleString()} / {stats.totalRoms.toLocaleString()} ROMs
            </span>
          </div>
          <div className="h-2.5 w-full rounded-full bg-zinc-800/90 overflow-hidden">
            <div
              className="h-full rounded-full bg-gradient-to-r from-indigo-500 to-emerald-400 transition-all duration-500"
              style={{ width: `${stats.haveBarWidth}%` }}
            />
          </div>
        </div>

        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 shrink-0 w-full sm:w-auto">
          <div className="px-3 py-2.5 rounded-xl bg-surface-elevated/80 border border-border-subtle min-w-[84px] flex flex-col items-center justify-center text-center gap-1">
            <div className="flex items-center gap-1 text-[11px] font-medium text-zinc-400">
              <Gamepad2 className="w-3.5 h-3.5 text-indigo-400 shrink-0" />
              Systems
            </div>
            <div className="text-lg font-semibold tabular-nums text-zinc-100 leading-tight">
              {visibleCount.toLocaleString()}
            </div>
          </div>

          <div className="px-3 py-2.5 rounded-xl bg-surface-elevated/80 border border-border-subtle min-w-[84px] flex flex-col items-center justify-center text-center gap-1">
            <div className="flex items-center gap-1 text-[11px] font-medium text-zinc-400">
              <HardDrive className="w-3.5 h-3.5 text-sky-400 shrink-0" />
              ROMs
            </div>
            <div className="text-lg font-semibold tabular-nums text-sky-300 leading-tight">
              {stats.totalRoms.toLocaleString()}
            </div>
          </div>

          <div className="px-3 py-2.5 rounded-xl bg-surface-elevated/80 border border-border-subtle min-w-[84px] flex flex-col items-center justify-center text-center gap-1">
            <div className="flex items-center gap-1 text-[11px] font-medium text-zinc-400">
              <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
              Verified
            </div>
            <div className="text-lg font-semibold tabular-nums text-emerald-300 leading-tight">
              {stats.totalHave.toLocaleString()}
            </div>
          </div>

          <div className="px-3 py-2.5 rounded-xl bg-surface-elevated/80 border border-border-subtle min-w-[84px] flex flex-col items-center justify-center text-center gap-1">
            <div className="flex items-center gap-1 text-[11px] font-medium text-zinc-400">
              <HelpCircle className="w-3.5 h-3.5 text-amber-400 shrink-0" />
              Missing
            </div>
            <div className="text-lg font-semibold tabular-nums text-amber-300 leading-tight">
              {stats.totalMissing.toLocaleString()}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
