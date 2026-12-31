import { useState } from "react";
import { Check, CheckCircle2, Cpu, FolderOpen, Heart, Play, Search, Trophy } from "lucide-react";
import { parseAppError, tauriApi, toAssetUrl } from "../../api/tauri";
import { formatBytes, formatDuration } from "../../domain/formatters";
import { describeMismatchTooltip, isUnverifiedReason } from "../../domain/mismatch";
import { getSystemVisual } from "../../domain/systemVisuals";
import { useAppContext } from "../../state/context";
import type { GameEntryView, SystemSummary } from "../../types";
import { ConsoleIcon } from "../common/ConsoleIcon";

interface CoverGridProps {
  system: SystemSummary;
  games: GameEntryView[];
  loading: boolean;
  selectedIds: Set<number>;
  hasMore: boolean;
  loadingMore: boolean;
  statusFilter: string;
  hasNonStatusFilters: boolean;
  hasAnyFilters: boolean;
  onLoadMore: () => void;
  onInspect: (gameId: number) => void;
  onToggleSelect: (gameId: number, shiftKey: boolean) => void;
  onClearFilters: () => void;
  onLinkFolder: () => void;
}

export function CoverGrid({
  system,
  games,
  loading,
  selectedIds,
  hasMore,
  loadingMore,
  statusFilter,
  hasNonStatusFilters,
  hasAnyFilters,
  onLoadMore,
  onInspect,
  onToggleSelect,
  onClearFilters,
  onLinkFolder,
}: CoverGridProps) {
  const visual = getSystemVisual(system.name, system.catalogId);
  const { pushToast, refreshCollection } = useAppContext();
  const [brokenImages, setBrokenImages] = useState<Set<number>>(new Set());

  const handleScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    if (hasMore && !loadingMore && el.scrollTop + el.clientHeight >= el.scrollHeight - 400) {
      onLoadMore();
    }
  };

  if (loading && games.length === 0) {
    return (
      <div className="flex-1 flex items-center justify-center p-12 text-xs text-ink-muted">
        Loading game catalog...
      </div>
    );
  }

  if (games.length === 0) {
    return (
      <div className="flex-1 flex items-center justify-center p-12 text-center">
        {statusFilter === "bad_hash" && !hasNonStatusFilters ? (
          <div className="inline-flex flex-col items-center gap-2">
            <CheckCircle2 className="w-7 h-7 text-emerald-500" />
            <p className="text-sm font-medium text-ink-primary">0 Mismatches or Unverified</p>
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
              <p className="text-sm font-medium text-ink-primary">No ROM folder linked yet</p>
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
            <p className="text-xs text-ink-secondary">No games match the current filters.</p>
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
      </div>
    );
  }

  return (
    <div onScroll={handleScroll} className="flex-1 overflow-y-auto p-6">
      <div className="grid grid-cols-[repeat(auto-fill,minmax(170px,1fr))] gap-4">
        {games.map((game) => {
          const selected = selectedIds.has(game.id);
          const hasCover = Boolean(game.boxartPath) && !brokenImages.has(game.id);
          const statusDot =
            game.status === "have"
              ? "bg-emerald-500"
              : game.status === "partial"
                ? "bg-sky-500"
                : game.status === "bad_hash"
                  ? isUnverifiedReason(game.primaryMismatchReason)
                    ? "bg-indigo-400"
                    : "bg-rose-500"
                  : "bg-zinc-500/60";

          return (
            <div
              key={game.id}
              onClick={() => onInspect(game.id)}
              className={`group relative rounded-xl border bg-surface-card overflow-hidden transition-all cursor-pointer flex flex-col hover:-translate-y-0.5 hover:shadow-xl ${
                selected
                  ? "border-indigo-500 ring-1 ring-indigo-500/50"
                  : "border-border-subtle hover:border-border-strong"
              }`}
            >
              <div
                className="relative aspect-[3/4] flex flex-col items-center justify-center p-4 text-center overflow-hidden"
                style={{
                  background: `radial-gradient(circle at 50% 35%, ${visual.accentHex}26, transparent 72%), var(--color-surface-elevated)`,
                }}
              >
                <div
                  className="absolute top-0 left-0 right-0 h-[2px] opacity-80"
                  style={{ backgroundColor: visual.accentHex }}
                />

                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onToggleSelect(game.id, e.shiftKey);
                  }}
                  aria-label={`Select ${game.name}`}
                  className={`absolute top-2 left-2 w-5 h-5 rounded-md border flex items-center justify-center transition-opacity cursor-pointer z-20 ${
                    selected
                      ? "bg-indigo-600 border-indigo-500 text-white opacity-100"
                      : "bg-black/55 border-white/30 text-transparent opacity-0 group-hover:opacity-100"
                  }`}
                >
                  <Check className="w-3 h-3" />
                </button>

                <span
                  className={`absolute top-2.5 right-2.5 w-2.5 h-2.5 rounded-full ring-2 ring-black/40 z-20 ${statusDot}`}
                  title={
                    game.status === "bad_hash"
                      ? describeMismatchTooltip(game.primaryMismatchReason, game.primaryMatchMethod)
                      : game.status
                  }
                />

                {hasCover ? (
                  <>
                    <img
                      src={toAssetUrl(game.boxartPath!)}
                      alt={game.name}
                      loading="lazy"
                      onError={() =>
                        setBrokenImages((prev) => {
                          const next = new Set(prev);
                          next.add(game.id);
                          return next;
                        })
                      }
                      className="absolute inset-0 w-full h-full object-cover group-hover:scale-[1.03] transition-transform duration-300"
                    />
                    <div className="absolute inset-x-0 bottom-0 h-24 bg-gradient-to-t from-black/85 via-black/35 to-transparent pointer-events-none z-10" />
                    <span className="absolute inset-x-2.5 bottom-2 text-left text-xs font-semibold text-white line-clamp-2 drop-shadow pointer-events-none z-10">
                      {game.name}
                    </span>
                  </>
                ) : (
                  <>
                    <ConsoleIcon
                      systemName={system.name}
                      catalogId={system.catalogId}
                      className="w-12 h-12 opacity-60 mb-2 group-hover:scale-105 transition-transform"
                    />
                    <span className="text-xs font-semibold text-ink-primary line-clamp-3 leading-snug">
                      {game.name}
                    </span>
                    {game.romCount > 1 && (
                      <span className="mt-2 px-1.5 py-0.5 rounded bg-surface-base/80 border border-border-subtle text-[10px] font-mono text-ink-secondary tabular-nums">
                        {game.matchedRomCount}/{game.romCount} tracks
                      </span>
                    )}
                  </>
                )}

                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    void tauriApi
                      .setGameFavorite(game.id, !(game.isFavorite ?? false))
                      .then(() => refreshCollection())
                      .catch((err) => pushToast(parseAppError(err).message, "error"));
                  }}
                  aria-label={game.isFavorite ? "Remove favorite" : "Add favorite"}
                  className={`absolute ${hasCover ? "bottom-12" : "bottom-2.5"} left-2.5 p-1 rounded-full bg-black/55 hover:bg-black/75 text-white transition-opacity cursor-pointer z-20 ${
                    game.isFavorite ? "opacity-100" : "opacity-0 group-hover:opacity-100"
                  }`}
                >
                  <Heart
                    className={`w-3 h-3 ${game.isFavorite ? "fill-rose-500 text-rose-500" : ""}`}
                  />
                </button>

                {game.primaryMatchedPath && (
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      void tauriApi
                        .launchGameEmulator(game.id)
                        .then((res) =>
                          pushToast(`Launched ${game.name} via ${res.launcherName}`, "success")
                        )
                        .catch((err) => pushToast(parseAppError(err).message, "error"));
                    }}
                    title="Play with default emulator"
                    className={`absolute ${hasCover ? "bottom-12" : "bottom-2.5"} right-2.5 px-2.5 py-1 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-[10px] font-semibold flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity cursor-pointer z-20 shadow-lg`}
                  >
                    <Play className="w-2.5 h-2.5 fill-current" />
                    Play
                  </button>
                )}
              </div>

              <div className="px-2.5 py-2 border-t border-border-subtle flex items-center justify-between gap-1 text-[10px] text-ink-muted">
                <span className="truncate">{game.region}</span>
                <div className="flex items-center gap-1 shrink-0">
                  {(game.playTimeSecs ?? 0) > 0 && (
                    <span className="tabular-nums text-indigo-400">
                      {formatDuration(game.playTimeSecs)}
                    </span>
                  )}
                  {game.primaryFormat && (
                    <span className="px-1 py-0.25 rounded bg-surface-hover font-mono uppercase text-ink-secondary">
                      {game.primaryFormat}
                    </span>
                  )}
                  {game.raGameId && (
                    <span
                      title={
                        game.raStatus === "wrong_revision"
                          ? `RetroAchievements exists (${game.raAchievementCount ?? 0} ach) — wrong revision`
                          : `${game.raAchievementCount ?? 0} RetroAchievements`
                      }
                    >
                      <Trophy
                        className={`w-3 h-3 ${
                          game.raStatus === "wrong_revision"
                            ? "text-amber-500/50"
                            : "text-amber-500"
                        }`}
                      />
                    </span>
                  )}
                  {game.pcPortStatus && (
                    <span title={`Native PC Port: ${game.pcPortStatus.replace(/_/g, " ")}`}>
                      <Cpu
                        className={`w-3 h-3 ${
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
                  )}
                  {!game.primaryFormat && (
                    <span className="tabular-nums">{formatBytes(game.totalSize)}</span>
                  )}
                </div>
              </div>
            </div>
          );
        })}
      </div>

      {loadingMore && (
        <div className="py-6 text-center text-xs text-ink-muted">Loading more games...</div>
      )}
    </div>
  );
}
