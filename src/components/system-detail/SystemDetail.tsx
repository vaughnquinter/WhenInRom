import { useCallback, useEffect, useRef, useState } from "react";
import { AlertCircle, BookmarkPlus, RefreshCw, Trash2, X } from "lucide-react";
import { parseAppError, tauriApi } from "../../api/tauri";
import { buildSystemMissingExport, saveTextExport } from "../../domain/exporters";
import { useDebouncedValue } from "../../hooks/useDebouncedValue";
import { useLocalStorageState } from "../../hooks/useLocalStorageState";
import { useAppContext } from "../../state/context";
import type { CollectionView, GameEntryView, SmartFilterQuery, SystemSummary } from "../../types";
import { ConvertModal } from "../modals/ConvertModal";
import { CoverGrid } from "./CoverGrid";
import { GameInspector } from "./GameInspector";
import { type GameSortColumn, RomTable } from "./RomTable";
import { SystemHeader } from "./SystemHeader";

const PAGE_SIZE = 200;

interface SystemDetailProps {
  system: SystemSummary;
  initialSubcategory?: string;
  initialSearch?: string;
}

export function SystemDetail({ system, initialSubcategory, initialSearch }: SystemDetailProps) {
  const {
    refreshKey,
    refreshCollection,
    setActiveTab,
    isScanning,
    handleLinkFolder,
    handleScanSystem,
    handleRefreshSystemDat,
    handleReplaceSystemDat,
    openRenameModal,
    handleRevealInExplorer,
    handleCopyText,
    pushToast,
  } = useAppContext();

  const [statusFilter, setStatusFilter] = useState<string>("all");
  const [regionFilter, setRegionFilter] = useState<string>(initialSubcategory ?? "all");
  const [classFilter, setClassFilter] = useState<string>("all");
  const [raFilter, setRaFilter] = useState<string>("all");
  const [portFilter, setPortFilter] = useState<string>("all");
  const [favoriteOnly, setFavoriteOnly] = useState<boolean>(false);
  const [playStatusFilter, setPlayStatusFilter] = useState<string>("all");
  const [collections, setCollections] = useState<CollectionView[]>([]);
  const [addToColOpen, setAddToColOpen] = useState<boolean>(false);
  const [search, setSearch] = useState<string>(initialSearch ?? "");
  const [sortBy, setSortBy] = useState<GameSortColumn>("name");
  const [sortDir, setSortDir] = useState<"asc" | "desc">("asc");
  const [viewMode, setViewMode] = useLocalStorageState<"table" | "grid">(
    "wheninrom.systemDetail.viewMode",
    "grid"
  );
  const [inspectGameId, setInspectGameId] = useState<number | null>(null);
  const [selectedIds, setSelectedIds] = useState<Set<number>>(new Set());
  const [convertGameIds, setConvertGameIds] = useState<number[] | null>(null);
  const lastSelectedRef = useRef<number | null>(null);

  const debouncedSearch = useDebouncedValue(search, 180);
  const queryKey = `${system.id}|${system.lastScanned ?? ""}|${refreshKey}|${statusFilter}|${regionFilter}|${classFilter}|${raFilter}|${portFilter}|${favoriteOnly}|${playStatusFilter}|${debouncedSearch}|${sortBy}|${sortDir}`;

  const [pageState, setPageState] = useState<{
    key: string;
    games: GameEntryView[];
    totalCount: number;
    hasMore: boolean;
    error: string | null;
    loadingMore: boolean;
  }>({
    key: "",
    games: [],
    totalCount: 0,
    hasMore: false,
    error: null,
    loadingMore: false,
  });

  useEffect(() => {
    let active = true;
    if (typeof tauriApi.listCollections === "function") {
      void tauriApi
        .listCollections()
        .then((list) => {
          if (active) setCollections(list.filter((c) => c.kind === "custom"));
        })
        .catch(() => {});
    }
    return () => {
      active = false;
    };
  }, [refreshKey]);

  useEffect(() => {
    let cancelled = false;
    tauriApi
      .getSystemGames(system.id, {
        statusFilter,
        search: debouncedSearch,
        region: regionFilter,
        classification: classFilter,
        raFilter,
        portFilter,
        favoriteOnly,
        playStatus: playStatusFilter,
        sortBy,
        sortDir,
        offset: 0,
        limit: PAGE_SIZE,
      })
      .then((res) => {
        if (!cancelled) {
          setPageState({
            key: queryKey,
            games: res.items,
            totalCount: res.totalCount,
            hasMore: res.hasMore,
            error: null,
            loadingMore: false,
          });
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setPageState((prev) => ({
            ...prev,
            key: queryKey,
            error: parseAppError(e).message,
            loadingMore: false,
          }));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [
    system.id,
    statusFilter,
    debouncedSearch,
    regionFilter,
    classFilter,
    raFilter,
    portFilter,
    favoriteOnly,
    playStatusFilter,
    sortBy,
    sortDir,
    queryKey,
  ]);

  const handleLoadMore = useCallback(() => {
    if (pageState.loadingMore || !pageState.hasMore || pageState.key !== queryKey) return;
    const nextOffset = pageState.games.length;
    setPageState((prev) => ({ ...prev, loadingMore: true }));
    void tauriApi
      .getSystemGames(system.id, {
        statusFilter,
        search: debouncedSearch,
        region: regionFilter,
        classification: classFilter,
        raFilter,
        portFilter,
        favoriteOnly,
        playStatus: playStatusFilter,
        sortBy,
        sortDir,
        offset: nextOffset,
        limit: PAGE_SIZE,
      })
      .then((res) => {
        setPageState((prev) => {
          if (prev.key !== queryKey) return prev;
          return {
            key: queryKey,
            games: [...prev.games, ...res.items],
            totalCount: res.totalCount,
            hasMore: res.hasMore,
            error: null,
            loadingMore: false,
          };
        });
      })
      .catch(() => {
        setPageState((prev) => ({ ...prev, loadingMore: false }));
      });
  }, [
    pageState.loadingMore,
    pageState.hasMore,
    pageState.key,
    pageState.games.length,
    queryKey,
    system.id,
    statusFilter,
    debouncedSearch,
    regionFilter,
    classFilter,
    raFilter,
    portFilter,
    favoriteOnly,
    playStatusFilter,
    sortBy,
    sortDir,
  ]);

  const handleSort = (col: GameSortColumn) => {
    if (sortBy === col) {
      setSortDir((d) => (d === "asc" ? "desc" : "asc"));
    } else {
      setSortBy(col);
      setSortDir("asc");
    }
  };

  const handleToggleSelect = (gameId: number, shiftKey: boolean) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (shiftKey && lastSelectedRef.current !== null) {
        const ids = pageState.games.map((g) => g.id);
        const a = ids.indexOf(lastSelectedRef.current);
        const b = ids.indexOf(gameId);
        if (a >= 0 && b >= 0) {
          const [start, end] = a < b ? [a, b] : [b, a];
          for (let i = start; i <= end; i++) {
            const id = ids[i];
            if (id !== undefined) next.add(id);
          }
          lastSelectedRef.current = gameId;
          return next;
        }
      }
      if (next.has(gameId)) {
        next.delete(gameId);
      } else {
        next.add(gameId);
      }
      lastSelectedRef.current = gameId;
      return next;
    });
  };

  const allSelected =
    pageState.games.length > 0 && pageState.games.every((g) => selectedIds.has(g.id));

  const handleToggleSelectAll = () => {
    if (allSelected) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(pageState.games.map((g) => g.id)));
    }
  };

  const handleTrashGames = async (ids: number[]) => {
    try {
      const res = await tauriApi.applyTrashFiles({ gameIds: ids });
      pushToast(
        `Moved ${res.succeeded} file(s) to Recycle Bin`,
        res.failed > 0 ? "info" : "success"
      );
      setSelectedIds(new Set());
      setInspectGameId(null);
      await refreshCollection();
    } catch (e) {
      pushToast(parseAppError(e).message, "error");
    }
  };

  const handleExportMissing = async () => {
    try {
      const missing = await tauriApi.getSystemRoms(
        system.id,
        "missing",
        debouncedSearch,
        regionFilter,
        classFilter,
        null
      );
      const { defaultFileName, content } = buildSystemMissingExport(system.name, missing);
      const savedPath = await saveTextExport(
        defaultFileName,
        content,
        `Export Missing ROMs — ${system.name}`
      );
      if (savedPath) {
        pushToast(`Exported ${missing.length.toLocaleString()} missing ROMs.`, "info");
      }
    } catch (e) {
      pushToast(parseAppError(e).message, "error");
    }
  };

  const loading = pageState.key !== queryKey;
  const hasNonStatusFilters =
    search.trim().length > 0 ||
    regionFilter !== "all" ||
    classFilter !== "all" ||
    raFilter !== "all" ||
    portFilter !== "all" ||
    favoriteOnly ||
    playStatusFilter !== "all";
  const hasAnyFilters = statusFilter !== "all" || hasNonStatusFilters;

  const handleFetchCovers = async () => {
    try {
      const res = await tauriApi.fetchSystemBoxart(system.id, true, true);
      pushToast(
        `Covers: ${res.fetched} fetched, ${res.alreadyCached} cached, ${res.missing} missing`,
        res.fetched > 0 ? "success" : "info"
      );
      await refreshCollection();
    } catch (e) {
      pushToast(parseAppError(e).message, "error");
    }
  };

  const handleFetchMetadata = async () => {
    try {
      const res = await tauriApi.fetchSystemMetadata(system.id, { ownedOnly: true });
      pushToast(
        `Metadata: ${res.fetched} updated, ${res.screenshotsCached} screenshot(s) cached`,
        res.fetched > 0 ? "success" : "info"
      );
      await refreshCollection();
    } catch (e) {
      pushToast(parseAppError(e).message, "error");
    }
  };

  const handleSaveSmartView = async () => {
    const query: SmartFilterQuery = {
      systemId: system.id,
      status: statusFilter !== "all" ? statusFilter : null,
      region: regionFilter !== "all" ? regionFilter : null,
      classification: classFilter !== "all" ? classFilter : null,
      raFilter: raFilter !== "all" ? raFilter : null,
      portFilter: portFilter !== "all" ? portFilter : null,
      favoriteOnly: favoriteOnly || null,
      playStatus: playStatusFilter !== "all" ? playStatusFilter : null,
      search: debouncedSearch.trim() || null,
      sortBy,
      sortDir,
    };
    const defaultName = `${system.name.split(" - ").pop() ?? system.name} View`;
    try {
      await tauriApi.createCollection(defaultName, "smart", JSON.stringify(query));
      pushToast(`Saved smart view "${defaultName}"`, "success");
      await refreshCollection();
    } catch (e) {
      pushToast(parseAppError(e).message, "error");
    }
  };

  const handleSyncRa = async () => {
    try {
      const res = await tauriApi.syncRetroachievements(system.id);
      pushToast(
        `RetroAchievements: ${res.gamesMatched} supported, ${res.wrongRevisionCount} wrong revision`,
        res.errors.length > 0 ? "info" : "success"
      );
      await refreshCollection();
    } catch (e) {
      pushToast(parseAppError(e).message, "error");
    }
  };

  return (
    <div className="h-full flex flex-col relative">
      <SystemHeader
        system={system}
        isScanning={isScanning}
        statusFilter={statusFilter}
        regionFilter={regionFilter}
        classFilter={classFilter}
        raFilter={raFilter}
        portFilter={portFilter}
        favoriteOnly={favoriteOnly}
        playStatusFilter={playStatusFilter}
        search={search}
        viewMode={viewMode}
        totalMatchedCount={pageState.totalCount}
        onBackToLibrary={() => setActiveTab({ kind: "overview" })}
        onStatusChange={setStatusFilter}
        onRegionChange={setRegionFilter}
        onClassChange={setClassFilter}
        onRaFilterChange={setRaFilter}
        onPortFilterChange={setPortFilter}
        onFavoriteOnlyChange={setFavoriteOnly}
        onPlayStatusChange={setPlayStatusFilter}
        onSearchChange={setSearch}
        onViewModeChange={setViewMode}
        onLinkFolder={() => void handleLinkFolder(system.id)}
        onScanSystem={() => void handleScanSystem(system.id)}
        onRefreshDat={() => void handleRefreshSystemDat(system.id)}
        onReplaceDat={() => void handleReplaceSystemDat(system.id)}
        onRenameMatched={() => void openRenameModal(system.id)}
        onConvertSystem={() => {
          const ids =
            selectedIds.size > 0
              ? Array.from(selectedIds)
              : pageState.games.filter((g) => g.status === "have").map((g) => g.id);
          if (ids.length === 0) {
            pushToast("Select one or more verified games to convert.", "info");
            return;
          }
          setConvertGameIds(ids);
        }}
        onFetchCovers={() => void handleFetchCovers()}
        onFetchMetadata={() => void handleFetchMetadata()}
        onSaveSmartView={() => void handleSaveSmartView()}
        onSyncRa={() => void handleSyncRa()}
        onExportMissing={() => void handleExportMissing()}
      />

      {pageState.error && (
        <div className="px-6 py-2 bg-rose-500/10 border-b border-rose-500/30 text-rose-400 text-xs flex items-center gap-2">
          <AlertCircle className="w-3.5 h-3.5 shrink-0" />
          <span>Failed to load games: {pageState.error}</span>
        </div>
      )}

      {viewMode === "grid" ? (
        <CoverGrid
          system={system}
          games={pageState.games}
          loading={loading}
          selectedIds={selectedIds}
          hasMore={pageState.hasMore}
          loadingMore={pageState.loadingMore}
          statusFilter={statusFilter}
          hasNonStatusFilters={hasNonStatusFilters}
          hasAnyFilters={hasAnyFilters}
          onLoadMore={handleLoadMore}
          onInspect={setInspectGameId}
          onToggleSelect={handleToggleSelect}
          onClearFilters={() => {
            setStatusFilter("all");
            setRegionFilter("all");
            setClassFilter("all");
            setRaFilter("all");
            setPortFilter("all");
            setFavoriteOnly(false);
            setPlayStatusFilter("all");
            setSearch("");
          }}
          onLinkFolder={() => void handleLinkFolder(system.id)}
        />
      ) : (
        <RomTable
          system={system}
          games={pageState.games}
          loading={loading}
          loadingMore={pageState.loadingMore}
          hasMore={pageState.hasMore}
          resetKey={queryKey}
          statusFilter={statusFilter}
          raFilter={raFilter}
          portFilter={portFilter}
          hasNonStatusFilters={hasNonStatusFilters}
          hasAnyFilters={hasAnyFilters}
          sortBy={sortBy}
          sortDir={sortDir}
          selectedIds={selectedIds}
          allSelected={allSelected}
          onSort={handleSort}
          onToggleSelect={handleToggleSelect}
          onToggleSelectAll={handleToggleSelectAll}
          onInspect={setInspectGameId}
          onLoadMore={handleLoadMore}
          onClearFilters={() => {
            setStatusFilter("all");
            setRegionFilter("all");
            setClassFilter("all");
            setRaFilter("all");
            setPortFilter("all");
            setFavoriteOnly(false);
            setPlayStatusFilter("all");
            setSearch("");
          }}
          onLinkFolder={() => void handleLinkFolder(system.id)}
        />
      )}

      {/* Floating Multi-Select Batch Action Bar */}
      {selectedIds.size > 0 && (
        <div className="absolute bottom-4 left-1/2 -translate-x-1/2 z-30 rounded-2xl bg-surface-elevated border border-border-strong shadow-2xl px-4 py-2 flex items-center gap-3 text-xs">
          <span className="font-semibold text-ink-primary tabular-nums">
            {selectedIds.size} selected
          </span>
          <div className="h-4 w-px bg-border-subtle" />
          {collections.length > 0 && (
            <div className="relative">
              <button
                type="button"
                onClick={() => setAddToColOpen((v) => !v)}
                className="px-2.5 py-1 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-ink-primary font-medium flex items-center gap-1 cursor-pointer"
              >
                <BookmarkPlus className="w-3 h-3 text-indigo-400" />
                Add to Collection
              </button>
              {addToColOpen && (
                <div className="absolute bottom-full mb-2 left-0 w-44 rounded-xl bg-surface-elevated border border-border-strong shadow-xl py-1 z-40">
                  {collections.map((c) => (
                    <button
                      key={c.id}
                      type="button"
                      onClick={() => {
                        setAddToColOpen(false);
                        void tauriApi
                          .addGamesToCollection(c.id, Array.from(selectedIds))
                          .then(() => {
                            pushToast(`Added ${selectedIds.size} game(s) to ${c.name}`, "success");
                            setSelectedIds(new Set());
                            return refreshCollection();
                          })
                          .catch((e) => pushToast(parseAppError(e).message, "error"));
                      }}
                      className="w-full px-3 py-1.5 text-left text-xs text-ink-primary hover:bg-surface-hover truncate cursor-pointer"
                    >
                      {c.name}
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}
          <button
            type="button"
            onClick={() => setConvertGameIds(Array.from(selectedIds))}
            className="px-2.5 py-1 rounded-lg bg-indigo-500/15 hover:bg-indigo-500/25 border border-indigo-500/30 text-indigo-400 font-medium flex items-center gap-1 cursor-pointer"
          >
            <RefreshCw className="w-3 h-3" />
            Convert
          </button>
          <button
            type="button"
            onClick={() => void handleTrashGames(Array.from(selectedIds))}
            className="px-2.5 py-1 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/30 text-rose-400 font-medium flex items-center gap-1 cursor-pointer"
          >
            <Trash2 className="w-3 h-3" />
            Recycle Bin
          </button>
          <button
            type="button"
            onClick={() => setSelectedIds(new Set())}
            className="p-1 rounded hover:bg-surface-hover text-ink-muted hover:text-ink-primary cursor-pointer"
            title="Clear selection"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      <GameInspector
        gameId={inspectGameId}
        system={system}
        onClose={() => setInspectGameId(null)}
        onSelectGame={setInspectGameId}
        onConvertGame={(id) => setConvertGameIds([id])}
        onTrashGame={(id) => void handleTrashGames([id])}
        onRevealPath={(p) => void handleRevealInExplorer(p)}
        onCopyText={(t, l) => void handleCopyText(t, l)}
        onToast={pushToast}
        onGameUpdated={() => void refreshCollection()}
      />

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
