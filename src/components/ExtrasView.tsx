import { useEffect, useState } from "react";
import { Search, ExternalLink, FolderInput, Archive, Copy, CheckCircle2 } from "lucide-react";
import { api, formatBytes } from "../api";
import type { ExtraFileView } from "../types";
import { ClassificationBadge } from "./SystemDetail";
import { ContextMenu, type ContextMenuItem } from "./ContextMenu";
import { useVirtualRows } from "../hooks/useVirtualRows";

const EXTRA_FILTERS = [
  { key: "all", label: "All" },
  { key: "wrong_system", label: "Wrong System" },
  { key: "duplicate", label: "Duplicates" },
  { key: "hack", label: "Hacks & Trans" },
  { key: "disc_compressed", label: "Compressed Discs" },
  { key: "homebrew", label: "Homebrew" },
  { key: "bios", label: "BIOS" },
  { key: "prototype", label: "Prototypes" },
  { key: "unidentified", label: "Unidentified" },
];

const PAGE_SIZE = 250;

interface ExtrasViewProps {
  extras: ExtraFileView[];
  loading: boolean;
  error: string | null;
  activeCategory: string;
  isScanning?: boolean;
  onSelectCategory: (category: string) => void;
  onMoveWrongSystem: () => void;
  onMoveDuplicates: () => void;
  onNotify?: (message: string) => void;
}

export function ExtrasView({
  extras,
  loading,
  error,
  activeCategory,
  isScanning = false,
  onSelectCategory,
  onMoveWrongSystem,
  onMoveDuplicates,
  onNotify,
}: ExtrasViewProps) {
  const [search, setSearch] = useState("");
  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);
  const [ctxMenu, setCtxMenu] = useState<{
    x: number;
    y: number;
    extra: ExtraFileView;
  } | null>(null);

  useEffect(() => {
    setVisibleCount(PAGE_SIZE);
  }, [activeCategory, search, extras]);

  const counts = extras.reduce<Record<string, number>>((acc, ex) => {
    acc[ex.classification] = (acc[ex.classification] ?? 0) + 1;
    return acc;
  }, {});

  const filtered = extras.filter((ex) => {
    if (activeCategory !== "all" && ex.classification !== activeCategory) {
      return false;
    }
    if (search.trim()) {
      const q = search.toLowerCase();
      return (
        ex.fileName.toLowerCase().includes(q) ||
        ex.systemName.toLowerCase().includes(q) ||
        (ex.matchedGameName ?? "").toLowerCase().includes(q) ||
        (ex.matchedSystemName ?? "").toLowerCase().includes(q)
      );
    }
    return true;
  });

  const visibleRows = filtered.slice(0, visibleCount);
  const { scrollRef, startIdx, endIdx, topPad, bottomPad } = useVirtualRows({
    totalCount: visibleRows.length,
    rowHeight: 50,
  });
  const virtualizedRows = visibleRows.slice(startIdx, endIdx);
  const hasFilters = search.trim().length > 0 || activeCategory !== "all";

  return (
    <div className="h-full flex flex-col">
      <div className="px-8 py-6 border-b border-zinc-800/80 bg-zinc-950/60 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h2 className="text-xl font-semibold tracking-tight text-zinc-100">
              Extra / Unmatched Files
            </h2>
            <p className="text-xs text-zinc-400 mt-0.5">
              Automatically classified by cross-system hash lookup, duplicate
              detection, and filename heuristics
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {(counts["wrong_system"] ?? 0) > 0 && (
              <button
                onClick={onMoveWrongSystem}
                disabled={isScanning}
                className="px-3 py-1.5 rounded-lg bg-orange-500/15 hover:bg-orange-500/25 border border-orange-500/30 disabled:opacity-40 text-xs font-medium text-orange-300 flex items-center gap-1.5 transition-colors cursor-pointer"
                title="Move wrong-system ROMs into their matching system folders"
              >
                <FolderInput className="w-3.5 h-3.5" />
                Move Wrong System ({counts["wrong_system"]})
              </button>
            )}
            {(counts["duplicate"] ?? 0) > 0 && (
              <button
                onClick={onMoveDuplicates}
                disabled={isScanning}
                className="px-3 py-1.5 rounded-lg bg-amber-500/15 hover:bg-amber-500/25 border border-amber-500/30 disabled:opacity-40 text-xs font-medium text-amber-300 flex items-center gap-1.5 transition-colors cursor-pointer"
                title="Move duplicate files into each system's _duplicates folder"
              >
                <Archive className="w-3.5 h-3.5" />
                Move Duplicates ({counts["duplicate"]})
              </button>
            )}
            <div className="relative">
              <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search extra files..."
                className="pl-8 pr-3 py-1.5 w-64 rounded-lg bg-zinc-900 border border-zinc-800 text-xs text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-indigo-500"
              />
            </div>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {EXTRA_FILTERS.map((f) => {
            const count =
              f.key === "all" ? extras.length : (counts[f.key] ?? 0);
            if (f.key !== "all" && count === 0) return null;
            const active = activeCategory === f.key;
            return (
              <button
                key={f.key}
                onClick={() => onSelectCategory(f.key)}
                className={`px-3 py-1 rounded-full text-xs font-medium transition-colors cursor-pointer ${
                  active
                    ? "bg-zinc-100 text-zinc-950"
                    : "bg-zinc-900 text-zinc-400 hover:text-zinc-200 border border-zinc-800"
                }`}
              >
                {f.label} ({count.toLocaleString()})
              </button>
            );
          })}
        </div>
      </div>

      <div ref={scrollRef} className="flex-1 overflow-auto">
        <table className="w-full text-left border-collapse">
          <thead className="sticky top-0 bg-zinc-950/95 backdrop-blur border-b border-zinc-800 text-[11px] font-semibold uppercase tracking-wider text-zinc-500 z-10">
            <tr>
              <th className="py-3 pl-8 pr-4 w-48">System Folder</th>
              <th className="py-3 px-4">File</th>
              <th className="py-3 px-4">Identified As</th>
              <th className="py-3 px-4 w-24 text-right">Size</th>
              <th className="py-3 px-4 w-28">CRC32</th>
              <th className="py-3 pl-4 pr-8 w-20 text-right">Action</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-zinc-800/50 text-xs">
            {error ? (
              <tr>
                <td colSpan={6} className="py-12 text-center text-rose-400">
                  Failed to load extra files: {error}
                </td>
              </tr>
            ) : loading && extras.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-12 text-center text-zinc-500">
                  Classifying unmatched files...
                </td>
              </tr>
            ) : filtered.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-14 px-8 text-center">
                  {hasFilters ? (
                    <div className="inline-flex flex-col items-center gap-2.5">
                      <Search className="w-6 h-6 text-zinc-600" />
                      <p className="text-xs text-zinc-400">
                        No extra files match the current filter.
                      </p>
                      <button
                        onClick={() => {
                          setSearch("");
                          onSelectCategory("all");
                        }}
                        className="px-3 py-1.5 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-300 transition-colors cursor-pointer"
                      >
                        Clear Filters
                      </button>
                    </div>
                  ) : (
                    <div className="inline-flex flex-col items-center gap-2">
                      <CheckCircle2 className="w-7 h-7 text-emerald-400" />
                      <p className="text-sm font-medium text-zinc-200">
                        No Extra Files
                      </p>
                      <p className="text-xs text-zinc-500">
                        Your scanned folders have no unmatched or duplicate files.
                      </p>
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
                {virtualizedRows.map((ex) => (
                <tr
                  key={ex.id}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    setCtxMenu({ x: e.clientX, y: e.clientY, extra: ex });
                  }}
                  className="hover:bg-zinc-900/50 transition-colors"
                >
                  <td className="py-2.5 pl-8 pr-4 text-zinc-400 truncate max-w-[190px]">
                    {ex.systemName}
                  </td>
                  <td className="py-2.5 px-4 font-medium text-zinc-100">
                    <div>{ex.fileName}</div>
                    {ex.archiveMember && (
                      <div className="text-[11px] text-zinc-500">
                        Member: {ex.archiveMember}
                      </div>
                    )}
                  </td>
                  <td className="py-2.5 px-4 space-y-1">
                    <ClassificationBadge type={ex.classification} />
                    {ex.classification === "wrong_system" &&
                      ex.matchedSystemName && (
                        <div className="text-[11px] text-orange-300/90">
                          {ex.matchedSystemName} → {ex.matchedGameName}
                        </div>
                      )}
                    {ex.classification === "duplicate" && ex.matchedGameName && (
                      <div className="text-[11px] text-amber-300/90">
                        Duplicate of: {ex.matchedGameName}
                      </div>
                    )}
                  </td>
                  <td className="py-2.5 px-4 text-right tabular-nums text-zinc-400">
                    {formatBytes(ex.fileSize)}
                  </td>
                  <td className="py-2.5 px-4 font-mono text-[11px] text-zinc-400">
                    {ex.crc ? ex.crc.toUpperCase() : "—"}
                  </td>
                  <td className="py-2.5 pl-4 pr-8 text-right">
                    <button
                      onClick={() => api.revealInExplorer(ex.filePath)}
                      title="Reveal in Windows Explorer"
                      className="inline-flex items-center gap-1 px-2 py-1 rounded bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-[11px] text-zinc-300 cursor-pointer"
                    >
                      <ExternalLink className="w-3 h-3" />
                      Open
                    </button>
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

        {filtered.length > visibleCount && (
          <div className="py-4 px-8 border-t border-zinc-800/60 flex items-center justify-center">
            <button
              onClick={() => setVisibleCount((c) => c + PAGE_SIZE)}
              className="px-4 py-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-200 transition-colors cursor-pointer"
            >
              Show more (showing {visibleRows.length.toLocaleString()} of{" "}
              {filtered.length.toLocaleString()})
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
                {
                  label: "Reveal in Explorer",
                  icon: <ExternalLink className="w-3.5 h-3.5" />,
                  onClick: () => api.revealInExplorer(ctxMenu.extra.filePath),
                },
                {
                  label: "Copy Filename",
                  icon: <Copy className="w-3.5 h-3.5" />,
                  dividerBefore: true,
                  onClick: () => {
                    navigator.clipboard.writeText(ctxMenu.extra.fileName);
                    onNotify?.("Copied filename to clipboard.");
                  },
                },
                {
                  label: "Copy Full Path",
                  icon: <Copy className="w-3.5 h-3.5" />,
                  onClick: () => {
                    navigator.clipboard.writeText(ctxMenu.extra.filePath);
                    onNotify?.("Copied file path to clipboard.");
                  },
                },
                ...(ctxMenu.extra.crc
                  ? [
                      {
                        label: "Copy CRC32",
                        icon: <Copy className="w-3.5 h-3.5" />,
                        onClick: () => {
                          navigator.clipboard.writeText(
                            ctxMenu.extra.crc!.toUpperCase()
                          );
                          onNotify?.("Copied CRC32 to clipboard.");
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
