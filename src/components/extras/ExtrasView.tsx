import { useMemo, useState } from "react";
import { Archive, CheckCircle2, Copy, ExternalLink, FolderInput, Search } from "lucide-react";
import {
  EXTRA_FILTER_OPTIONS,
  countExtrasByClassification,
  filterExtras,
} from "../../domain/extras";
import { formatBytes } from "../../domain/formatters";
import { useDebouncedValue } from "../../hooks/useDebouncedValue";
import { useVirtualRows } from "../../hooks/useVirtualRows";
import { useAppContext } from "../../state/context";
import type { ExtraFileView } from "../../types";
import { ClassificationBadge } from "../common/Badges";
import { ContextMenu, type ContextMenuItem } from "../common/ContextMenu";

const PAGE_SIZE = 250;

interface ExtrasViewProps {
  activeCategory: string;
  embedded?: boolean;
}

export function ExtrasView({ activeCategory, embedded = false }: ExtrasViewProps) {
  const {
    extras,
    extrasLoading,
    extrasError,
    isScanning,
    setActiveTab,
    openMoveWrongSystemModal,
    openMoveDuplicatesModal,
    handleRevealInExplorer,
    handleCopyText,
  } = useAppContext();

  const [search, setSearch] = useState("");
  const debouncedSearch = useDebouncedValue(search, 200);
  const filterResetKey = `${activeCategory}|${debouncedSearch}|${extras.length}`;

  const [pagination, setPagination] = useState<{
    resetKey: string;
    count: number;
  }>({ resetKey: "", count: PAGE_SIZE });
  const visibleCount = pagination.resetKey === filterResetKey ? pagination.count : PAGE_SIZE;

  const [ctxMenu, setCtxMenu] = useState<{
    x: number;
    y: number;
    extra: ExtraFileView;
  } | null>(null);

  const counts = useMemo(() => countExtrasByClassification(extras), [extras]);
  const filtered = useMemo(
    () => filterExtras(extras, activeCategory, debouncedSearch),
    [extras, activeCategory, debouncedSearch]
  );

  const visibleRows = filtered.slice(0, visibleCount);
  const { scrollRef, startIdx, endIdx, topPad, bottomPad } = useVirtualRows({
    totalCount: visibleRows.length,
    rowHeight: 50,
    resetKey: filterResetKey,
  });
  const virtualizedRows = visibleRows.slice(startIdx, endIdx);
  const hasFilters = search.trim().length > 0 || activeCategory !== "all";

  const actionControls = (
    <div className="flex flex-wrap items-center gap-2">
      {(counts["wrong_system"] ?? 0) > 0 && (
        <button
          type="button"
          onClick={() => void openMoveWrongSystemModal()}
          disabled={isScanning}
          className="px-3 py-1.5 rounded-lg bg-orange-500/15 hover:bg-orange-500/25 border border-orange-500/30 disabled:opacity-40 text-xs font-medium text-orange-400 flex items-center gap-1.5 transition-colors cursor-pointer"
          title="Move wrong-system ROMs into their matching system folders"
        >
          <FolderInput className="w-3.5 h-3.5" />
          Move Wrong System ({counts["wrong_system"]})
        </button>
      )}
      {(counts["duplicate"] ?? 0) > 0 && (
        <button
          type="button"
          onClick={() => void openMoveDuplicatesModal()}
          disabled={isScanning}
          className="px-3 py-1.5 rounded-lg bg-amber-500/15 hover:bg-amber-500/25 border border-amber-500/30 disabled:opacity-40 text-xs font-medium text-amber-500 flex items-center gap-1.5 transition-colors cursor-pointer"
          title="Move duplicate files into each system's _duplicates folder"
        >
          <Archive className="w-3.5 h-3.5" />
          Move Duplicates ({counts["duplicate"]})
        </button>
      )}
      <div className="relative">
        <Search className="w-3.5 h-3.5 text-ink-muted absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
        <input
          type="text"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder="Search extra files..."
          className="pl-8 pr-3 py-1.5 w-60 rounded-lg bg-surface-card border border-border-subtle text-xs text-ink-primary placeholder:text-ink-muted focus:outline-none focus:border-indigo-500"
        />
      </div>
    </div>
  );

  const categoryChips = (
    <div className="flex flex-wrap items-center gap-1.5">
      {EXTRA_FILTER_OPTIONS.map((f) => {
        const count = f.key === "all" ? extras.length : (counts[f.key] ?? 0);
        if (f.key !== "all" && count === 0) return null;
        const active = activeCategory === f.key;
        return (
          <button
            key={f.key}
            type="button"
            onClick={() => setActiveTab({ kind: "extras", category: f.key })}
            className={`px-3 py-1 rounded-full text-xs font-medium transition-colors cursor-pointer border ${
              active
                ? "bg-indigo-500/15 text-indigo-400 border-indigo-500/35"
                : "bg-surface-card text-ink-secondary hover:text-ink-primary hover:bg-surface-hover border-border-subtle"
            }`}
          >
            {f.label} ({count.toLocaleString()})
          </button>
        );
      })}
    </div>
  );

  return (
    <div className="h-full flex flex-col">
      {embedded ? (
        <div className="px-6 py-3 border-b border-border-subtle bg-surface-base/60 flex flex-wrap items-center justify-between gap-3 shrink-0">
          {categoryChips}
          {actionControls}
        </div>
      ) : (
        <div className="px-6 lg:px-8 py-5 border-b border-border-subtle bg-surface-elevated/60 space-y-4 shrink-0">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div>
              <h2 className="text-xl font-semibold tracking-tight text-ink-primary">
                Extra / Unmatched Files
              </h2>
              <p className="text-xs text-ink-secondary mt-0.5">
                Automatically classified by cross-system hash lookup, duplicate detection, and
                filename heuristics
              </p>
            </div>
            {actionControls}
          </div>
          {categoryChips}
        </div>
      )}

      <div ref={scrollRef} className="flex-1 overflow-auto">
        <table className="w-full text-left border-collapse">
          <thead className="sticky top-0 bg-surface-base/95 backdrop-blur border-b border-border-subtle text-[11px] font-semibold uppercase tracking-wider text-ink-muted z-10">
            <tr>
              <th className="py-2.5 pl-6 pr-4 w-48">Console Folder</th>
              <th className="py-2.5 px-4">File</th>
              <th className="py-2.5 px-4">Identified As</th>
              <th className="py-2.5 px-4 w-24 text-right">Size</th>
              <th className="py-2.5 px-4 w-28">CRC32</th>
              <th className="py-2.5 pl-4 pr-6 w-20 text-right">Action</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border-subtle text-xs">
            {extrasError ? (
              <tr>
                <td colSpan={6} className="py-12 text-center text-rose-500">
                  Failed to load extra files: {extrasError}
                </td>
              </tr>
            ) : extrasLoading && extras.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-12 text-center text-ink-muted">
                  Classifying unmatched files...
                </td>
              </tr>
            ) : filtered.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-14 px-8 text-center">
                  {hasFilters ? (
                    <div className="inline-flex flex-col items-center gap-2.5">
                      <Search className="w-6 h-6 text-ink-muted" />
                      <p className="text-xs text-ink-secondary">
                        No extra files match the current filter.
                      </p>
                      <button
                        type="button"
                        onClick={() => {
                          setSearch("");
                          setActiveTab({ kind: "extras", category: "all" });
                        }}
                        className="px-3 py-1.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary transition-colors cursor-pointer"
                      >
                        Clear Filters
                      </button>
                    </div>
                  ) : (
                    <div className="inline-flex flex-col items-center gap-2">
                      <CheckCircle2 className="w-7 h-7 text-emerald-500" />
                      <p className="text-sm font-medium text-ink-primary">No Extra Files</p>
                      <p className="text-xs text-ink-muted">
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
                    className="hover:bg-surface-hover/60 transition-colors"
                  >
                    <td className="py-2.5 pl-6 pr-4 text-ink-secondary truncate max-w-[190px]">
                      {ex.systemName}
                    </td>
                    <td className="py-2.5 px-4 font-medium text-ink-primary">
                      <div>{ex.fileName}</div>
                      {ex.archiveMember && (
                        <div className="text-[11px] text-ink-muted">Member: {ex.archiveMember}</div>
                      )}
                    </td>
                    <td className="py-2.5 px-4 space-y-1">
                      <ClassificationBadge type={ex.classification} />
                      {ex.classification === "wrong_system" && ex.matchedSystemName && (
                        <div className="text-[11px] text-orange-400">
                          {ex.matchedSystemName} → {ex.matchedGameName}
                        </div>
                      )}
                      {ex.classification === "duplicate" && ex.matchedGameName && (
                        <div className="text-[11px] text-amber-500">
                          Duplicate of: {ex.matchedGameName}
                        </div>
                      )}
                    </td>
                    <td className="py-2.5 px-4 text-right tabular-nums text-ink-secondary">
                      {formatBytes(ex.fileSize)}
                    </td>
                    <td className="py-2.5 px-4 font-mono text-[11px] text-ink-secondary">
                      {ex.crc ? ex.crc.toUpperCase() : "—"}
                    </td>
                    <td className="py-2.5 pl-4 pr-6 text-right">
                      <button
                        type="button"
                        onClick={() => void handleRevealInExplorer(ex.filePath)}
                        title="Reveal in Windows Explorer"
                        className="inline-flex items-center gap-1 px-2 py-1 rounded bg-surface-card hover:bg-surface-hover border border-border-subtle text-[11px] text-ink-secondary hover:text-ink-primary cursor-pointer"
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
          <div className="py-4 px-6 border-t border-border-subtle flex items-center justify-center">
            <button
              type="button"
              onClick={() =>
                setPagination({
                  resetKey: filterResetKey,
                  count: visibleCount + PAGE_SIZE,
                })
              }
              className="px-4 py-2 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary transition-colors cursor-pointer"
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
                  onClick: () => void handleRevealInExplorer(ctxMenu.extra.filePath),
                },
                {
                  label: "Copy Filename",
                  icon: <Copy className="w-3.5 h-3.5" />,
                  dividerBefore: true,
                  onClick: () => void handleCopyText(ctxMenu.extra.fileName, "filename"),
                },
                {
                  label: "Copy Full Path",
                  icon: <Copy className="w-3.5 h-3.5" />,
                  onClick: () => void handleCopyText(ctxMenu.extra.filePath, "file path"),
                },
                ...(ctxMenu.extra.crc
                  ? [
                      {
                        label: "Copy CRC32",
                        icon: <Copy className="w-3.5 h-3.5" />,
                        onClick: () =>
                          void handleCopyText(ctxMenu.extra.crc!.toUpperCase(), "CRC32"),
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
