import { useMemo, useState } from "react";
import {
  CheckCircle2,
  FolderOpen,
  HelpCircle,
  RefreshCw,
  Sparkles,
  ArrowRight,
  Trash2,
  FolderSearch,
  Settings,
  Loader2,
  Search,
  Gamepad2,
  HardDrive,
} from "lucide-react";
import { formatPercent, getPercentColorClass } from "../api";
import type { SystemSummary } from "../types";

function splitSystemName(name: string): {
  manufacturer: string | null;
  consoleName: string;
} {
  const idx = name.indexOf(" - ");
  if (idx > 0) {
    const manufacturer = name.slice(0, idx).trim();
    const consoleName = name.slice(idx + 3).trim();
    if (manufacturer && consoleName) {
      return { manufacturer, consoleName };
    }
  }
  return { manufacturer: null, consoleName: name.trim() };
}

function formatTailPath(folder: string, segments = 3): string {
  const sep = folder.includes("\\") ? "\\" : "/";
  const parts = folder.split(/[\\/]+/).filter(Boolean);
  if (parts.length <= segments) return folder;
  return `...${parts.slice(-segments).join(sep)}`;
}

interface OverviewProps {
  systems: SystemSummary[];
  isLoading?: boolean;
  showEmptyFolders: boolean;
  oneG1rEnabled: boolean;
  isScanning: boolean;
  onToggleShowEmpty: () => void;
  onToggleOneG1r: () => void;
  onPickMainFolder: () => void;
  onScanAll: () => void;
  onOpenSettings: () => void;
  onLoadSample: () => void;
  onLinkFolder: (systemId: number) => void;
  onScanSystem: (systemId: number) => void;
  onOpenSystem: (systemId: number) => void;
  onDeleteSystem: (systemId: number) => void;
}

export function Overview({
  systems,
  isLoading = false,
  showEmptyFolders,
  oneG1rEnabled,
  isScanning,
  onToggleShowEmpty,
  onToggleOneG1r,
  onPickMainFolder,
  onScanAll,
  onOpenSettings,
  onLoadSample,
  onLinkFolder,
  onScanSystem,
  onOpenSystem,
  onDeleteSystem,
}: OverviewProps) {
  const [filterText, setFilterText] = useState("");
  const [sortBy, setSortBy] = useState<"name" | "pct" | "total">("name");

  const visibleSystems = showEmptyFolders
    ? systems
    : systems.filter(
        (s) => !s.romFolder || s.folderHasFiles || s.haveCount > 0
      );

  const filteredSystems = useMemo(() => {
    const q = filterText.trim().toLowerCase();
    const list = q
      ? visibleSystems.filter((s) => s.name.toLowerCase().includes(q))
      : visibleSystems;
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
  }, [visibleSystems, filterText, sortBy]);

  const hiddenEmptyCount = systems.length - visibleSystems.length;
  const totalRoms = visibleSystems.reduce((acc, s) => acc + s.totalRoms, 0);
  const totalHave = visibleSystems.reduce((acc, s) => acc + s.haveCount, 0);
  const totalMissing = visibleSystems.reduce((acc, s) => acc + s.missingCount, 0);
  const completionPct = formatPercent(totalHave, totalRoms, 1);
  const haveBarWidth = totalRoms > 0 ? (totalHave / totalRoms) * 100 : 0;

  if (systems.length === 0 && isLoading) {
    return (
      <div className="h-full flex items-center justify-center p-8">
        <div className="flex flex-col items-center gap-3 text-center">
          <Loader2 className="w-7 h-7 text-indigo-400 animate-spin" />
          <p className="text-sm text-zinc-400">Loading your ROM collection...</p>
        </div>
      </div>
    );
  }

  if (systems.length === 0) {
    return (
      <div className="h-full flex items-center justify-center p-8">
        <div className="max-w-xl w-full rounded-2xl border border-zinc-800 bg-zinc-900/50 p-8 text-center space-y-6">
          <div className="w-14 h-14 mx-auto rounded-2xl bg-indigo-500/15 border border-indigo-500/30 flex items-center justify-center text-indigo-400">
            <Sparkles className="w-7 h-7" />
          </div>
          <div className="space-y-2">
            <h2 className="text-xl font-semibold text-zinc-100">
              Welcome to WhenInRom
            </h2>
            <p className="text-sm text-zinc-400 leading-relaxed">
              Point WhenInRom at your main ROMs folder to automatically detect
              system subfolders and download matching No-Intro &amp; Redump
              DATs, or preload/import DAT files manually.
            </p>
          </div>
          <div className="flex flex-wrap items-center justify-center gap-3 pt-2">
            <button
              onClick={onPickMainFolder}
              className="px-4 py-2.5 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-sm font-medium flex items-center gap-2 transition-colors cursor-pointer"
            >
              <FolderSearch className="w-4 h-4" />
              Select Main ROMs Folder
            </button>
            <button
              onClick={onOpenSettings}
              className="px-4 py-2.5 rounded-xl bg-zinc-800 hover:bg-zinc-700 text-zinc-200 text-sm font-medium flex items-center gap-2 transition-colors cursor-pointer"
            >
              <Settings className="w-4 h-4" />
              DAT Setup in Settings
            </button>
            <button
              onClick={onLoadSample}
              className="px-4 py-2.5 rounded-xl bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-zinc-400 text-sm font-medium transition-colors cursor-pointer"
            >
              Load Sample
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="p-6 lg:p-8 space-y-6 w-full">
      {/* Collection Overview Hero Card */}
      <div className="rounded-2xl border border-border-subtle bg-surface-card/75 p-5 lg:p-6">
        <div className="flex flex-wrap xl:flex-nowrap items-center justify-between gap-5">
          {/* Left Cluster: Toggles · Actions · Title */}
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
                    ? "Showing all systems (including empty folders)"
                    : `Hiding ${hiddenEmptyCount} empty folder(s)`
                }
                className={`px-2 py-1 rounded-lg border text-[11px] font-medium flex items-center justify-between gap-2 transition-colors cursor-pointer ${
                  showEmptyFolders
                    ? "bg-indigo-500/10 text-indigo-300 border-indigo-500/30"
                    : "bg-surface-elevated text-zinc-400 hover:text-zinc-200 border-border-subtle"
                }`}
              >
                <span>{showEmptyFolders ? "All" : "Non-empty"}</span>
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
                disabled={isScanning || systems.every((s) => !s.romFolder)}
                title="Rescan all linked system folders"
                className="inline-flex items-center justify-center gap-1.5 px-2.5 py-1 rounded-lg bg-zinc-800/90 hover:bg-zinc-700/90 border border-border-subtle disabled:opacity-40 disabled:pointer-events-none text-zinc-100 text-[11px] font-medium transition-colors cursor-pointer"
              >
                <RefreshCw
                  className={`w-3 h-3 shrink-0 ${isScanning ? "animate-spin" : ""}`}
                />
                Rescan
              </button>
            </div>

            <div className="min-w-0 pl-1">
              <h2 className="text-lg font-semibold tracking-tight text-zinc-100 leading-tight whitespace-nowrap">
                Collection Overview
              </h2>
              <p className="text-xs text-zinc-400 mt-0.5 whitespace-nowrap">
                Tracking {visibleSystems.length} system{visibleSystems.length === 1 ? "" : "s"} ·{" "}
                {totalRoms.toLocaleString()} ROMs
              </p>
            </div>
          </div>

          {/* Centered Progress Bar */}
          <div className="flex-1 min-w-[280px] max-w-2xl mx-auto space-y-2">
            <div className="flex items-baseline justify-between gap-3">
              <span
                className={`text-3xl font-bold tracking-tight tabular-nums ${getPercentColorClass(
                  totalHave,
                  totalRoms
                )}`}
              >
                {completionPct}%
              </span>
              <span className="text-xs text-zinc-400 tabular-nums">
                {totalHave.toLocaleString()} / {totalRoms.toLocaleString()} ROMs
              </span>
            </div>
            <div className="h-2.5 w-full rounded-full bg-zinc-800/90 overflow-hidden">
              <div
                className="h-full rounded-full bg-gradient-to-r from-indigo-500 to-emerald-400 transition-all duration-500"
                style={{ width: `${haveBarWidth}%` }}
              />
            </div>
          </div>

          {/* Right Stat Tiles: Systems, ROMs, Verified, Missing */}
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 shrink-0 w-full sm:w-auto">
            <div className="px-3 py-2.5 rounded-xl bg-surface-elevated/80 border border-border-subtle min-w-[84px] flex flex-col items-center justify-center text-center gap-1">
              <div className="flex items-center gap-1 text-[11px] font-medium text-zinc-400">
                <Gamepad2 className="w-3.5 h-3.5 text-indigo-400 shrink-0" />
                Systems
              </div>
              <div className="text-lg font-semibold tabular-nums text-zinc-100 leading-tight">
                {visibleSystems.length.toLocaleString()}
              </div>
            </div>

            <div className="px-3 py-2.5 rounded-xl bg-surface-elevated/80 border border-border-subtle min-w-[84px] flex flex-col items-center justify-center text-center gap-1">
              <div className="flex items-center gap-1 text-[11px] font-medium text-zinc-400">
                <HardDrive className="w-3.5 h-3.5 text-sky-400 shrink-0" />
                ROMs
              </div>
              <div className="text-lg font-semibold tabular-nums text-sky-300 leading-tight">
                {totalRoms.toLocaleString()}
              </div>
            </div>

            <div className="px-3 py-2.5 rounded-xl bg-surface-elevated/80 border border-border-subtle min-w-[84px] flex flex-col items-center justify-center text-center gap-1">
              <div className="flex items-center gap-1 text-[11px] font-medium text-zinc-400">
                <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                Verified
              </div>
              <div className="text-lg font-semibold tabular-nums text-emerald-300 leading-tight">
                {totalHave.toLocaleString()}
              </div>
            </div>

            <div className="px-3 py-2.5 rounded-xl bg-surface-elevated/80 border border-border-subtle min-w-[84px] flex flex-col items-center justify-center text-center gap-1">
              <div className="flex items-center gap-1 text-[11px] font-medium text-zinc-400">
                <HelpCircle className="w-3.5 h-3.5 text-amber-400 shrink-0" />
                Missing
              </div>
              <div className="text-lg font-semibold tabular-nums text-amber-300 leading-tight">
                {totalMissing.toLocaleString()}
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Systems Grid */}
      <div className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h3 className="text-sm font-semibold text-zinc-200">
            Systems ({filteredSystems.length})
          </h3>
          <div className="flex items-center gap-2">
            <div className="relative">
              <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                type="text"
                value={filterText}
                onChange={(e) => setFilterText(e.target.value)}
                placeholder="Filter systems..."
                className="w-44 pl-8 pr-2.5 py-1.5 rounded-lg bg-surface-elevated border border-border-subtle text-xs text-zinc-200 placeholder:text-zinc-500 focus:outline-none focus:border-indigo-500"
              />
            </div>
            <div className="flex items-center rounded-lg bg-surface-elevated border border-border-subtle p-0.5 text-[11px]">
              {(
                [
                  { key: "name", label: "Name" },
                  { key: "pct", label: "%" },
                  { key: "total", label: "ROMs" },
                ] as const
              ).map((opt) => (
                <button
                  key={opt.key}
                  type="button"
                  onClick={() => setSortBy(opt.key)}
                  className={`px-2 py-1 rounded-md font-medium transition-colors cursor-pointer ${
                    sortBy === opt.key
                      ? "bg-zinc-800 text-zinc-100"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>
        </div>

        <div className="grid grid-cols-[repeat(auto-fill,minmax(235px,1fr))] gap-4">
          {filteredSystems.map((sys) => {
            const { manufacturer, consoleName } = splitSystemName(sys.name);
            const pctStr = formatPercent(sys.haveCount, sys.totalRoms, 1);
            const haveWidth =
              sys.totalRoms > 0 ? (sys.haveCount / sys.totalRoms) * 100 : 0;
            const badWidth =
              sys.totalRoms > 0 ? (sys.badHashCount / sys.totalRoms) * 100 : 0;
            return (
              <div
                key={sys.id}
                className="group rounded-2xl border border-border-subtle bg-surface-card/75 hover:bg-surface-card hover:border-border-strong hover:-translate-y-0.5 transition-all p-3.5 flex flex-col gap-3.5 shadow-sm hover:shadow-lg hover:shadow-black/30"
              >
                {/* Artwork Placeholder */}
                <div
                  onClick={() => onOpenSystem(sys.id)}
                  className="relative w-full aspect-[4/3] rounded-xl overflow-hidden border border-border-subtle bg-gradient-to-br from-indigo-500/[0.08] via-surface-elevated to-zinc-950 flex items-center justify-center cursor-pointer"
                >
                  <div className="absolute inset-0 bg-[radial-gradient(circle_at_center,rgba(99,102,241,0.12),transparent_65%)] pointer-events-none" />
                  <Gamepad2 className="w-10 h-10 text-zinc-600/80 group-hover:text-indigo-400/80 group-hover:scale-105 transition-all relative z-10" />

                  {manufacturer && (
                    <span className="absolute top-2 left-2 px-2 py-0.5 rounded-md bg-zinc-950/75 backdrop-blur-sm border border-border-subtle text-[10px] font-medium text-zinc-400 max-w-[70%] truncate">
                      {manufacturer}
                    </span>
                  )}

                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onDeleteSystem(sys.id);
                    }}
                    title="Remove system"
                    className="absolute top-2 right-2 p-1.5 rounded-lg bg-zinc-950/75 backdrop-blur-sm border border-border-subtle text-zinc-400 opacity-0 group-hover:opacity-100 hover:text-rose-400 hover:border-rose-500/30 transition-all cursor-pointer z-20"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>

                {/* Centered Console Name */}
                <div className="text-center px-1 min-h-[2.75rem] flex flex-col items-center justify-center">
                  <button
                    type="button"
                    onClick={() => onOpenSystem(sys.id)}
                    title={sys.name}
                    className="text-sm font-semibold tracking-tight text-zinc-100 group-hover:text-indigo-300 transition-colors line-clamp-2 leading-snug cursor-pointer"
                  >
                    {consoleName}
                  </button>
                  <p className="text-[11px] text-zinc-500 mt-0.5 tabular-nums truncate max-w-full">
                    {sys.version ? `v${sys.version} · ` : ""}
                    {sys.totalRoms.toLocaleString()} ROMs
                  </p>
                </div>

                {/* Progress Bar & 3-Column Stats */}
                <div className="space-y-2">
                  <div className="h-1.5 w-full rounded-full bg-zinc-800/90 overflow-hidden flex">
                    <div
                      className="h-full bg-gradient-to-r from-indigo-500 to-sky-400 transition-all duration-300"
                      style={{ width: `${haveWidth}%` }}
                    />
                    {sys.badHashCount > 0 && (
                      <div
                        className="h-full bg-rose-500 transition-all duration-300"
                        style={{ width: `${badWidth}%` }}
                      />
                    )}
                  </div>
                  <div className="grid grid-cols-3 items-end gap-1">
                    <div className="text-left">
                      <div className="text-[10px] uppercase tracking-wider text-zinc-500">
                        Have
                      </div>
                      <div className="text-xs font-semibold tabular-nums text-emerald-400">
                        {sys.haveCount.toLocaleString()}
                      </div>
                    </div>
                    <div className="text-center">
                      <div
                        className={`text-base font-bold tabular-nums leading-none pb-0.5 ${getPercentColorClass(
                          sys.haveCount,
                          sys.totalRoms
                        )}`}
                      >
                        {pctStr}%
                      </div>
                    </div>
                    <div className="text-right">
                      <div className="text-[10px] uppercase tracking-wider text-zinc-500">
                        Missing
                      </div>
                      <div className="text-xs font-semibold tabular-nums text-amber-400">
                        {sys.missingCount.toLocaleString()}
                      </div>
                    </div>
                  </div>
                </div>

                {/* Bottom Footer: Folder Path + Browse / Rescan */}
                <div className="mt-auto pt-3 border-t border-border-subtle space-y-2.5">
                  <button
                    type="button"
                    onClick={() => onLinkFolder(sys.id)}
                    title={sys.romFolder ?? "Click to link ROM folder"}
                    className="w-full flex items-center justify-center gap-1.5 text-[11px] text-zinc-400 hover:text-zinc-200 transition-colors cursor-pointer px-1"
                  >
                    <FolderOpen className="w-3 h-3 shrink-0 text-zinc-500" />
                    <span className="truncate font-mono">
                      {sys.romFolder
                        ? formatTailPath(sys.romFolder)
                        : "Link ROM folder..."}
                    </span>
                  </button>

                  <div
                    className={`grid gap-2 ${
                      sys.romFolder ? "grid-cols-2" : "grid-cols-1"
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => onOpenSystem(sys.id)}
                      className="px-2.5 py-1.5 rounded-lg bg-indigo-500/15 hover:bg-indigo-500/25 border border-indigo-500/25 text-indigo-300 text-xs font-medium flex items-center justify-center gap-1 transition-colors cursor-pointer"
                    >
                      Browse
                      <ArrowRight className="w-3 h-3" />
                    </button>
                    {sys.romFolder && (
                      <button
                        type="button"
                        onClick={() => onScanSystem(sys.id)}
                        disabled={isScanning}
                        className="px-2.5 py-1.5 rounded-lg bg-zinc-800/80 hover:bg-zinc-700/80 border border-border-subtle disabled:opacity-40 text-zinc-200 text-xs font-medium flex items-center justify-center gap-1.5 transition-colors cursor-pointer"
                      >
                        <RefreshCw
                          className={`w-3 h-3 ${isScanning ? "animate-spin" : ""}`}
                        />
                        Rescan
                      </button>
                    )}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
