import {
  CheckCircle2,
  FolderOpen,
  AlertTriangle,
  HelpCircle,
  RefreshCw,
  Sparkles,
  ArrowRight,
  Trash2,
  FolderSearch,
  Settings,
  Loader2,
} from "lucide-react";
import { formatPercent, getPercentColorClass } from "../api";
import type { SystemSummary } from "../types";

interface OverviewProps {
  systems: SystemSummary[];
  isLoading?: boolean;
  showEmptyFolders: boolean;
  isScanning: boolean;
  onPickMainFolder: () => void;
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
  isScanning,
  onPickMainFolder,
  onOpenSettings,
  onLoadSample,
  onLinkFolder,
  onScanSystem,
  onOpenSystem,
  onDeleteSystem,
}: OverviewProps) {
  const visibleSystems = showEmptyFolders
    ? systems
    : systems.filter(
        (s) => !s.romFolder || s.folderHasFiles || s.haveCount > 0
      );
  const totalRoms = visibleSystems.reduce((acc, s) => acc + s.totalRoms, 0);
  const totalHave = visibleSystems.reduce((acc, s) => acc + s.haveCount, 0);
  const totalMissing = visibleSystems.reduce((acc, s) => acc + s.missingCount, 0);
  const totalBad = visibleSystems.reduce((acc, s) => acc + s.badHashCount, 0);
  const completionPct = formatPercent(totalHave, totalRoms, 3);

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
    <div className="p-8 space-y-8 max-w-7xl mx-auto">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h2 className="text-2xl font-semibold tracking-tight text-zinc-100">
            Collection Overview
          </h2>
          <p className="text-sm text-zinc-400 mt-0.5">
            Tracking {visibleSystems.length} system{visibleSystems.length === 1 ? "" : "s"} ·{" "}
            {totalRoms.toLocaleString()} total ROM entries
          </p>
        </div>
      </div>

      {/* Stat Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <StatCard
          label="Collection Progress"
          value={`${completionPct}%`}
          valueClassName={getPercentColorClass(totalHave, totalRoms)}
          sub={`${totalHave.toLocaleString()} of ${totalRoms.toLocaleString()} verified`}
          icon={<CheckCircle2 className="w-5 h-5 text-emerald-400" />}
          accent="emerald"
        />
        <StatCard
          label="Verified (Have)"
          value={totalHave.toLocaleString()}
          sub="Exact hash match"
          icon={<CheckCircle2 className="w-5 h-5 text-indigo-400" />}
          accent="indigo"
        />
        <StatCard
          label="Missing (Need)"
          value={totalMissing.toLocaleString()}
          sub="Not found in linked folders"
          icon={<HelpCircle className="w-5 h-5 text-amber-400" />}
          accent="amber"
        />
        <StatCard
          label="Bad Hash / Mismatch"
          value={totalBad.toLocaleString()}
          sub="Name matched, hash differs"
          icon={<AlertTriangle className="w-5 h-5 text-rose-400" />}
          accent="rose"
        />
      </div>

      {/* Overall Progress Bar */}
      <div className="rounded-2xl border border-zinc-800/80 bg-zinc-900/40 p-5 space-y-3">
        <div className="flex items-center justify-between text-xs">
          <span className="font-medium text-zinc-300">Overall Completion</span>
          <span className="tabular-nums text-zinc-400">
            <span className={getPercentColorClass(totalHave, totalRoms)}>
              {completionPct}%
            </span>{" "}
            · {totalHave.toLocaleString()} / {totalRoms.toLocaleString()} ROMs
          </span>
        </div>
        <div className="h-2.5 w-full rounded-full bg-zinc-800 overflow-hidden flex">
          <div
            className="h-full bg-emerald-500 transition-all duration-500"
            style={{
              width: `${totalRoms > 0 ? (totalHave / totalRoms) * 100 : 0}%`,
            }}
          />
          <div
            className="h-full bg-rose-500 transition-all duration-500"
            style={{
              width: `${totalRoms > 0 ? (totalBad / totalRoms) * 100 : 0}%`,
            }}
          />
        </div>
      </div>

      {/* Systems Grid */}
      <div className="space-y-3">
        <h3 className="text-sm font-semibold text-zinc-300">
          Systems ({visibleSystems.length})
        </h3>
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          {visibleSystems.map((sys) => {
            const pctStr = formatPercent(sys.haveCount, sys.totalRoms, 2);
            const barWidth =
              sys.totalRoms > 0 ? (sys.haveCount / sys.totalRoms) * 100 : 0;
            return (
              <div
                key={sys.id}
                className="rounded-2xl border border-zinc-800/80 bg-zinc-900/40 hover:bg-zinc-900/70 transition-colors p-5 flex flex-col justify-between gap-4"
              >
                <div className="flex items-start justify-between gap-3">
                  <div className="min-w-0">
                    <button
                      onClick={() => onOpenSystem(sys.id)}
                      className="text-base font-semibold text-zinc-100 hover:text-indigo-400 transition-colors text-left truncate block cursor-pointer"
                    >
                      {sys.name}
                    </button>
                    <p className="text-xs text-zinc-500 truncate mt-0.5">
                      {sys.version ? `v${sys.version} · ` : ""}
                      {sys.totalRoms.toLocaleString()} ROMs
                    </p>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <span
                      className={`px-2.5 py-1 rounded-full text-xs font-semibold tabular-nums bg-zinc-800 ${getPercentColorClass(
                        sys.haveCount,
                        sys.totalRoms
                      )}`}
                    >
                      {pctStr}%
                    </span>
                    <button
                      onClick={() => onDeleteSystem(sys.id)}
                      title="Remove system"
                      className="p-1.5 rounded-lg text-zinc-500 hover:text-rose-400 hover:bg-zinc-800 transition-colors cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>

                {/* Progress bar */}
                <div className="space-y-2">
                  <div className="h-1.5 w-full rounded-full bg-zinc-800 overflow-hidden">
                    <div
                      className="h-full bg-indigo-500 transition-all duration-300"
                      style={{ width: `${barWidth}%` }}
                    />
                  </div>
                  <div className="flex items-center justify-between text-xs text-zinc-400 tabular-nums">
                    <span className="text-emerald-400">
                      {sys.haveCount.toLocaleString()} have
                    </span>
                    <span className="text-amber-400">
                      {sys.missingCount.toLocaleString()} missing
                    </span>
                    {sys.badHashCount > 0 && (
                      <span className="text-rose-400">
                        {sys.badHashCount.toLocaleString()} bad
                      </span>
                    )}
                    {sys.extraCount > 0 && (
                      <span className="text-zinc-400">
                        {sys.extraCount.toLocaleString()} extra
                      </span>
                    )}
                  </div>
                </div>

                {/* Folder & Actions */}
                <div className="pt-2 border-t border-zinc-800/70 flex items-center justify-between gap-2">
                  <button
                    onClick={() => onLinkFolder(sys.id)}
                    className="min-w-0 flex items-center gap-1.5 text-xs text-zinc-400 hover:text-zinc-200 truncate cursor-pointer"
                    title={sys.romFolder ?? "Click to link ROM folder"}
                  >
                    <FolderOpen className="w-3.5 h-3.5 shrink-0 text-zinc-500" />
                    <span className="truncate">
                      {sys.romFolder ?? "Link ROM folder..."}
                    </span>
                  </button>

                  <div className="flex items-center gap-2 shrink-0">
                    {sys.romFolder && (
                      <button
                        onClick={() => onScanSystem(sys.id)}
                        disabled={isScanning}
                        className="px-2.5 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 disabled:opacity-40 text-xs font-medium text-zinc-200 flex items-center gap-1.5 transition-colors cursor-pointer"
                      >
                        <RefreshCw
                          className={`w-3 h-3 ${isScanning ? "animate-spin" : ""}`}
                        />
                        Scan
                      </button>
                    )}
                    <button
                      onClick={() => onOpenSystem(sys.id)}
                      className="px-2.5 py-1.5 rounded-lg bg-indigo-500/15 hover:bg-indigo-500/25 text-indigo-300 text-xs font-medium flex items-center gap-1 transition-colors cursor-pointer"
                    >
                      Browse
                      <ArrowRight className="w-3 h-3" />
                    </button>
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

function StatCard({
  label,
  value,
  valueClassName,
  sub,
  icon,
}: {
  label: string;
  value: string;
  valueClassName?: string;
  sub: string;
  icon: React.ReactNode;
  accent: string;
}) {
  return (
    <div className="rounded-2xl border border-zinc-800/80 bg-zinc-900/40 p-5 space-y-3">
      <div className="flex items-center justify-between">
        <span className="text-xs font-medium text-zinc-400">{label}</span>
        {icon}
      </div>
      <div>
        <div
          className={`text-2xl font-semibold tracking-tight tabular-nums ${
            valueClassName ?? "text-zinc-100"
          }`}
        >
          {value}
        </div>
        <div className="text-xs text-zinc-500 mt-0.5">{sub}</div>
      </div>
    </div>
  );
}
