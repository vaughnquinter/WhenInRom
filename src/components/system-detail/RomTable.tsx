import { useEffect, useRef, useState } from "react";
import { Check, CheckCircle2, Copy, ExternalLink, FolderOpen, Search } from "lucide-react";
import { formatBytes } from "../../domain/formatters";
import { useVirtualRows } from "../../hooks/useVirtualRows";
import type { RomEntryView, SystemSummary } from "../../types";
import { ClassificationBadge, StatusBadge } from "../common/Badges";

interface RomTableProps {
  system: SystemSummary;
  roms: RomEntryView[];
  loading: boolean;
  resetKey: string;
  statusFilter: string;
  hasNonStatusFilters: boolean;
  hasAnyFilters: boolean;
  rowLimit: number | null;
  onLoadMore: () => void;
  onLoadAll: () => void;
  onClearFilters: () => void;
  onLinkFolder: () => void;
  onRevealPath: (path: string) => void;
  onCopyText: (text: string, label?: string) => void;
  onRowContextMenu: (x: number, y: number, rom: RomEntryView) => void;
}

export function RomTable({
  system,
  roms,
  loading,
  resetKey,
  statusFilter,
  hasNonStatusFilters,
  hasAnyFilters,
  rowLimit,
  onLoadMore,
  onLoadAll,
  onClearFilters,
  onLinkFolder,
  onRevealPath,
  onCopyText,
  onRowContextMenu,
}: RomTableProps) {
  const [copiedId, setCopiedId] = useState<number | null>(null);
  const copyTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  const { scrollRef, startIdx, endIdx, topPad, bottomPad } = useVirtualRows({
    totalCount: roms.length,
    rowHeight: 52,
    resetKey,
  });
  const visibleRoms = roms.slice(startIdx, endIdx);

  const handleCopyCrc = (id: number, crc: string) => {
    onCopyText(crc);
    setCopiedId(id);
    if (copyTimerRef.current !== null) {
      window.clearTimeout(copyTimerRef.current);
    }
    copyTimerRef.current = window.setTimeout(() => {
      copyTimerRef.current = null;
      setCopiedId(null);
    }, 1500);
  };

  return (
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
                    <p className="text-sm font-medium text-zinc-200">0 Hash Mismatches</p>
                    <p className="text-xs text-zinc-500">
                      All matched ROMs in {system.name} pass hash verification.
                    </p>
                  </div>
                ) : statusFilter === "missing" && !hasNonStatusFilters && system.haveCount > 0 ? (
                  <div className="inline-flex flex-col items-center gap-2">
                    <CheckCircle2 className="w-7 h-7 text-amber-400" />
                    <p className="text-sm font-medium text-zinc-200">Nothing Missing!</p>
                    <p className="text-xs text-zinc-500">100% of {system.name} is verified.</p>
                  </div>
                ) : !system.romFolder && statusFilter === "have" && !hasNonStatusFilters ? (
                  <div className="inline-flex flex-col items-center gap-3">
                    <FolderOpen className="w-7 h-7 text-zinc-500" />
                    <div className="space-y-1">
                      <p className="text-sm font-medium text-zinc-200">No ROM folder linked yet</p>
                      <p className="text-xs text-zinc-500">
                        Link a folder and scan to verify your {system.name} ROMs.
                      </p>
                    </div>
                    <button
                      onClick={onLinkFolder}
                      className="px-3.5 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium transition-colors cursor-pointer"
                    >
                      Link ROM Folder
                    </button>
                  </div>
                ) : (
                  <div className="inline-flex flex-col items-center gap-2.5">
                    <Search className="w-6 h-6 text-zinc-600" />
                    <p className="text-xs text-zinc-400">No ROMs match the current filters.</p>
                    {hasAnyFilters && (
                      <button
                        onClick={onClearFilters}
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
                    onRowContextMenu(e.clientX, e.clientY, rom);
                  }}
                  className="hover:bg-zinc-900/50 transition-colors"
                >
                  <td className="py-2.5 pl-8 pr-4">
                    <StatusBadge status={rom.status} />
                  </td>
                  <td className="py-2.5 px-4">
                    <div className="flex items-center gap-2 flex-wrap">
                      <span className="font-medium text-zinc-100">{rom.gameName}</span>
                      {rom.classification !== "retail" && (
                        <ClassificationBadge type={rom.classification} />
                      )}
                    </div>
                    {rom.romName !== rom.gameName && (
                      <div className="text-[11px] text-zinc-500">{rom.romName}</div>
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
                          onClick={() => handleCopyCrc(rom.id, rom.crc!)}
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
                          onClick={() => onRevealPath(rom.matchedFilePath!)}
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
            onClick={onLoadMore}
            className="px-4 py-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-200 transition-colors cursor-pointer"
          >
            Load 500 more (showing {roms.length.toLocaleString()})
          </button>
          <button
            onClick={onLoadAll}
            className="px-4 py-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-400 hover:text-zinc-200 transition-colors cursor-pointer"
          >
            Load all
          </button>
        </div>
      )}
    </div>
  );
}
