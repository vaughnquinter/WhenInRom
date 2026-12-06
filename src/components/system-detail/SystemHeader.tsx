import { useEffect, useRef, useState } from "react";
import {
  ChevronDown,
  Download,
  FilePenLine,
  FileUp,
  FolderOpen,
  RefreshCw,
  Search,
  Wrench,
} from "lucide-react";
import { formatPercent, getPercentColorClass } from "../../domain/formatters";
import type { SystemSummary } from "../../types";
import { FilterPill } from "../common/Badges";

const REGIONS = ["all", "USA", "Europe", "Japan", "World", "Other Regions"];

const CLASSIFICATIONS = [
  { value: "all", label: "All Types" },
  { value: "retail", label: "Retail" },
  { value: "prototype", label: "Prototypes & Betas" },
  { value: "hack", label: "Hacks & Translations" },
  { value: "homebrew", label: "Homebrew & Unlicensed" },
  { value: "bios", label: "BIOS" },
  { value: "revision", label: "Revisions / Alt" },
];

interface SystemHeaderProps {
  system: SystemSummary;
  isScanning: boolean;
  statusFilter: string;
  regionFilter: string;
  classFilter: string;
  search: string;
  onStatusChange: (status: string) => void;
  onRegionChange: (region: string) => void;
  onClassChange: (classification: string) => void;
  onSearchChange: (search: string) => void;
  onLinkFolder: () => void;
  onScanSystem: () => void;
  onRefreshDat: () => void;
  onReplaceDat: () => void;
  onRenameMatched: () => void;
  onExportMissing: () => void;
}

export function SystemHeader({
  system,
  isScanning,
  statusFilter,
  regionFilter,
  classFilter,
  search,
  onStatusChange,
  onRegionChange,
  onClassChange,
  onSearchChange,
  onLinkFolder,
  onScanSystem,
  onRefreshDat,
  onReplaceDat,
  onRenameMatched,
  onExportMissing,
}: SystemHeaderProps) {
  const [toolsOpen, setToolsOpen] = useState(false);
  const toolsRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!toolsOpen) return;
    const handleClick = (e: MouseEvent) => {
      if (toolsRef.current && !toolsRef.current.contains(e.target as Node)) {
        setToolsOpen(false);
      }
    };
    window.addEventListener("mousedown", handleClick);
    return () => window.removeEventListener("mousedown", handleClick);
  }, [toolsOpen]);

  const activeSub =
    regionFilter !== "all" ? system.subcategories.find((s) => s.key === regionFilter) : undefined;

  const pct = activeSub
    ? formatPercent(activeSub.haveCount, activeSub.totalRoms, 2)
    : formatPercent(system.haveCount, system.totalRoms, 2);

  return (
    <div className="px-6 lg:px-8 py-5 border-b border-border-subtle bg-surface-elevated/40 space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="min-w-0">
          <h2 className="text-xl font-semibold tracking-tight text-zinc-100 truncate">
            {system.name}
          </h2>
          <p className="text-xs text-zinc-400 mt-1 truncate">
            {system.description}
            {system.version ? ` · v${system.version}` : ""}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={onLinkFolder}
            className="px-3 py-2 rounded-lg bg-surface-elevated hover:bg-zinc-800 border border-border-subtle text-xs font-medium text-zinc-200 flex items-center gap-2 transition-colors cursor-pointer max-w-xs"
            title={system.romFolder ?? "Select ROM folder"}
          >
            <FolderOpen className="w-3.5 h-3.5 text-zinc-400 shrink-0" />
            <span className="truncate">{system.romFolder ?? "Link ROM Folder"}</span>
          </button>

          <button
            onClick={onScanSystem}
            disabled={isScanning || !system.romFolder}
            className="px-3.5 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 disabled:pointer-events-none text-xs font-medium text-white flex items-center gap-1.5 transition-colors cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${isScanning ? "animate-spin" : ""}`} />
            Scan Now
          </button>

          <div className="relative" ref={toolsRef}>
            <button
              type="button"
              onClick={() => setToolsOpen((v) => !v)}
              className="px-3 py-2 rounded-lg bg-surface-elevated hover:bg-zinc-800 border border-border-subtle text-xs font-medium text-zinc-200 flex items-center gap-1.5 transition-colors cursor-pointer"
            >
              <Wrench className="w-3.5 h-3.5 text-zinc-400" />
              Tools
              <ChevronDown className="w-3.5 h-3.5 text-zinc-500" />
            </button>

            {toolsOpen && (
              <div className="absolute right-0 mt-1.5 w-52 rounded-xl bg-zinc-900 border border-border-strong shadow-xl py-1.5 z-30 text-xs">
                <button
                  type="button"
                  disabled={isScanning}
                  onClick={() => {
                    setToolsOpen(false);
                    onRefreshDat();
                  }}
                  className="w-full px-3 py-2 text-left text-zinc-200 hover:bg-zinc-800 disabled:opacity-40 flex items-center gap-2.5 cursor-pointer"
                >
                  <RefreshCw className="w-3.5 h-3.5 text-zinc-400" />
                  Refresh DAT
                </button>
                <button
                  type="button"
                  disabled={isScanning}
                  onClick={() => {
                    setToolsOpen(false);
                    onReplaceDat();
                  }}
                  className="w-full px-3 py-2 text-left text-zinc-200 hover:bg-zinc-800 disabled:opacity-40 flex items-center gap-2.5 cursor-pointer"
                >
                  <FileUp className="w-3.5 h-3.5 text-zinc-400" />
                  Replace DAT...
                </button>
                <button
                  type="button"
                  disabled={isScanning || system.haveCount === 0}
                  onClick={() => {
                    setToolsOpen(false);
                    onRenameMatched();
                  }}
                  className="w-full px-3 py-2 text-left text-zinc-200 hover:bg-zinc-800 disabled:opacity-40 flex items-center gap-2.5 cursor-pointer"
                >
                  <FilePenLine className="w-3.5 h-3.5 text-zinc-400" />
                  Rename Matched
                </button>
                <div className="my-1 border-t border-border-subtle" />
                <button
                  type="button"
                  onClick={() => {
                    setToolsOpen(false);
                    onExportMissing();
                  }}
                  className="w-full px-3 py-2 text-left text-zinc-200 hover:bg-zinc-800 flex items-center gap-2.5 cursor-pointer"
                >
                  <Download className="w-3.5 h-3.5 text-zinc-400" />
                  Export Missing
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-1.5">
          <FilterPill
            active={statusFilter === "all"}
            onClick={() => onStatusChange("all")}
            label={`All (${system.totalRoms.toLocaleString()})`}
          />
          <FilterPill
            active={statusFilter === "have"}
            onClick={() => onStatusChange("have")}
            label={`Have (${system.haveCount.toLocaleString()})`}
            tone="emerald"
          />
          <FilterPill
            active={statusFilter === "missing"}
            onClick={() => onStatusChange("missing")}
            label={`Missing (${system.missingCount.toLocaleString()})`}
            tone="amber"
          />
          <FilterPill
            active={statusFilter === "bad_hash"}
            onClick={() => onStatusChange("bad_hash")}
            label={`Hash Mismatch (${system.badHashCount.toLocaleString()})`}
            tone="rose"
          />
          <span
            className={`ml-2 text-xs font-semibold tabular-nums ${getPercentColorClass(
              activeSub ? activeSub.haveCount : system.haveCount,
              activeSub ? activeSub.totalRoms : system.totalRoms
            )}`}
          >
            {activeSub
              ? `${pct}% Complete (${activeSub.label}: ${activeSub.haveCount.toLocaleString()}/${activeSub.totalRoms.toLocaleString()})`
              : `${pct}% Complete`}
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <select
            value={classFilter}
            onChange={(e) => onClassChange(e.target.value)}
            className="px-3 py-1.5 rounded-lg bg-zinc-900 border border-zinc-800 text-xs text-zinc-200 focus:outline-none focus:border-indigo-500"
          >
            {CLASSIFICATIONS.map((c) => (
              <option key={c.value} value={c.value}>
                {c.label}
              </option>
            ))}
          </select>

          <select
            value={regionFilter}
            onChange={(e) => onRegionChange(e.target.value)}
            className="px-3 py-1.5 rounded-lg bg-zinc-900 border border-zinc-800 text-xs text-zinc-200 focus:outline-none focus:border-indigo-500"
          >
            {REGIONS.map((r) => (
              <option key={r} value={r}>
                {r === "all" ? "All Regions" : r}
              </option>
            ))}
          </select>

          <div className="relative">
            <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={search}
              onChange={(e) => onSearchChange(e.target.value)}
              placeholder="Search title, ROM, or CRC..."
              className="pl-8 pr-3 py-1.5 w-64 rounded-lg bg-zinc-900 border border-zinc-800 text-xs text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-indigo-500"
            />
          </div>
        </div>
      </div>
    </div>
  );
}
