import { ArrowRight, FolderOpen, Gamepad2, RefreshCw, Trash2 } from "lucide-react";
import { formatPercent, formatTailPath, getPercentColorClass } from "../../domain/formatters";
import { splitSystemName } from "../../domain/systems";
import type { SystemSummary } from "../../types";

interface SystemCardProps {
  system: SystemSummary;
  isScanning: boolean;
  onOpenSystem: (systemId: number) => void;
  onLinkFolder: (systemId: number) => void;
  onScanSystem: (systemId: number) => void;
  onDeleteSystem: (systemId: number) => void;
}

export function SystemCard({
  system,
  isScanning,
  onOpenSystem,
  onLinkFolder,
  onScanSystem,
  onDeleteSystem,
}: SystemCardProps) {
  const { manufacturer, consoleName, hasManufacturer } = splitSystemName(system.name);
  const pctStr = formatPercent(system.haveCount, system.totalRoms, 1);
  const haveWidth = system.totalRoms > 0 ? (system.haveCount / system.totalRoms) * 100 : 0;
  const badWidth = system.totalRoms > 0 ? (system.badHashCount / system.totalRoms) * 100 : 0;

  return (
    <div className="group rounded-2xl border border-border-subtle bg-surface-card/75 hover:bg-surface-card hover:border-border-strong hover:-translate-y-0.5 transition-all p-3.5 flex flex-col gap-3.5 shadow-sm hover:shadow-lg hover:shadow-black/30">
      <div
        onClick={() => onOpenSystem(system.id)}
        className="relative w-full aspect-[4/3] rounded-xl overflow-hidden border border-border-subtle bg-gradient-to-br from-indigo-500/[0.08] via-surface-elevated to-zinc-950 flex items-center justify-center cursor-pointer"
      >
        <div className="absolute inset-0 bg-[radial-gradient(circle_at_center,rgba(99,102,241,0.12),transparent_65%)] pointer-events-none" />
        <Gamepad2 className="w-10 h-10 text-zinc-600/80 group-hover:text-indigo-400/80 group-hover:scale-105 transition-all relative z-10" />

        {hasManufacturer && (
          <span className="absolute top-2 left-2 px-2 py-0.5 rounded-md bg-zinc-950/75 backdrop-blur-sm border border-border-subtle text-[10px] font-medium text-zinc-400 max-w-[70%] truncate">
            {manufacturer}
          </span>
        )}

        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            onDeleteSystem(system.id);
          }}
          title="Remove system"
          className="absolute top-2 right-2 p-1.5 rounded-lg bg-zinc-950/75 backdrop-blur-sm border border-border-subtle text-zinc-400 opacity-0 group-hover:opacity-100 hover:text-rose-400 hover:border-rose-500/30 transition-all cursor-pointer z-20"
        >
          <Trash2 className="w-3.5 h-3.5" />
        </button>
      </div>

      <div className="text-center px-1 min-h-[2.75rem] flex flex-col items-center justify-center">
        <button
          type="button"
          onClick={() => onOpenSystem(system.id)}
          title={system.name}
          className="text-sm font-semibold tracking-tight text-zinc-100 group-hover:text-indigo-300 transition-colors line-clamp-2 leading-snug cursor-pointer"
        >
          {consoleName}
        </button>
        <p className="text-[11px] text-zinc-500 mt-0.5 tabular-nums truncate max-w-full">
          {system.version ? `v${system.version} · ` : ""}
          {system.totalRoms.toLocaleString()} ROMs
        </p>
      </div>

      <div className="space-y-2">
        <div className="h-1.5 w-full rounded-full bg-zinc-800/90 overflow-hidden flex">
          <div
            className="h-full bg-gradient-to-r from-indigo-500 to-sky-400 transition-all duration-300"
            style={{ width: `${haveWidth}%` }}
          />
          {system.badHashCount > 0 && (
            <div
              className="h-full bg-rose-500 transition-all duration-300"
              style={{ width: `${badWidth}%` }}
            />
          )}
        </div>
        <div className="grid grid-cols-3 items-end gap-1">
          <div className="text-left">
            <div className="text-[10px] uppercase tracking-wider text-zinc-500">Have</div>
            <div className="text-xs font-semibold tabular-nums text-emerald-400">
              {system.haveCount.toLocaleString()}
            </div>
          </div>
          <div className="text-center">
            <div
              className={`text-base font-bold tabular-nums leading-none pb-0.5 ${getPercentColorClass(
                system.haveCount,
                system.totalRoms
              )}`}
            >
              {pctStr}%
            </div>
          </div>
          <div className="text-right">
            <div className="text-[10px] uppercase tracking-wider text-zinc-500">Missing</div>
            <div className="text-xs font-semibold tabular-nums text-amber-400">
              {system.missingCount.toLocaleString()}
            </div>
          </div>
        </div>
      </div>

      <div className="mt-auto pt-3 border-t border-border-subtle space-y-2.5">
        <button
          type="button"
          onClick={() => onLinkFolder(system.id)}
          title={system.romFolder ?? "Click to link ROM folder"}
          className="w-full flex items-center justify-center gap-1.5 text-[11px] text-zinc-400 hover:text-zinc-200 transition-colors cursor-pointer px-1"
        >
          <FolderOpen className="w-3 h-3 shrink-0 text-zinc-500" />
          <span className="truncate font-mono">
            {system.romFolder ? formatTailPath(system.romFolder) : "Link ROM folder..."}
          </span>
        </button>

        <div className={`grid gap-2 ${system.romFolder ? "grid-cols-2" : "grid-cols-1"}`}>
          <button
            type="button"
            onClick={() => onOpenSystem(system.id)}
            className="px-2.5 py-1.5 rounded-lg bg-indigo-500/15 hover:bg-indigo-500/25 border border-indigo-500/25 text-indigo-300 text-xs font-medium flex items-center justify-center gap-1 transition-colors cursor-pointer"
          >
            Browse
            <ArrowRight className="w-3 h-3" />
          </button>
          {system.romFolder && (
            <button
              type="button"
              onClick={() => onScanSystem(system.id)}
              disabled={isScanning}
              className="px-2.5 py-1.5 rounded-lg bg-zinc-800/80 hover:bg-zinc-700/80 border border-border-subtle disabled:opacity-40 text-zinc-200 text-xs font-medium flex items-center justify-center gap-1.5 transition-colors cursor-pointer"
            >
              <RefreshCw className={`w-3 h-3 ${isScanning ? "animate-spin" : ""}`} />
              Rescan
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
