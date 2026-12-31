import { useEffect, useRef, useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  Cpu,
  Database,
  Download,
  FilePenLine,
  FileUp,
  FolderOpen,
  Heart,
  Image,
  LayoutGrid,
  List,
  RefreshCw,
  Search,
  SlidersHorizontal,
  Sparkles,
  Trophy,
  Wrench,
  X,
} from "lucide-react";
import { formatPercent, getPercentColorClass } from "../../domain/formatters";
import { splitSystemName } from "../../domain/systems";
import { getSystemVisual } from "../../domain/systemVisuals";
import type { SystemSummary } from "../../types";
import { ConsoleIcon } from "../common/ConsoleIcon";

const CLASSIFICATIONS = [
  { value: "all", label: "All Types" },
  { value: "retail", label: "Retail" },
  { value: "prototype", label: "Prototypes & Betas" },
  { value: "hack", label: "Hacks & Translations" },
  { value: "homebrew", label: "Homebrew & Unlicensed" },
  { value: "bios", label: "BIOS" },
  { value: "revision", label: "Revisions / Alt" },
];

const PLAY_STATUS_LABELS: Record<string, string> = {
  playing: "Playing",
  play_next: "Play Next",
  completed: "Completed",
  backlog: "Backlog",
};

interface SystemHeaderProps {
  system: SystemSummary;
  isScanning: boolean;
  statusFilter: string;
  regionFilter: string;
  classFilter: string;
  raFilter: string;
  portFilter: string;
  favoriteOnly: boolean;
  playStatusFilter: string;
  search: string;
  viewMode: "table" | "grid";
  totalMatchedCount: number;
  onBackToLibrary?: () => void;
  onStatusChange: (status: string) => void;
  onRegionChange: (region: string) => void;
  onClassChange: (classification: string) => void;
  onRaFilterChange: (ra: string) => void;
  onPortFilterChange: (port: string) => void;
  onFavoriteOnlyChange: (fav: boolean) => void;
  onPlayStatusChange: (ps: string) => void;
  onSearchChange: (search: string) => void;
  onViewModeChange: (mode: "table" | "grid") => void;
  onLinkFolder: () => void;
  onScanSystem: () => void;
  onRefreshDat: () => void;
  onReplaceDat: () => void;
  onRenameMatched: () => void;
  onConvertSystem: () => void;
  onFetchCovers: () => void;
  onFetchMetadata: () => void;
  onSaveSmartView: () => void;
  onSyncRa: () => void;
  onExportMissing: () => void;
}

export function SystemHeader({
  system,
  isScanning,
  statusFilter,
  regionFilter,
  classFilter,
  raFilter,
  portFilter,
  favoriteOnly,
  playStatusFilter,
  search,
  viewMode,
  totalMatchedCount,
  onBackToLibrary,
  onStatusChange,
  onRegionChange,
  onClassChange,
  onRaFilterChange,
  onPortFilterChange,
  onFavoriteOnlyChange,
  onPlayStatusChange,
  onSearchChange,
  onViewModeChange,
  onLinkFolder,
  onScanSystem,
  onRefreshDat,
  onReplaceDat,
  onRenameMatched,
  onConvertSystem,
  onFetchCovers,
  onFetchMetadata,
  onSaveSmartView,
  onSyncRa,
  onExportMissing,
}: SystemHeaderProps) {
  const [toolsOpen, setToolsOpen] = useState(false);
  const [filtersOpen, setFiltersOpen] = useState(false);
  const toolsRef = useRef<HTMLDivElement | null>(null);
  const filtersRef = useRef<HTMLDivElement | null>(null);

  const visual = getSystemVisual(system.name, system.catalogId);
  const { manufacturer, consoleName, hasManufacturer } = splitSystemName(system.name);

  useEffect(() => {
    if (!toolsOpen && !filtersOpen) return;
    const handleClick = (e: MouseEvent) => {
      if (toolsOpen && toolsRef.current && !toolsRef.current.contains(e.target as Node)) {
        setToolsOpen(false);
      }
      if (filtersOpen && filtersRef.current && !filtersRef.current.contains(e.target as Node)) {
        setFiltersOpen(false);
      }
    };
    window.addEventListener("mousedown", handleClick);
    return () => window.removeEventListener("mousedown", handleClick);
  }, [toolsOpen, filtersOpen]);

  const pct = formatPercent(system.haveCount, system.totalRoms, 0);
  const pctNum = Number(pct) || 0;

  const activeFilterChips: Array<{ key: string; label: string; onRemove: () => void }> = [];
  if (regionFilter !== "all") {
    const regionLabel =
      system.subcategories.find((s) => s.key === regionFilter)?.label ?? regionFilter;
    activeFilterChips.push({
      key: "region",
      label: `Region: ${regionLabel}`,
      onRemove: () => onRegionChange("all"),
    });
  }
  if (classFilter !== "all") {
    const classLabel = CLASSIFICATIONS.find((c) => c.value === classFilter)?.label ?? classFilter;
    activeFilterChips.push({
      key: "class",
      label: `Type: ${classLabel}`,
      onRemove: () => onClassChange("all"),
    });
  }
  if (raFilter !== "all") {
    activeFilterChips.push({
      key: "ra",
      label: "Has RA",
      onRemove: () => onRaFilterChange("all"),
    });
  }
  if (portFilter !== "all") {
    activeFilterChips.push({
      key: "port",
      label: "Has PC Port",
      onRemove: () => onPortFilterChange("all"),
    });
  }
  if (favoriteOnly) {
    activeFilterChips.push({
      key: "fav",
      label: "Favorites",
      onRemove: () => onFavoriteOnlyChange(false),
    });
  }
  if (playStatusFilter !== "all") {
    activeFilterChips.push({
      key: "playStatus",
      label: `Status: ${PLAY_STATUS_LABELS[playStatusFilter] ?? playStatusFilter}`,
      onRemove: () => onPlayStatusChange("all"),
    });
  }

  const resetPopoverFilters = () => {
    onRegionChange("all");
    onClassChange("all");
    onRaFilterChange("all");
    onPortFilterChange("all");
    onFavoriteOnlyChange(false);
    onPlayStatusChange("all");
  };

  const statusTabs: Array<{ value: string; label: string; count: number }> = [
    { value: "all", label: "All", count: system.totalRoms },
    { value: "have", label: "Owned", count: system.haveCount },
    ...((system.partialCount ?? 0) > 0
      ? [{ value: "partial", label: "Partial", count: system.partialCount ?? 0 }]
      : []),
    { value: "missing", label: "Missing", count: system.missingCount },
    { value: "bad_hash", label: "Issues", count: system.badHashCount },
  ];

  return (
    <div
      className="px-6 py-3.5 border-b border-border-subtle space-y-3 shrink-0"
      style={{
        background: `linear-gradient(180deg, ${visual.accentHex}16 0%, var(--color-surface-elevated) 100%)`,
      }}
    >
      {/* Row 1: Breadcrumb + Console Identity + Primary Actions */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="min-w-0 space-y-1">
          <div className="flex items-center gap-1 text-[11px] text-ink-muted">
            {onBackToLibrary ? (
              <button
                type="button"
                onClick={onBackToLibrary}
                className="hover:text-ink-primary transition-colors cursor-pointer"
              >
                Library
              </button>
            ) : (
              <span>Library</span>
            )}
            {hasManufacturer && (
              <>
                <ChevronRight className="w-3 h-3 opacity-60" />
                <span>{manufacturer}</span>
              </>
            )}
          </div>

          <div className="flex items-center gap-3 min-w-0">
            <div
              className="w-9 h-9 rounded-xl border border-border-subtle flex items-center justify-center shrink-0"
              style={{ backgroundColor: `${visual.accentHex}1c` }}
            >
              <ConsoleIcon
                systemName={system.name}
                catalogId={system.catalogId}
                className="w-5 h-5"
              />
            </div>
            <div className="min-w-0">
              <h2
                title={system.name}
                className="text-lg font-semibold tracking-tight text-ink-primary truncate leading-tight"
              >
                {consoleName}
              </h2>
              <div className="flex items-center gap-2.5 mt-0.5 text-[11px] text-ink-muted tabular-nums">
                <span className="w-20 h-1.5 rounded-full bg-surface-hover overflow-hidden inline-block shrink-0">
                  <span
                    className="block h-full bg-emerald-500 transition-all"
                    style={{ width: `${Math.min(100, Math.max(0, pctNum))}%` }}
                  />
                </span>
                <span
                  className={`font-semibold ${getPercentColorClass(
                    system.haveCount,
                    system.totalRoms
                  )}`}
                >
                  {pct}% owned
                </span>
                <span>·</span>
                <span>{totalMatchedCount.toLocaleString()} shown</span>
              </div>
            </div>
          </div>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          {!system.romFolder && (
            <button
              type="button"
              onClick={onLinkFolder}
              className="px-3 py-1.5 rounded-xl bg-amber-500/15 hover:bg-amber-500/25 border border-amber-500/35 text-xs font-medium text-amber-500 flex items-center gap-1.5 transition-colors cursor-pointer"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              Link Folder
            </button>
          )}

          <button
            type="button"
            onClick={onScanSystem}
            disabled={isScanning || !system.romFolder}
            className="px-3.5 py-1.5 rounded-xl bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 disabled:pointer-events-none text-xs font-semibold text-white flex items-center gap-1.5 transition-colors cursor-pointer shadow-sm"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${isScanning ? "animate-spin" : ""}`} />
            Scan
          </button>

          <div className="relative" ref={toolsRef}>
            <button
              type="button"
              onClick={() => setToolsOpen((v) => !v)}
              className="px-3 py-1.5 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary flex items-center gap-1.5 transition-colors cursor-pointer"
            >
              <Wrench className="w-3.5 h-3.5 text-ink-muted" />
              Tools
              <ChevronDown className="w-3.5 h-3.5 text-ink-muted" />
            </button>
            {toolsOpen && (
              <div className="absolute right-0 mt-1.5 w-52 rounded-xl bg-surface-elevated border border-border-strong shadow-2xl py-1.5 z-30 text-xs">
                <div className="px-3 py-1 text-[10px] font-semibold uppercase tracking-wider text-ink-muted">
                  Library &amp; Files
                </div>
                <button
                  type="button"
                  onClick={() => {
                    setToolsOpen(false);
                    onLinkFolder();
                  }}
                  className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover flex items-center gap-2 cursor-pointer"
                >
                  <FolderOpen className="w-3.5 h-3.5 text-ink-muted" />
                  {system.romFolder ? "Change Folder..." : "Link Folder..."}
                </button>
                <button
                  type="button"
                  disabled={isScanning || system.haveCount === 0}
                  onClick={() => {
                    setToolsOpen(false);
                    onRenameMatched();
                  }}
                  className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover disabled:opacity-40 flex items-center gap-2 cursor-pointer"
                >
                  <FilePenLine className="w-3.5 h-3.5 text-ink-muted" />
                  Rename Matched
                </button>
                <button
                  type="button"
                  disabled={isScanning || system.haveCount === 0}
                  onClick={() => {
                    setToolsOpen(false);
                    onConvertSystem();
                  }}
                  className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover disabled:opacity-40 flex items-center gap-2 cursor-pointer"
                >
                  <RefreshCw className="w-3.5 h-3.5 text-indigo-400" />
                  Convert Selected...
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setToolsOpen(false);
                    onExportMissing();
                  }}
                  className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover flex items-center gap-2 cursor-pointer"
                >
                  <Download className="w-3.5 h-3.5 text-ink-muted" />
                  Export Missing
                </button>

                <div className="my-1.5 border-t border-border-subtle" />
                <div className="px-3 py-1 text-[10px] font-semibold uppercase tracking-wider text-ink-muted">
                  Artwork &amp; Metadata
                </div>
                <button
                  type="button"
                  onClick={() => {
                    setToolsOpen(false);
                    onFetchCovers();
                  }}
                  className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover flex items-center gap-2 cursor-pointer"
                >
                  <Image className="w-3.5 h-3.5 text-sky-400" />
                  Fetch Missing Covers
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setToolsOpen(false);
                    onFetchMetadata();
                  }}
                  className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover flex items-center gap-2 cursor-pointer"
                >
                  <Database className="w-3.5 h-3.5 text-sky-400" />
                  Fetch Rich Metadata
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setToolsOpen(false);
                    onSyncRa();
                  }}
                  className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover flex items-center gap-2 cursor-pointer"
                >
                  <Trophy className="w-3.5 h-3.5 text-amber-500" />
                  Sync RetroAchievements
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setToolsOpen(false);
                    onSaveSmartView();
                  }}
                  className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover flex items-center gap-2 cursor-pointer"
                >
                  <Sparkles className="w-3.5 h-3.5 text-indigo-400" />
                  Save Smart View...
                </button>

                <div className="my-1.5 border-t border-border-subtle" />
                <div className="px-3 py-1 text-[10px] font-semibold uppercase tracking-wider text-ink-muted">
                  DAT Source
                </div>
                <button
                  type="button"
                  disabled={isScanning}
                  onClick={() => {
                    setToolsOpen(false);
                    onRefreshDat();
                  }}
                  className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover disabled:opacity-40 flex items-center gap-2 cursor-pointer"
                >
                  <RefreshCw className="w-3.5 h-3.5 text-ink-muted" />
                  Refresh DAT
                </button>
                <button
                  type="button"
                  disabled={isScanning}
                  onClick={() => {
                    setToolsOpen(false);
                    onReplaceDat();
                  }}
                  className="w-full px-3 py-1.5 text-left text-ink-primary hover:bg-surface-hover disabled:opacity-40 flex items-center gap-2 cursor-pointer"
                >
                  <FileUp className="w-3.5 h-3.5 text-ink-muted" />
                  Replace DAT...
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Row 2: Status Segmented Control + Search + Filters Popover + View Switch */}
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex items-center rounded-xl bg-surface-base border border-border-subtle p-0.5 text-xs overflow-x-auto max-w-full">
          {statusTabs.map((tab) => {
            const active = statusFilter === tab.value;
            return (
              <button
                key={tab.value}
                type="button"
                onClick={() => onStatusChange(tab.value)}
                className={`px-2.5 py-1 rounded-lg font-medium flex items-center gap-1.5 transition-colors cursor-pointer shrink-0 ${
                  active
                    ? "bg-surface-hover text-ink-primary"
                    : "text-ink-muted hover:text-ink-primary"
                }`}
              >
                <span>{tab.label}</span>
                <span className="text-[10px] tabular-nums opacity-75">
                  {tab.count.toLocaleString()}
                </span>
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2 flex-wrap">
          <div className="relative">
            <Search className="w-3.5 h-3.5 text-ink-muted absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              value={search}
              onChange={(e) => onSearchChange(e.target.value)}
              placeholder="Search games, filenames, CRC..."
              className="pl-8 pr-3 py-1.5 w-52 sm:w-60 rounded-xl bg-surface-card border border-border-subtle text-xs text-ink-primary placeholder:text-ink-muted focus:outline-none focus:border-indigo-500"
            />
          </div>

          <div className="relative" ref={filtersRef}>
            <button
              type="button"
              onClick={() => setFiltersOpen((v) => !v)}
              className={`px-3 py-1.5 rounded-xl border text-xs font-medium flex items-center gap-1.5 transition-colors cursor-pointer ${
                activeFilterChips.length > 0 || filtersOpen
                  ? "bg-indigo-500/15 border-indigo-500/35 text-indigo-400"
                  : "bg-surface-card border-border-subtle text-ink-primary hover:bg-surface-hover"
              }`}
            >
              <SlidersHorizontal className="w-3.5 h-3.5" />
              <span>Filters</span>
              {activeFilterChips.length > 0 && (
                <span className="px-1.5 py-0.25 rounded-full bg-indigo-500 text-white text-[10px] font-semibold tabular-nums">
                  {activeFilterChips.length}
                </span>
              )}
            </button>

            {filtersOpen && (
              <div className="absolute right-0 mt-1.5 w-80 max-w-[90vw] rounded-2xl bg-surface-elevated border border-border-strong shadow-2xl p-4 space-y-4 z-30 text-xs">
                <div className="space-y-2">
                  <div className="text-[10px] font-semibold uppercase tracking-wider text-ink-muted">
                    Quick Toggles
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    <button
                      type="button"
                      onClick={() => onRaFilterChange(raFilter === "any" ? "all" : "any")}
                      className={`px-2.5 py-1 rounded-full text-xs font-medium border inline-flex items-center gap-1 transition-colors cursor-pointer ${
                        raFilter !== "all"
                          ? "bg-amber-500/20 text-amber-400 border-amber-500/40"
                          : "bg-surface-card text-ink-secondary hover:text-ink-primary border-border-subtle"
                      }`}
                    >
                      <Trophy className="w-3 h-3" />
                      Has RA
                    </button>
                    <button
                      type="button"
                      onClick={() => onPortFilterChange(portFilter === "any" ? "all" : "any")}
                      className={`px-2.5 py-1 rounded-full text-xs font-medium border inline-flex items-center gap-1 transition-colors cursor-pointer ${
                        portFilter !== "all"
                          ? "bg-indigo-500/20 text-indigo-400 border-indigo-500/40"
                          : "bg-surface-card text-ink-secondary hover:text-ink-primary border-border-subtle"
                      }`}
                    >
                      <Cpu className="w-3 h-3" />
                      Has PC Port
                    </button>
                    <button
                      type="button"
                      onClick={() => onFavoriteOnlyChange(!favoriteOnly)}
                      className={`px-2.5 py-1 rounded-full text-xs font-medium border inline-flex items-center gap-1 transition-colors cursor-pointer ${
                        favoriteOnly
                          ? "bg-rose-500/20 text-rose-400 border-rose-500/40"
                          : "bg-surface-card text-ink-secondary hover:text-ink-primary border-border-subtle"
                      }`}
                    >
                      <Heart className={`w-3 h-3 ${favoriteOnly ? "fill-current" : ""}`} />
                      Favorites
                    </button>
                  </div>
                </div>

                {system.subcategories.length > 0 && (
                  <div className="space-y-2">
                    <div className="text-[10px] font-semibold uppercase tracking-wider text-ink-muted">
                      Region
                    </div>
                    <div className="flex flex-wrap gap-1.5 max-h-28 overflow-y-auto pr-1">
                      <button
                        type="button"
                        onClick={() => onRegionChange("all")}
                        className={`px-2 py-0.5 rounded-full text-[11px] font-medium border transition-colors cursor-pointer ${
                          regionFilter === "all"
                            ? "bg-indigo-500/15 text-indigo-400 border-indigo-500/35"
                            : "bg-surface-card text-ink-muted border-border-subtle hover:text-ink-primary"
                        }`}
                      >
                        All Regions
                      </button>
                      {system.subcategories.map((sub) => (
                        <button
                          key={sub.key}
                          type="button"
                          onClick={() => onRegionChange(sub.key)}
                          className={`px-2 py-0.5 rounded-full text-[11px] font-medium border transition-colors cursor-pointer tabular-nums ${
                            regionFilter === sub.key
                              ? "bg-indigo-500/15 text-indigo-400 border-indigo-500/35"
                              : "bg-surface-card text-ink-muted border-border-subtle hover:text-ink-primary"
                          }`}
                        >
                          {sub.label} ({sub.haveCount}/{sub.totalRoms})
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                <div className="grid grid-cols-2 gap-2.5">
                  <div className="space-y-1">
                    <label className="text-[10px] font-semibold uppercase tracking-wider text-ink-muted block">
                      Release Type
                    </label>
                    <select
                      value={classFilter}
                      onChange={(e) => onClassChange(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-surface-card border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
                    >
                      {CLASSIFICATIONS.map((c) => (
                        <option key={c.value} value={c.value}>
                          {c.label}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="space-y-1">
                    <label className="text-[10px] font-semibold uppercase tracking-wider text-ink-muted block">
                      Play Status
                    </label>
                    <select
                      value={playStatusFilter}
                      onChange={(e) => onPlayStatusChange(e.target.value)}
                      className="w-full px-2.5 py-1.5 rounded-lg bg-surface-card border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
                    >
                      <option value="all">All Statuses</option>
                      <option value="playing">Playing</option>
                      <option value="play_next">Play Next</option>
                      <option value="completed">Completed</option>
                      <option value="backlog">Backlog</option>
                    </select>
                  </div>
                </div>

                {activeFilterChips.length > 0 && (
                  <div className="pt-2 border-t border-border-subtle flex justify-end">
                    <button
                      type="button"
                      onClick={resetPopoverFilters}
                      className="text-[11px] font-medium text-indigo-400 hover:text-indigo-300 cursor-pointer"
                    >
                      Reset Filters
                    </button>
                  </div>
                )}
              </div>
            )}
          </div>

          <div className="flex items-center rounded-xl bg-surface-card border border-border-subtle p-0.5">
            <button
              type="button"
              onClick={() => onViewModeChange("grid")}
              title="Cover Grid View"
              className={`p-1.5 rounded-lg transition-colors cursor-pointer ${
                viewMode === "grid"
                  ? "bg-surface-hover text-ink-primary"
                  : "text-ink-muted hover:text-ink-primary"
              }`}
            >
              <LayoutGrid className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              onClick={() => onViewModeChange("table")}
              title="Audit Table View"
              className={`p-1.5 rounded-lg transition-colors cursor-pointer ${
                viewMode === "table"
                  ? "bg-surface-hover text-ink-primary"
                  : "text-ink-muted hover:text-ink-primary"
              }`}
            >
              <List className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      </div>

      {/* Conditional Row 3: Removable Active Filter Chips */}
      {activeFilterChips.length > 0 && (
        <div className="flex flex-wrap items-center gap-1.5">
          {activeFilterChips.map((chip) => (
            <span
              key={chip.key}
              className="inline-flex items-center gap-1 pl-2.5 pr-1.5 py-0.5 rounded-full bg-indigo-500/12 border border-indigo-500/30 text-[11px] font-medium text-indigo-400"
            >
              {chip.label}
              <button
                type="button"
                aria-label={`Remove ${chip.label} filter`}
                onClick={chip.onRemove}
                className="p-0.5 rounded-full hover:bg-indigo-500/20 cursor-pointer"
              >
                <X className="w-2.5 h-2.5" />
              </button>
            </span>
          ))}
          <button
            type="button"
            onClick={resetPopoverFilters}
            className="text-[11px] text-ink-muted hover:text-ink-primary px-1.5 cursor-pointer"
          >
            Clear all
          </button>
        </div>
      )}
    </div>
  );
}
