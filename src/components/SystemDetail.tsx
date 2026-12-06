import { useEffect, useRef, useState } from "react";
import {
  CheckCircle2,
  XCircle,
  AlertTriangle,
  Search,
  FolderOpen,
  RefreshCw,
  Download,
  Copy,
  Check,
  ExternalLink,
  FileUp,
  FilePenLine,
  ChevronDown,
  Wrench,
} from "lucide-react";
import { api, formatBytes, formatPercent, getPercentColorClass } from "../api";
import { parseAppError } from "../api/tauri";
import { buildSystemMissingExport, saveTextExport } from "../domain/exporters";
import type { RomEntryView, SystemSummary } from "../types";
import { ContextMenu, type ContextMenuItem } from "./ContextMenu";
import { useVirtualRows } from "../hooks/useVirtualRows";

interface SystemDetailProps {
  system: SystemSummary;
  initialSubcategory?: string;
  refreshKey?: number;
  isScanning: boolean;
  onLinkFolder: (systemId: number) => void;
  onScanSystem: (systemId: number) => void;
  onRefreshDat: (systemId: number) => void;
  onReplaceDat: (systemId: number) => void;
  onRenameMatched: (systemId: number) => void;
  onNotify?: (message: string) => void;
}

const REGIONS = [
  "all",
  "USA",
  "Europe",
  "Japan",
  "World",
  "Other Regions",
];

const CLASSIFICATIONS = [
  { value: "all", label: "All Types" },
  { value: "retail", label: "Retail" },
  { value: "prototype", label: "Prototypes & Betas" },
  { value: "hack", label: "Hacks & Translations" },
  { value: "homebrew", label: "Homebrew & Unlicensed" },
  { value: "bios", label: "BIOS" },
  { value: "revision", label: "Revisions / Alt" },
];

export function SystemDetail({
  system,
  initialSubcategory,
  refreshKey = 0,
  isScanning,
  onLinkFolder,
  onScanSystem,
  onRefreshDat,
  onReplaceDat,
  onRenameMatched,
  onNotify,
}: SystemDetailProps) {
  const [roms, setRoms] = useState<RomEntryView[]>([]);
  const [ctxMenu, setCtxMenu] = useState<{
    x: number;
    y: number;
    rom: RomEntryView;
  } | null>(null);
  const { scrollRef, startIdx, endIdx, topPad, bottomPad } = useVirtualRows({
    totalCount: roms.length,
    rowHeight: 52,
  });
  const visibleRoms = roms.slice(startIdx, endIdx);

  const [statusFilter, setStatusFilter] = useState<string>("all");
  const [regionFilter, setRegionFilter] = useState<string>(
    initialSubcategory ?? "all"
  );
  const [classFilter, setClassFilter] = useState<string>("all");
  const [search, setSearch] = useState<string>("");
  const [rowLimit, setRowLimit] = useState<number | null>(500);
  const [loading, setLoading] = useState<boolean>(false);
  const [copiedId, setCopiedId] = useState<number | null>(null);
  const [toolsOpen, setToolsOpen] = useState<boolean>(false);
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

  const hasNonStatusFilters =
    search.trim().length > 0 ||
    regionFilter !== "all" ||
    classFilter !== "all";
  const hasAnyFilters = statusFilter !== "all" || hasNonStatusFilters;

  const clearFilters = () => {
    setStatusFilter("all");
    setRegionFilter("all");
    setClassFilter("all");
    setSearch("");
  };

  useEffect(() => {
    setRegionFilter(initialSubcategory ?? "all");
  }, [system.id, initialSubcategory]);

  useEffect(() => {
    setRowLimit(500);
  }, [system.id, statusFilter, regionFilter, classFilter, search]);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    api
      .getSystemRoms(
        system.id,
        statusFilter,
        search,
        regionFilter,
        classFilter,
        rowLimit
      )
      .then((data) => {
        if (!cancelled) setRoms(data);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [
    system.id,
    system.lastScanned,
    refreshKey,
    statusFilter,
    regionFilter,
    classFilter,
    search,
    rowLimit,
  ]);

  const activeSub =
    regionFilter !== "all"
      ? system.subcategories.find((s) => s.key === regionFilter)
      : undefined;

  const pct = activeSub
    ? formatPercent(activeSub.haveCount, activeSub.totalRoms, 2)
    : formatPercent(system.haveCount, system.totalRoms, 2);

  const handleCopy = (id: number, text: string) => {
    navigator.clipboard.writeText(text);
    setCopiedId(id);
    setTimeout(() => setCopiedId(null), 1500);
  };

  const handleExportMissing = async () => {
    try {
      const missing = await api.getSystemRoms(
        system.id,
        "missing",
        search,
        regionFilter,
        classFilter,
        null
      );
      const { defaultFileName, content } = buildSystemMissingExport(
        system.name,
        missing
      );
      const savedPath = await saveTextExport(
        defaultFileName,
        content,
        `Export Missing ROMs — ${system.name}`
      );
      if (savedPath) {
        onNotify?.(`Exported ${missing.length.toLocaleString()} missing ROMs.`);
      }
    } catch (e) {
      onNotify?.(parseAppError(e).message);
    }
  };

  return (
    <div className="h-full flex flex-col">
      {/* System Header */}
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
              onClick={() => onLinkFolder(system.id)}
              className="px-3 py-2 rounded-lg bg-surface-elevated hover:bg-zinc-800 border border-border-subtle text-xs font-medium text-zinc-200 flex items-center gap-2 transition-colors cursor-pointer max-w-xs"
              title={system.romFolder ?? "Select ROM folder"}
            >
              <FolderOpen className="w-3.5 h-3.5 text-zinc-400 shrink-0" />
              <span className="truncate">
                {system.romFolder ?? "Link ROM Folder"}
              </span>
            </button>

            <button
              onClick={() => onScanSystem(system.id)}
              disabled={isScanning || !system.romFolder}
              className="px-3.5 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 disabled:pointer-events-none text-xs font-medium text-white flex items-center gap-1.5 transition-colors cursor-pointer"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${isScanning ? "animate-spin" : ""}`}
              />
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
                      onRefreshDat(system.id);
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
                      onReplaceDat(system.id);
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
                      onRenameMatched(system.id);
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
                      handleExportMissing();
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

        {/* Stats & Filter Bar */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-1.5">
            <FilterPill
              active={statusFilter === "all"}
              onClick={() => setStatusFilter("all")}
              label={`All (${system.totalRoms.toLocaleString()})`}
            />
            <FilterPill
              active={statusFilter === "have"}
              onClick={() => setStatusFilter("have")}
              label={`Have (${system.haveCount.toLocaleString()})`}
              tone="emerald"
            />
            <FilterPill
              active={statusFilter === "missing"}
              onClick={() => setStatusFilter("missing")}
              label={`Missing (${system.missingCount.toLocaleString()})`}
              tone="amber"
            />
            <FilterPill
              active={statusFilter === "bad_hash"}
              onClick={() => setStatusFilter("bad_hash")}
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
              onChange={(e) => setClassFilter(e.target.value)}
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
              onChange={(e) => setRegionFilter(e.target.value)}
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
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search title, ROM, or CRC..."
                className="pl-8 pr-3 py-1.5 w-64 rounded-lg bg-zinc-900 border border-zinc-800 text-xs text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-indigo-500"
              />
            </div>
          </div>
        </div>
      </div>

      {/* ROM Table */}
      <div ref={scrollRef} className="flex-1 overflow-auto">
        <table className="w-full text-left border-collapse">
          <thead className="sticky top-0 bg-zinc-950/95 backdrop-blur border-b border-zinc-800 text-[11px] font-semibold uppercase tracking-wider text-zinc-500 z-10">
            <tr>
              <th className="py-3 pl-8 pr-4 w-28">Status</th>
              <th className="py-3 px-4">Game / ROM</th>
              <th className="py-3 px-4 w-32">Region</th>
              <th className="py-3 px-4 w-24 text-right">Size</th>
              <th className="py-3 px-4 w-32">CRC32</th>
              <th className="py-3 pl-4 pr-8">Matched File</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-zinc-800/50 text-xs">
            {loading && roms.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-12 text-center text-zinc-500">
                  Loading ROM catalog...
                </td>
              </tr>
            ) : roms.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-14 px-8 text-center">
                  {statusFilter === "bad_hash" && !hasNonStatusFilters ? (
                    <div className="inline-flex flex-col items-center gap-2">
                      <CheckCircle2 className="w-7 h-7 text-emerald-400" />
                      <p className="text-sm font-medium text-zinc-200">
                        0 Hash Mismatches
                      </p>
                      <p className="text-xs text-zinc-500">
                        All matched ROMs in {system.name} pass hash verification.
                      </p>
                    </div>
                  ) : statusFilter === "missing" &&
                    !hasNonStatusFilters &&
                    system.haveCount > 0 ? (
                    <div className="inline-flex flex-col items-center gap-2">
                      <CheckCircle2 className="w-7 h-7 text-amber-400" />
                      <p className="text-sm font-medium text-zinc-200">
                        Nothing Missing!
                      </p>
                      <p className="text-xs text-zinc-500">
                        100% of {system.name} is verified.
                      </p>
                    </div>
                  ) : !system.romFolder &&
                    statusFilter === "have" &&
                    !hasNonStatusFilters ? (
                    <div className="inline-flex flex-col items-center gap-3">
                      <FolderOpen className="w-7 h-7 text-zinc-500" />
                      <div className="space-y-1">
                        <p className="text-sm font-medium text-zinc-200">
                          No ROM folder linked yet
                        </p>
                        <p className="text-xs text-zinc-500">
                          Link a folder and scan to verify your {system.name} ROMs.
                        </p>
                      </div>
                      <button
                        onClick={() => onLinkFolder(system.id)}
                        className="px-3.5 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium transition-colors cursor-pointer"
                      >
                        Link ROM Folder
                      </button>
                    </div>
                  ) : (
                    <div className="inline-flex flex-col items-center gap-2.5">
                      <Search className="w-6 h-6 text-zinc-600" />
                      <p className="text-xs text-zinc-400">
                        No ROMs match the current filters.
                      </p>
                      {hasAnyFilters && (
                        <button
                          onClick={clearFilters}
                          className="px-3 py-1.5 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-300 transition-colors cursor-pointer"
                        >
                          Clear Filters
                        </button>
                      )}
                    </div>
                  )}
                </td>
              </tr>
            ) : (
              <>
                {topPad > 0 && (
                  <tr style={{ height: topPad }} aria-hidden="true">
                    <td colSpan={6} />
                  </tr>
                )}
                {visibleRoms.map((rom) => (
                <tr
                  key={rom.id}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    setCtxMenu({ x: e.clientX, y: e.clientY, rom });
                  }}
                  className="hover:bg-zinc-900/50 transition-colors"
                >
                  <td className="py-2.5 pl-8 pr-4">
                    <StatusBadge status={rom.status} />
                  </td>
                  <td className="py-2.5 px-4">
                    <div className="flex items-center gap-2 flex-wrap">
                      <span className="font-medium text-zinc-100">
                        {rom.gameName}
                      </span>
                      {rom.classification !== "retail" && (
                        <ClassificationBadge type={rom.classification} />
                      )}
                    </div>
                    {rom.romName !== rom.gameName && (
                      <div className="text-[11px] text-zinc-500">
                        {rom.romName}
                      </div>
                    )}
                  </td>
                  <td className="py-2.5 px-4">
                    <span className="px-2 py-0.5 rounded bg-zinc-900 border border-zinc-800 text-[11px] text-zinc-300">
                      {rom.region}
                    </span>
                  </td>
                  <td className="py-2.5 px-4 text-right tabular-nums text-zinc-400">
                    {formatBytes(rom.size)}
                  </td>
                  <td className="py-2.5 px-4 font-mono text-[11px] text-zinc-400">
                    <div>
                      {rom.crc ? (
                        <button
                          onClick={() => handleCopy(rom.id, rom.crc!)}
                          className="inline-flex items-center gap-1 hover:text-zinc-200 cursor-pointer"
                          title="Copy expected DAT CRC32"
                        >
                          {rom.crc.toUpperCase()}
                          {copiedId === rom.id ? (
                            <Check className="w-3 h-3 text-emerald-400" />
                          ) : (
                            <Copy className="w-3 h-3 opacity-40" />
                          )}
                        </button>
                      ) : (
                        "—"
                      )}
                    </div>
                    {rom.status === "bad_hash" && rom.matchedCrc && (
                      <div className="text-[10px] text-rose-400/90 mt-0.5">
                        File: {rom.matchedCrc.toUpperCase()}
                      </div>
                    )}
                  </td>
                  <td className="py-2.5 pl-4 pr-8 max-w-xs text-zinc-400">
                    {rom.matchedFilePath ? (
                      <div className="flex items-center gap-1.5">
                        <span className="truncate" title={rom.matchedFilePath}>
                          {rom.matchedFilePath}
                        </span>
                        <button
                          onClick={() =>
                            api.revealInExplorer(rom.matchedFilePath!)
                          }
                          title="Reveal in Explorer"
                          className="p-1 rounded hover:bg-zinc-800 text-zinc-500 hover:text-zinc-200 shrink-0 cursor-pointer"
                        >
                          <ExternalLink className="w-3 h-3" />
                        </button>
                      </div>
                    ) : (
                      <span className="text-zinc-600">—</span>
                    )}
                  </td>
                </tr>
              ))}
                {bottomPad > 0 && (
                  <tr style={{ height: bottomPad }} aria-hidden="true">
                    <td colSpan={6} />
                  </tr>
                )}
              </>
            )}
          </tbody>
        </table>

        {rowLimit !== null && roms.length >= rowLimit && (
          <div className="py-4 px-8 border-t border-zinc-800/60 flex items-center justify-center gap-3">
            <button
              onClick={() => setRowLimit((c) => (c ?? 500) + 500)}
              className="px-4 py-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-200 transition-colors cursor-pointer"
            >
              Load 500 more (showing {roms.length.toLocaleString()})
            </button>
            <button
              onClick={() => setRowLimit(null)}
              className="px-4 py-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-400 hover:text-zinc-200 transition-colors cursor-pointer"
            >
              Load all
            </button>
          </div>
        )}
      </div>

      <ContextMenu
        position={ctxMenu ? { x: ctxMenu.x, y: ctxMenu.y } : null}
        onClose={() => setCtxMenu(null)}
        items={
          ctxMenu
            ? ([
                ...(ctxMenu.rom.matchedFilePath
                  ? [
                      {
                        label: "Reveal in Explorer",
                        icon: <ExternalLink className="w-3.5 h-3.5" />,
                        onClick: () =>
                          api.revealInExplorer(ctxMenu.rom.matchedFilePath!),
                      },
                    ]
                  : []),
                {
                  label: "Copy Game Name",
                  icon: <Copy className="w-3.5 h-3.5" />,
                  dividerBefore: Boolean(ctxMenu.rom.matchedFilePath),
                  onClick: () => {
                    navigator.clipboard.writeText(ctxMenu.rom.gameName);
                    onNotify?.("Copied game name to clipboard.");
                  },
                },
                {
                  label: "Copy ROM Filename",
                  icon: <Copy className="w-3.5 h-3.5" />,
                  onClick: () => {
                    navigator.clipboard.writeText(ctxMenu.rom.romName);
                    onNotify?.("Copied ROM filename to clipboard.");
                  },
                },
                ...(ctxMenu.rom.crc
                  ? [
                      {
                        label: "Copy CRC32",
                        icon: <Copy className="w-3.5 h-3.5" />,
                        onClick: () => {
                          navigator.clipboard.writeText(
                            ctxMenu.rom.crc!.toUpperCase()
                          );
                          onNotify?.("Copied CRC32 to clipboard.");
                        },
                      },
                    ]
                  : []),
                ...(ctxMenu.rom.sha1
                  ? [
                      {
                        label: "Copy SHA1",
                        icon: <Copy className="w-3.5 h-3.5" />,
                        onClick: () => {
                          navigator.clipboard.writeText(
                            ctxMenu.rom.sha1!.toUpperCase()
                          );
                          onNotify?.("Copied SHA1 to clipboard.");
                        },
                      },
                    ]
                  : []),
              ] satisfies ContextMenuItem[])
            : []
        }
      />
    </div>
  );
}

function FilterPill({
  active,
  onClick,
  label,
  tone = "zinc",
}: {
  active: boolean;
  onClick: () => void;
  label: string;
  tone?: "zinc" | "emerald" | "amber" | "rose";
}) {
  const activeStyles = {
    zinc: "bg-zinc-100 text-zinc-950",
    emerald: "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40",
    amber: "bg-amber-500/20 text-amber-300 border border-amber-500/40",
    rose: "bg-rose-500/20 text-rose-300 border border-rose-500/40",
  }[tone];

  return (
    <button
      onClick={onClick}
      className={`px-3 py-1 rounded-full text-xs font-medium transition-colors cursor-pointer ${
        active
          ? activeStyles
          : "bg-zinc-900 text-zinc-400 hover:text-zinc-200 border border-zinc-800"
      }`}
    >
      {label}
    </button>
  );
}

export function StatusBadge({ status }: { status: string }) {
  if (status === "have") {
    return (
      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-emerald-500/15 text-emerald-300 border border-emerald-500/25">
        <CheckCircle2 className="w-3 h-3" />
        Have
      </span>
    );
  }
  if (status === "bad_hash") {
    return (
      <span
        title="Matched by filename — file hash does not match the DAT"
        className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-rose-500/15 text-rose-300 border border-rose-500/25"
      >
        <AlertTriangle className="w-3 h-3" />
        Hash Mismatch
      </span>
    );
  }
  return (
    <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-amber-500/15 text-amber-300 border border-amber-500/25">
      <XCircle className="w-3 h-3" />
      Missing
    </span>
  );
}

const CLASS_BADGE_MAP: Record<string, { label: string; style: string }> = {
  prototype: {
    label: "Proto / Beta",
    style: "bg-violet-500/15 text-violet-300 border-violet-500/30",
  },
  hack: {
    label: "Hack / Trans",
    style: "bg-cyan-500/15 text-cyan-300 border-cyan-500/30",
  },
  homebrew: {
    label: "Homebrew / Unl",
    style: "bg-pink-500/15 text-pink-300 border-pink-500/30",
  },
  bios: {
    label: "BIOS",
    style: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  },
  revision: {
    label: "Revision",
    style: "bg-zinc-800 text-zinc-300 border-zinc-700",
  },
  wrong_system: {
    label: "Wrong System",
    style: "bg-orange-500/15 text-orange-300 border-orange-500/30",
  },
  duplicate: {
    label: "Duplicate",
    style: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  },
  disc_compressed: {
    label: "Compressed Disc",
    style: "bg-indigo-500/15 text-indigo-300 border-indigo-500/30",
  },
  unidentified: {
    label: "Unidentified",
    style: "bg-zinc-900 text-zinc-400 border-zinc-800",
  },
};

export function ClassificationBadge({ type }: { type: string }) {
  const meta = CLASS_BADGE_MAP[type];
  if (!meta) return null;
  return (
    <span
      className={`inline-flex items-center px-1.5 py-0.5 rounded text-[10px] font-medium border ${meta.style}`}
    >
      {meta.label}
    </span>
  );
}
