import { ArrowDown, ArrowUp, CheckCircle2, Cpu, FolderOpen, Search, Trophy } from "lucide-react";
import { formatBytes } from "../../domain/formatters";
import { useVirtualRows } from "../../hooks/useVirtualRows";
import type { GameEntryView, SystemSummary } from "../../types";
import { ClassificationBadge, StatusBadge } from "../common/Badges";

export type GameSortColumn = "name" | "region" | "status" | "format" | "size" | "ra" | "port";

interface RomTableProps {
  system: SystemSummary;
  games: GameEntryView[];
  loading: boolean;
  loadingMore: boolean;
  hasMore: boolean;
  resetKey: string;
  statusFilter: string;
  raFilter: string;
  portFilter: string;
  hasNonStatusFilters: boolean;
  hasAnyFilters: boolean;
  sortBy: GameSortColumn;
  sortDir: "asc" | "desc";
  selectedIds: Set<number>;
  allSelected: boolean;
  onSort: (col: GameSortColumn) => void;
  onToggleSelect: (gameId: number, shiftKey: boolean) => void;
  onToggleSelectAll: () => void;
  onInspect: (gameId: number) => void;
  onLoadMore: () => void;
  onClearFilters: () => void;
  onLinkFolder: () => void;
}

export function RomTable({
  system,
  games,
  loading,
  loadingMore,
  hasMore,
  resetKey,
  statusFilter,
  raFilter,
  portFilter,
  hasNonStatusFilters,
  hasAnyFilters,
  sortBy,
  sortDir,
  selectedIds,
  allSelected,
  onSort,
  onToggleSelect,
  onToggleSelectAll,
  onInspect,
  onLoadMore,
  onClearFilters,
  onLinkFolder,
}: RomTableProps) {
  const { scrollRef, startIdx, endIdx, topPad, bottomPad } = useVirtualRows({
    totalCount: games.length,
    rowHeight: 46,
    resetKey,
  });
  const visibleGames = games.slice(startIdx, endIdx);

  const showRaCol = raFilter !== "all" || games.some((g) => Boolean(g.raGameId));
  const showPortCol = portFilter !== "all" || games.some((g) => Boolean(g.pcPortStatus));
  const colSpan = 6 + (showRaCol ? 1 : 0) + (showPortCol ? 1 : 0);

  const handleScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    if (hasMore && !loadingMore && el.scrollTop + el.clientHeight >= el.scrollHeight - 400) {
      onLoadMore();
    }
  };

  const renderSortHeader = (col: GameSortColumn, label: string, alignRight = false) => {
    const active = sortBy === col;
    return (
      <button
        type="button"
        onClick={() => onSort(col)}
        className={`inline-flex items-center gap-1 hover:text-ink-primary transition-colors cursor-pointer ${
          alignRight ? "justify-end w-full" : ""
        } ${active ? "text-ink-primary" : ""}`}
      >
        <span>{label}</span>
        {active &&
          (sortDir === "asc" ? (
            <ArrowUp className="w-3 h-3 text-indigo-400" />
          ) : (
            <ArrowDown className="w-3 h-3 text-indigo-400" />
          ))}
      </button>
    );
  };

  return (
    <div ref={scrollRef} onScroll={handleScroll} className="flex-1 overflow-auto">
      <table className="w-full text-left border-collapse">
        <thead className="sticky top-0 bg-surface-base/95 backdrop-blur border-b border-border-subtle text-[11px] font-semibold uppercase tracking-wider text-ink-muted z-10">
          <tr>
            <th className="py-2.5 pl-6 pr-2 w-10">
              <input
                type="checkbox"
                checked={allSelected && games.length > 0}
                onChange={onToggleSelectAll}
                aria-label="Select all loaded games"
                className="rounded border-border-strong accent-indigo-600 cursor-pointer"
              />
            </th>
            <th className="py-2.5 px-3 w-28">{renderSortHeader("status", "Status")}</th>
            <th className="py-2.5 px-3">{renderSortHeader("name", "Game Title")}</th>
            <th className="py-2.5 px-3 w-28">{renderSortHeader("region", "Region")}</th>
            <th className="py-2.5 px-3 w-20">{renderSortHeader("format", "Format")}</th>
            <th
              className={`py-2.5 px-3 ${!showRaCol && !showPortCol ? "pr-6" : ""} w-24 text-right`}
            >
              {renderSortHeader("size", "Size", true)}
            </th>
            {showRaCol && (
              <th className="py-2.5 px-3 w-16 text-center">{renderSortHeader("ra", "RA")}</th>
            )}
            {showPortCol && (
              <th className="py-2.5 pl-3 pr-6 w-16 text-center">
                {renderSortHeader("port", "Port")}
              </th>
            )}
          </tr>
        </thead>
        <tbody className="divide-y divide-border-subtle text-xs">
          {loading && games.length === 0 ? (
            <tr>
              <td colSpan={colSpan} className="py-12 text-center text-ink-muted">
                Loading game catalog...
              </td>
            </tr>
          ) : games.length === 0 ? (
            <tr>
              <td colSpan={colSpan} className="py-14 px-8 text-center">
                {statusFilter === "bad_hash" && !hasNonStatusFilters ? (
                  <div className="inline-flex flex-col items-center gap-2">
                    <CheckCircle2 className="w-7 h-7 text-emerald-500" />
                    <p className="text-sm font-medium text-ink-primary">
                      0 Mismatches or Unverified
                    </p>
                    <p className="text-xs text-ink-muted">
                      All matched games in {system.name} pass verification.
                    </p>
                  </div>
                ) : statusFilter === "missing" && !hasNonStatusFilters && system.haveCount > 0 ? (
                  <div className="inline-flex flex-col items-center gap-2">
                    <CheckCircle2 className="w-7 h-7 text-amber-500" />
                    <p className="text-sm font-medium text-ink-primary">Nothing Missing!</p>
                    <p className="text-xs text-ink-muted">100% of {system.name} is owned.</p>
                  </div>
                ) : !system.romFolder && statusFilter === "have" && !hasNonStatusFilters ? (
                  <div className="inline-flex flex-col items-center gap-3">
                    <FolderOpen className="w-7 h-7 text-ink-muted" />
                    <div className="space-y-1">
                      <p className="text-sm font-medium text-ink-primary">
                        No ROM folder linked yet
                      </p>
                      <p className="text-xs text-ink-muted">
                        Link a folder and scan to verify your {system.name} collection.
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={onLinkFolder}
                      className="px-3.5 py-1.5 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium cursor-pointer"
                    >
                      Link ROM Folder
                    </button>
                  </div>
                ) : (
                  <div className="inline-flex flex-col items-center gap-2.5">
                    <Search className="w-6 h-6 text-ink-muted" />
                    <p className="text-xs text-ink-secondary">
                      No games match the current filters.
                    </p>
                    {hasAnyFilters && (
                      <button
                        type="button"
                        onClick={onClearFilters}
                        className="px-3 py-1.5 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary cursor-pointer"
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
                  <td colSpan={colSpan} />
                </tr>
              )}
              {visibleGames.map((game) => {
                const selected = selectedIds.has(game.id);
                const badgeStatus: "have" | "missing" | "bad_hash" =
                  game.status === "have"
                    ? "have"
                    : game.status === "bad_hash"
                      ? "bad_hash"
                      : "missing";

                return (
                  <tr
                    key={game.id}
                    onClick={() => onInspect(game.id)}
                    style={{ height: "var(--row-height)" }}
                    className={`cursor-pointer transition-colors ${
                      selected ? "bg-indigo-500/10" : "hover:bg-surface-hover/60"
                    }`}
                  >
                    <td
                      className="py-2 pl-6 pr-2"
                      onClick={(e) => {
                        e.stopPropagation();
                        onToggleSelect(game.id, e.shiftKey);
                      }}
                    >
                      <input
                        type="checkbox"
                        checked={selected}
                        onChange={() => {}}
                        aria-label={`Select ${game.name}`}
                        className="rounded border-border-strong accent-indigo-600 cursor-pointer"
                      />
                    </td>
                    <td className="py-2 px-3">
                      {game.status === "partial" ? (
                        <span className="inline-flex items-center px-2 py-0.5 rounded-full text-[10px] font-semibold bg-sky-500/15 text-sky-400 border border-sky-500/30 tabular-nums">
                          {game.matchedRomCount}/{game.romCount}
                        </span>
                      ) : (
                        <StatusBadge
                          status={badgeStatus}
                          mismatchReason={game.primaryMismatchReason}
                          matchMethod={game.primaryMatchMethod}
                        />
                      )}
                    </td>
                    <td className="py-2 px-3">
                      <div className="flex items-center gap-2 min-w-0">
                        <span className="font-medium text-ink-primary truncate">{game.name}</span>
                        {game.classification !== "retail" && (
                          <ClassificationBadge type={game.classification} />
                        )}
                        {game.romCount > 1 && game.status !== "partial" && (
                          <span className="text-[10px] font-mono text-ink-muted shrink-0">
                            {game.romCount}t
                          </span>
                        )}
                      </div>
                    </td>
                    <td className="py-2 px-3">
                      <span className="px-2 py-0.5 rounded bg-surface-card border border-border-subtle text-[10px] text-ink-secondary truncate inline-block max-w-[100px]">
                        {game.region}
                      </span>
                    </td>
                    <td className="py-2 px-3">
                      {game.primaryFormat ? (
                        <span className="px-1.5 py-0.5 rounded bg-surface-hover text-[10px] font-mono uppercase text-ink-secondary">
                          {game.primaryFormat}
                        </span>
                      ) : (
                        <span className="text-ink-muted">—</span>
                      )}
                    </td>
                    <td
                      className={`py-2 px-3 ${!showRaCol && !showPortCol ? "pr-6" : ""} text-right tabular-nums text-ink-secondary`}
                    >
                      {formatBytes(game.totalSize)}
                    </td>
                    {showRaCol && (
                      <td className="py-2 px-3 text-center">
                        {game.raGameId ? (
                          <span
                            title={
                              game.raStatus === "wrong_revision"
                                ? `RA available (${game.raAchievementCount ?? 0} ach) — wrong revision`
                                : `${game.raAchievementCount ?? 0} RetroAchievements`
                            }
                            className="inline-flex items-center gap-0.5 tabular-nums text-[10px]"
                          >
                            <Trophy
                              className={`w-3.5 h-3.5 ${
                                game.raStatus === "wrong_revision"
                                  ? "text-amber-500/50"
                                  : "text-amber-500"
                              }`}
                            />
                            {game.raAchievementCount ? (
                              <span className="text-ink-muted">{game.raAchievementCount}</span>
                            ) : null}
                          </span>
                        ) : (
                          <span className="text-ink-muted">—</span>
                        )}
                      </td>
                    )}
                    {showPortCol && (
                      <td className="py-2 pl-3 pr-6 text-center">
                        {game.pcPortStatus ? (
                          <span title={`Native PC Port: ${game.pcPortStatus.replace(/_/g, " ")}`}>
                            <Cpu
                              className={`w-3.5 h-3.5 inline ${
                                game.pcPortStatus === "installed_ready"
                                  ? "text-emerald-400"
                                  : game.pcPortStatus === "rom_verified_ready"
                                    ? "text-indigo-400"
                                    : game.pcPortStatus === "wrong_revision"
                                      ? "text-amber-400"
                                      : "text-ink-muted"
                              }`}
                            />
                          </span>
                        ) : (
                          <span className="text-ink-muted">—</span>
                        )}
                      </td>
                    )}
                  </tr>
                );
              })}
              {bottomPad > 0 && (
                <tr style={{ height: bottomPad }} aria-hidden="true">
                  <td colSpan={colSpan} />
                </tr>
              )}
            </>
          )}
        </tbody>
      </table>

      {loadingMore && (
        <div className="py-4 text-center text-xs text-ink-muted">Loading more games...</div>
      )}
    </div>
  );
}
