import { useEffect, useRef, useState } from "react";
import { FolderOpen, MoreHorizontal, RefreshCw, Trash2 } from "lucide-react";
import { formatBytes, formatPercent, getPercentColorClass } from "../../domain/formatters";
import { splitSystemName } from "../../domain/systems";
import { getSystemVisual } from "../../domain/systemVisuals";
import type { SystemSummary } from "../../types";
import { ConsoleIcon } from "../common/ConsoleIcon";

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
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!menuOpen) return;
    const handleClickOutside = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    window.addEventListener("mousedown", handleClickOutside);
    return () => window.removeEventListener("mousedown", handleClickOutside);
  }, [menuOpen]);

  const { manufacturer, consoleName, hasManufacturer } = splitSystemName(system.name);
  const visual = getSystemVisual(system.name, system.catalogId);
  const pctStr = formatPercent(system.haveCount, system.totalRoms, 0);
  const denom = system.totalRoms > 0 ? system.totalRoms : 1;
  const haveWidth = (system.haveCount / denom) * 100;
  const partialWidth = ((system.partialCount ?? 0) / denom) * 100;
  const badWidth = (system.badHashCount / denom) * 100;

  return (
    <div
      role="button"
      tabIndex={0}
      onClick={() => onOpenSystem(system.id)}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onOpenSystem(system.id);
        }
      }}
      className="group relative rounded-2xl border border-border-subtle bg-surface-card hover:border-border-strong hover:-translate-y-0.5 transition-all overflow-hidden flex flex-col cursor-pointer shadow-sm hover:shadow-xl outline-none focus-visible:ring-2 focus-visible:ring-indigo-500/60"
    >
      {/* Visual Console Showcase */}
      <div
        className="relative w-full aspect-[16/10] flex items-center justify-center overflow-hidden"
        style={{
          background: `radial-gradient(circle at 50% 42%, ${visual.accentHex}2a, transparent 72%), var(--color-surface-elevated)`,
        }}
      >
        <div
          className="absolute top-0 left-0 right-0 h-[2px] opacity-85"
          style={{ backgroundColor: visual.accentHex }}
        />

        <ConsoleIcon
          systemName={system.name}
          catalogId={system.catalogId}
          className="w-14 h-14 group-hover:scale-105 transition-transform duration-200"
        />

        {!system.romFolder && (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onLinkFolder(system.id);
            }}
            className="absolute top-2.5 left-2.5 px-2 py-0.5 rounded-full bg-surface-base/85 backdrop-blur-sm border border-amber-500/35 text-[10px] font-medium text-amber-500 hover:bg-amber-500/15 transition-colors cursor-pointer"
          >
            Link folder
          </button>
        )}

        {hasManufacturer && (
          <span className="absolute bottom-2.5 left-2.5 text-[10px] font-medium text-ink-muted truncate max-w-[65%]">
            {manufacturer}
          </span>
        )}

        <span
          className="absolute bottom-2.5 right-2.5 px-1.5 py-0.5 rounded text-[9px] font-bold tracking-wider text-white/95 shadow-sm"
          style={{ backgroundColor: visual.accentHex }}
        >
          {visual.code}
        </span>

        {/* Hover Actions Menu */}
        <div
          ref={menuRef}
          className="absolute top-2 right-2 z-20"
          onClick={(e) => e.stopPropagation()}
        >
          <button
            type="button"
            aria-label={`Actions for ${consoleName}`}
            onClick={() => setMenuOpen((v) => !v)}
            className={`p-1.5 rounded-lg bg-surface-base/85 backdrop-blur-sm border border-border-subtle text-ink-secondary hover:text-ink-primary transition-opacity cursor-pointer ${
              menuOpen
                ? "opacity-100"
                : "opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
            }`}
          >
            <MoreHorizontal className="w-3.5 h-3.5" />
          </button>

          {menuOpen && (
            <div className="absolute right-0 mt-1.5 w-44 rounded-xl bg-surface-elevated border border-border-strong shadow-2xl py-1 text-xs">
              {system.romFolder && (
                <button
                  type="button"
                  disabled={isScanning}
                  onClick={() => {
                    setMenuOpen(false);
                    onScanSystem(system.id);
                  }}
                  className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover disabled:opacity-40 flex items-center gap-2 cursor-pointer"
                >
                  <RefreshCw className="w-3.5 h-3.5 text-indigo-400" />
                  Scan Console
                </button>
              )}
              <button
                type="button"
                onClick={() => {
                  setMenuOpen(false);
                  onLinkFolder(system.id);
                }}
                className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover flex items-center gap-2 cursor-pointer"
              >
                <FolderOpen className="w-3.5 h-3.5 text-ink-muted" />
                {system.romFolder ? "Change Folder..." : "Link ROM Folder..."}
              </button>
              <div className="my-1 border-t border-border-subtle" />
              <button
                type="button"
                onClick={() => {
                  setMenuOpen(false);
                  onDeleteSystem(system.id);
                }}
                className="w-full px-3 py-1.5 text-left text-rose-500 hover:bg-rose-500/10 flex items-center gap-2 cursor-pointer"
              >
                <Trash2 className="w-3.5 h-3.5" />
                Remove Console
              </button>
            </div>
          )}
        </div>
      </div>

      {/* Minimal Console Info */}
      <div className="p-3.5 space-y-2.5 flex-1 flex flex-col justify-between">
        <div className="space-y-0.5">
          <div className="flex items-baseline justify-between gap-2">
            <h3
              title={system.name}
              className="text-sm font-semibold tracking-tight text-ink-primary group-hover:text-indigo-400 transition-colors truncate"
            >
              {consoleName}
            </h3>
            <span
              className={`text-xs font-bold tabular-nums shrink-0 ${getPercentColorClass(
                system.haveCount,
                system.totalRoms
              )}`}
            >
              {pctStr}%
            </span>
          </div>
          <p className="text-[11px] text-ink-muted tabular-nums truncate">
            {system.haveCount.toLocaleString()} / {system.totalRoms.toLocaleString()} games
            {(system.matchedSize ?? 0) > 0 ? ` · ${formatBytes(system.matchedSize)}` : ""}
          </p>
        </div>

        <div className="h-[3px] w-full rounded-full bg-surface-hover overflow-hidden flex">
          <div
            className="h-full bg-emerald-500 transition-all"
            style={{ width: `${haveWidth}%` }}
          />
          {partialWidth > 0 && (
            <div
              className="h-full bg-sky-500 transition-all"
              style={{ width: `${partialWidth}%` }}
            />
          )}
          {badWidth > 0 && (
            <div className="h-full bg-rose-500 transition-all" style={{ width: `${badWidth}%` }} />
          )}
        </div>
      </div>
    </div>
  );
}
