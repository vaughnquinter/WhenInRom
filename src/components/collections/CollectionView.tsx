import { useCallback, useEffect, useState } from "react";
import {
  AlertCircle,
  Bookmark,
  CheckCircle2,
  Clock,
  Heart,
  LayoutGrid,
  List,
  Play,
  Plus,
  Search,
  Sparkles,
  Trash2,
} from "lucide-react";
import { parseAppError, tauriApi, toAssetUrl } from "../../api/tauri";
import { formatBytes, formatDuration } from "../../domain/formatters";
import { splitSystemName } from "../../domain/systems";
import { useDebouncedValue } from "../../hooks/useDebouncedValue";
import { useLocalStorageState } from "../../hooks/useLocalStorageState";
import { useAppContext } from "../../state/context";
import type {
  BuiltInCollectionKey,
  CollectionView as CollectionItem,
  GameEntryView,
  LibraryCountsView,
  SystemSummary,
} from "../../types";
import { ConsoleIcon } from "../common/ConsoleIcon";
import { ConvertModal } from "../modals/ConvertModal";
import { GameInspector } from "../system-detail/GameInspector";

const PAGE_SIZE = 200;

interface CollectionViewProps {
  builtIn?: BuiltInCollectionKey;
  collectionId?: number;
  title?: string;
}

const BUILT_IN_TABS: Array<{
  key: BuiltInCollectionKey;
  label: string;
  subtitle: string;
  icon: typeof Heart;
}> = [
  {
    key: "favorites",
    label: "Favorites",
    subtitle: "Your starred games across every console",
    icon: Heart,
  },
  {
    key: "play_next",
    label: "Play Next",
    subtitle: "Queued games ready for your next session",
    icon: Sparkles,
  },
  {
    key: "completed",
    label: "Completed",
    subtitle: "Finished games in your collection",
    icon: CheckCircle2,
  },
  {
    key: "recently_played",
    label: "Recently Played",
    subtitle: "Ordered by most recent play session",
    icon: Clock,
  },
];

export function CollectionView({ builtIn, collectionId, title }: CollectionViewProps) {
  const {
    systems,
    refreshKey,
    refreshCollection,
    setActiveTab,
    handleRevealInExplorer,
    handleCopyText,
    pushToast,
  } = useAppContext();

  const [collections, setCollections] = useState<CollectionItem[]>([]);
  const [libCounts, setLibCounts] = useState<LibraryCountsView | null>(null);
  const [creatingPlaylist, setCreatingPlaylist] = useState(false);
  const [newPlaylistName, setNewPlaylistName] = useState("");

  const [search, setSearch] = useState("");
  const [sortBy, setSortBy] = useState<string>(
    builtIn === "recently_played" ? "last_played" : "name"
  );
  const [sortDir, setSortDir] = useState<"asc" | "desc">(
    builtIn === "recently_played" ? "desc" : "asc"
  );
  const [viewMode, setViewMode] = useLocalStorageState<"grid" | "table">(
    "wheninrom.collection.viewMode",
    "grid"
  );
  const [inspectGameId, setInspectGameId] = useState<number | null>(null);
  const [convertGameIds, setConvertGameIds] = useState<number[] | null>(null);

  const debouncedSearch = useDebouncedValue(search, 180);
  const queryKey = `${builtIn ?? ""}|${collectionId ?? ""}|${refreshKey}|${debouncedSearch}|${sortBy}|${sortDir}`;

  const [state, setState] = useState<{
    key: string;
    games: GameEntryView[];
    totalCount: number;
    hasMore: boolean;
    error: string | null;
  }>({
    key: "",
    games: [],
    totalCount: 0,
    hasMore: false,
    error: null,
  });

  useEffect(() => {
    let active = true;
    if (
      typeof tauriApi.listCollections !== "function" ||
      typeof tauriApi.getLibraryCounts !== "function"
    ) {
      return () => {
        active = false;
      };
    }
    void Promise.all([tauriApi.listCollections(), tauriApi.getLibraryCounts()])
      .then(([cols, counts]) => {
        if (!active) return;
        setCollections(cols);
        setLibCounts(counts);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [refreshKey]);

  useEffect(() => {
    let active = true;
    tauriApi
      .getCollectionGames({
        builtIn,
        collectionId,
        search: debouncedSearch,
        sortBy,
        sortDir,
        offset: 0,
        limit: PAGE_SIZE,
      })
      .then((res) => {
        if (!active) return;
        setState({
          key: queryKey,
          games: res.items,
          totalCount: res.totalCount,
          hasMore: res.hasMore,
          error: null,
        });
      })
      .catch((e) => {
        if (!active) return;
        setState({
          key: queryKey,
          games: [],
          totalCount: 0,
          hasMore: false,
          error: parseAppError(e).message,
        });
      });
    return () => {
      active = false;
    };
  }, [builtIn, collectionId, debouncedSearch, sortBy, sortDir, queryKey]);

  const handleCreatePlaylist = async () => {
    const trimmed = newPlaylistName.trim();
    if (!trimmed) return;
    try {
      const created = await tauriApi.createCollection(trimmed, "custom");
      setCollections((prev) => [...prev, created]);
      setNewPlaylistName("");
      setCreatingPlaylist(false);
      setActiveTab({ kind: "collection", collectionId: created.id, title: created.name });
    } catch (e) {
      pushToast(parseAppError(e).message, "error");
    }
  };

  const handleDeletePlaylist = async (col: CollectionItem) => {
    try {
      await tauriApi.deleteCollection(col.id);
      setCollections((prev) => prev.filter((c) => c.id !== col.id));
      if (collectionId === col.id) {
        setActiveTab({ kind: "collection", builtIn: "favorites" });
      }
      pushToast(`Deleted playlist "${col.name}"`, "info");
    } catch (e) {
      pushToast(parseAppError(e).message, "error");
    }
  };

  const handleToggleFavorite = useCallback(
    async (game: GameEntryView) => {
      const next = !(game.isFavorite ?? false);
      try {
        await tauriApi.setGameFavorite(game.id, next);
        await refreshCollection();
      } catch (e) {
        pushToast(parseAppError(e).message, "error");
      }
    },
    [refreshCollection, pushToast]
  );

  const handleQuickPlay = useCallback(
    async (game: GameEntryView) => {
      try {
        const res = await tauriApi.launchGameEmulator(game.id);
        pushToast(`Launched ${game.name} via ${res.launcherName}`, "success");
      } catch (e) {
        pushToast(parseAppError(e).message, "error");
      }
    },
    [pushToast]
  );

  const handleRemoveFromCollection = useCallback(
    async (gameId: number) => {
      if (!collectionId) return;
      try {
        await tauriApi.removeGamesFromCollection(collectionId, [gameId]);
        pushToast("Removed from playlist.", "info");
        await refreshCollection();
      } catch (e) {
        pushToast(parseAppError(e).message, "error");
      }
    },
    [collectionId, refreshCollection, pushToast]
  );

  const handleTrashGame = async (gameId: number) => {
    try {
      const res = await tauriApi.applyTrashFiles({ gameIds: [gameId] });
      pushToast(`Moved ${res.succeeded} file(s) to Recycle Bin`, "success");
      setInspectGameId(null);
      await refreshCollection();
    } catch (e) {
      pushToast(parseAppError(e).message, "error");
    }
  };

  const activeBuiltInMeta = BUILT_IN_TABS.find((t) => t.key === builtIn);
  const headerTitle =
    title ??
    activeBuiltInMeta?.label ??
    (builtIn === "playing" ? "Currently Playing" : "Collections");
  const headerSubtitle = activeBuiltInMeta?.subtitle ?? "Saved playlists & cross-console views";
  const inspectedGame = inspectGameId ? state.games.find((g) => g.id === inspectGameId) : null;
  const inspectedSystem: SystemSummary | undefined = inspectedGame
    ? systems.find((s) => s.id === inspectedGame.systemId)
    : undefined;

  const HeaderIcon = activeBuiltInMeta?.icon ?? Bookmark;
  const loading = state.key !== queryKey;

  const getBuiltInCount = (key: BuiltInCollectionKey): number => {
    if (!libCounts) return 0;
    if (key === "favorites") return libCounts.favorites;
    if (key === "play_next") return libCounts.playNext;
    if (key === "completed") return libCounts.completed;
    if (key === "recently_played") return libCounts.recentlyPlayed;
    return 0;
  };

  return (
    <div className="h-full flex flex-col">
      <div className="px-6 pt-4 pb-3 border-b border-border-subtle bg-surface-elevated/60 space-y-3 shrink-0">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-10 h-10 rounded-xl border border-border-subtle bg-indigo-500/12 flex items-center justify-center shrink-0">
              <HeaderIcon className="w-5 h-5 text-indigo-400" />
            </div>
            <div className="min-w-0">
              <h2 className="text-lg font-semibold tracking-tight text-ink-primary truncate">
                {headerTitle}
              </h2>
              <p className="text-[11px] text-ink-muted tabular-nums">
                {headerSubtitle} · {state.totalCount.toLocaleString()} game
                {state.totalCount === 1 ? "" : "s"}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="relative">
              <Search className="w-3.5 h-3.5 text-ink-muted absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search collection..."
                className="pl-8 pr-3 py-1.5 w-48 rounded-lg bg-surface-card border border-border-subtle text-xs text-ink-primary placeholder:text-ink-muted focus:outline-none focus:border-indigo-500"
              />
            </div>

            <select
              value={`${sortBy}:${sortDir}`}
              onChange={(e) => {
                const [col, dir] = e.target.value.split(":");
                setSortBy(col ?? "name");
                setSortDir(dir === "desc" ? "desc" : "asc");
              }}
              className="px-2.5 py-1.5 rounded-lg bg-surface-card border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            >
              <option value="name:asc">Name (A–Z)</option>
              <option value="system:asc">Console (A–Z)</option>
              <option value="last_played:desc">Last Played</option>
              <option value="play_time:desc">Most Played</option>
              <option value="rating:desc">Highest Rated</option>
              <option value="year:desc">Newest Year</option>
            </select>

            <div className="flex items-center rounded-lg bg-surface-card border border-border-subtle p-0.5">
              <button
                type="button"
                onClick={() => setViewMode("grid")}
                title="Grid View"
                className={`p-1.5 rounded-md cursor-pointer ${
                  viewMode === "grid"
                    ? "bg-surface-hover text-ink-primary"
                    : "text-ink-muted hover:text-ink-primary"
                }`}
              >
                <LayoutGrid className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={() => setViewMode("table")}
                title="Table View"
                className={`p-1.5 rounded-md cursor-pointer ${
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

        {/* Unified Collections Tab Strip */}
        <div className="flex flex-wrap items-center gap-1.5">
          {BUILT_IN_TABS.map((t) => {
            const Icon = t.icon;
            const active = builtIn === t.key && !collectionId;
            const count = getBuiltInCount(t.key);
            return (
              <button
                key={t.key}
                type="button"
                onClick={() => setActiveTab({ kind: "collection", builtIn: t.key })}
                className={`px-3 py-1.5 rounded-full text-xs font-medium border flex items-center gap-1.5 transition-colors cursor-pointer ${
                  active
                    ? "bg-indigo-500/15 text-indigo-400 border-indigo-500/35"
                    : "bg-surface-card text-ink-secondary hover:text-ink-primary hover:bg-surface-hover border-border-subtle"
                }`}
              >
                <Icon
                  className={`w-3 h-3 ${active && t.key === "favorites" ? "fill-current" : ""}`}
                />
                <span>{t.label}</span>
                {count > 0 && (
                  <span className="text-[10px] tabular-nums opacity-75">
                    {count.toLocaleString()}
                  </span>
                )}
              </button>
            );
          })}

          {collections.length > 0 && <div className="h-4 w-px bg-border-subtle mx-1" />}

          {collections.map((col) => {
            const active = collectionId === col.id;
            return (
              <div
                key={col.id}
                className={`group flex items-center rounded-full border text-xs font-medium transition-colors ${
                  active
                    ? "bg-indigo-500/15 text-indigo-400 border-indigo-500/35"
                    : "bg-surface-card text-ink-secondary hover:text-ink-primary hover:bg-surface-hover border-border-subtle"
                }`}
              >
                <button
                  type="button"
                  onClick={() =>
                    setActiveTab({ kind: "collection", collectionId: col.id, title: col.name })
                  }
                  className="pl-3 pr-2 py-1.5 flex items-center gap-1.5 cursor-pointer"
                >
                  <Bookmark className="w-3 h-3" />
                  <span>{col.name}</span>
                  <span className="text-[10px] tabular-nums opacity-75">{col.gameCount}</span>
                </button>
                <button
                  type="button"
                  onClick={() => void handleDeletePlaylist(col)}
                  title={`Delete ${col.name}`}
                  className="pr-2.5 pl-0.5 py-1.5 text-ink-muted hover:text-rose-500 cursor-pointer"
                >
                  <Trash2 className="w-3 h-3" />
                </button>
              </div>
            );
          })}

          {creatingPlaylist ? (
            <div className="flex items-center gap-1">
              <input
                type="text"
                autoFocus
                value={newPlaylistName}
                onChange={(e) => setNewPlaylistName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void handleCreatePlaylist();
                  if (e.key === "Escape") {
                    setCreatingPlaylist(false);
                    setNewPlaylistName("");
                  }
                }}
                placeholder="Playlist name..."
                className="w-36 px-2.5 py-1 rounded-full bg-surface-base border border-indigo-500 text-xs text-ink-primary focus:outline-none"
              />
              <button
                type="button"
                onClick={() => void handleCreatePlaylist()}
                className="px-2.5 py-1 rounded-full bg-indigo-600 text-white text-[11px] font-medium cursor-pointer"
              >
                Add
              </button>
            </div>
          ) : (
            <button
              type="button"
              onClick={() => setCreatingPlaylist(true)}
              className="px-2.5 py-1.5 rounded-full text-xs font-medium text-ink-muted hover:text-ink-primary border border-dashed border-border-strong hover:bg-surface-hover flex items-center gap-1 transition-colors cursor-pointer"
            >
              <Plus className="w-3 h-3" />
              New Playlist
            </button>
          )}
        </div>
      </div>

      {state.error && (
        <div className="px-6 py-2 bg-rose-500/10 border-b border-rose-500/30 text-rose-500 text-xs flex items-center gap-2">
          <AlertCircle className="w-3.5 h-3.5 shrink-0" />
          {state.error}
        </div>
      )}

      <div className="flex-1 overflow-y-auto p-6">
        {loading ? (
          <div className="py-16 text-center text-xs text-ink-muted">Loading collection...</div>
        ) : state.games.length === 0 ? (
          <div className="py-16 text-center space-y-2">
            <p className="text-sm font-medium text-ink-secondary">No games in this view yet</p>
            <p className="text-xs text-ink-muted">
              Open any game to star favorites, set play status, or add it to a playlist.
            </p>
          </div>
        ) : viewMode === "grid" ? (
          <div className="grid grid-cols-[repeat(auto-fill,minmax(175px,1fr))] gap-4">
            {state.games.map((game) => (
              <div
                key={game.id}
                onClick={() => setInspectGameId(game.id)}
                className="group relative rounded-xl border border-border-subtle hover:border-border-strong bg-surface-card overflow-hidden transition-all cursor-pointer flex flex-col hover:-translate-y-0.5 hover:shadow-xl"
              >
                <div className="relative aspect-[3/4] flex flex-col items-center justify-center p-4 text-center bg-surface-elevated overflow-hidden">
                  <ConsoleIcon systemName={game.systemName} className="w-10 h-10 opacity-45 mb-2" />
                  <span className="text-xs font-semibold text-ink-primary line-clamp-3">
                    {game.name}
                  </span>
                  {game.boxartPath && (
                    <>
                      <img
                        src={toAssetUrl(game.boxartPath)}
                        alt={game.name}
                        loading="lazy"
                        className="absolute inset-0 w-full h-full object-cover group-hover:scale-[1.03] transition-transform duration-300"
                      />
                      <div className="absolute inset-x-0 bottom-0 h-24 bg-gradient-to-t from-black/85 via-black/35 to-transparent pointer-events-none" />
                      <span className="absolute inset-x-2.5 bottom-2 text-left text-xs font-semibold text-white line-clamp-2 drop-shadow pointer-events-none">
                        {game.name}
                      </span>
                    </>
                  )}
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      void handleToggleFavorite(game);
                    }}
                    title={game.isFavorite ? "Remove favorite" : "Add favorite"}
                    className={`absolute top-2 right-2 p-1.5 rounded-full bg-black/55 hover:bg-black/75 text-white cursor-pointer z-10 transition-opacity ${
                      game.isFavorite ? "opacity-100" : "opacity-0 group-hover:opacity-100"
                    }`}
                  >
                    <Heart
                      className={`w-3.5 h-3.5 ${game.isFavorite ? "fill-rose-500 text-rose-500" : ""}`}
                    />
                  </button>
                  {game.primaryMatchedPath && (
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleQuickPlay(game);
                      }}
                      title="Play with default emulator"
                      className="absolute top-2 left-2 px-2.5 py-1 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-[10px] font-semibold flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity cursor-pointer z-10 shadow-lg"
                    >
                      <Play className="w-2.5 h-2.5 fill-current" />
                      Play
                    </button>
                  )}
                </div>
                <div className="px-2.5 py-2 border-t border-border-subtle flex items-center justify-between gap-1 text-[10px] text-ink-muted">
                  <span className="truncate">{splitSystemName(game.systemName).consoleName}</span>
                  {(game.playTimeSecs ?? 0) > 0 ? (
                    <span className="tabular-nums text-indigo-400 shrink-0">
                      {formatDuration(game.playTimeSecs)}
                    </span>
                  ) : (
                    <span className="tabular-nums shrink-0">{formatBytes(game.totalSize)}</span>
                  )}
                </div>
              </div>
            ))}
          </div>
        ) : (
          <div className="rounded-xl border border-border-subtle bg-surface-card overflow-hidden">
            <table className="w-full text-xs text-left">
              <thead className="bg-surface-elevated border-b border-border-subtle text-[11px] text-ink-muted">
                <tr>
                  <th className="px-4 py-2.5 font-medium">Game</th>
                  <th className="px-3 py-2.5 font-medium">Console</th>
                  <th className="px-3 py-2.5 font-medium">Status</th>
                  <th className="px-3 py-2.5 font-medium text-right">Play Time</th>
                  <th className="px-3 py-2.5 font-medium text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border-subtle">
                {state.games.map((game) => (
                  <tr
                    key={game.id}
                    onClick={() => setInspectGameId(game.id)}
                    className="hover:bg-surface-hover/60 cursor-pointer"
                  >
                    <td className="px-4 py-2.5 font-medium text-ink-primary">{game.name}</td>
                    <td className="px-3 py-2.5 text-ink-secondary">
                      {splitSystemName(game.systemName).consoleName}
                    </td>
                    <td className="px-3 py-2.5 text-ink-muted capitalize">
                      {game.playStatus ? game.playStatus.replace(/_/g, " ") : "—"}
                    </td>
                    <td className="px-3 py-2.5 text-right tabular-nums text-ink-secondary">
                      {(game.playTimeSecs ?? 0) > 0 ? formatDuration(game.playTimeSecs) : "—"}
                    </td>
                    <td
                      className="px-3 py-2.5 text-right space-x-1"
                      onClick={(e) => e.stopPropagation()}
                    >
                      {game.primaryMatchedPath && (
                        <button
                          type="button"
                          onClick={() => void handleQuickPlay(game)}
                          className="px-2 py-1 rounded bg-indigo-500/15 hover:bg-indigo-500/25 text-indigo-400 text-[11px] inline-flex items-center gap-1 cursor-pointer"
                        >
                          <Play className="w-3 h-3" />
                          Play
                        </button>
                      )}
                      {collectionId && !builtIn && (
                        <button
                          type="button"
                          onClick={() => void handleRemoveFromCollection(game.id)}
                          title="Remove from playlist"
                          className="p-1 rounded hover:bg-rose-500/15 text-ink-muted hover:text-rose-500 cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {inspectedSystem && (
        <GameInspector
          gameId={inspectGameId}
          system={inspectedSystem}
          onClose={() => setInspectGameId(null)}
          onSelectGame={setInspectGameId}
          onConvertGame={(id) => setConvertGameIds([id])}
          onTrashGame={(id) => void handleTrashGame(id)}
          onRevealPath={(p) => void handleRevealInExplorer(p)}
          onCopyText={(t, l) => void handleCopyText(t, l)}
          onToast={pushToast}
          onGameUpdated={() => void refreshCollection()}
        />
      )}

      <ConvertModal
        open={convertGameIds !== null}
        gameIds={convertGameIds ?? []}
        onClose={() => setConvertGameIds(null)}
        onComplete={() => void refreshCollection()}
        onToast={pushToast}
      />
    </div>
  );
}
