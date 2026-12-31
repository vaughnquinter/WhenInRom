import { useEffect, useMemo, useState } from "react";
import { ArrowRight, Loader2, Play, Search } from "lucide-react";
import { parseAppError, tauriApi, toAssetUrl } from "../../api/tauri";
import { formatDuration } from "../../domain/formatters";
import {
  computeCollectionStats,
  filterVisibleSystems,
  sortSystems,
  splitSystemName,
  type SystemSortKey,
} from "../../domain/systems";
import { useAppContext } from "../../state/context";
import type { GameEntryView, SystemSummary } from "../../types";
import { ConsoleIcon } from "../common/ConsoleIcon";
import { ConvertModal } from "../modals/ConvertModal";
import { OnboardingWizard } from "../onboarding/OnboardingWizard";
import { GameInspector } from "../system-detail/GameInspector";
import { OverviewHero } from "./OverviewHero";
import { SystemCard } from "./SystemCard";

export function Overview() {
  const {
    systems,
    systemsLoading,
    showEmptyFolders,
    oneG1rEnabled,
    libraryMode,
    mainRomFolder,
    refreshKey,
    refreshCollection,
    isScanning,
    handleToggleShowEmpty,
    handleToggleOneG1r,
    handleImportRomsFolder,
    setExternalFolderModalOpen,
    handleScanAll,
    setActiveTab,
    handleLinkFolder,
    handleScanSystem,
    handleDeleteSystem,
    handleRevealInExplorer,
    handleCopyText,
    pushToast,
  } = useAppContext();

  const [filterText, setFilterText] = useState("");
  const [sortBy, setSortBy] = useState<SystemSortKey>("name");
  const [selectedMfg, setSelectedMfg] = useState<string>("all");
  const [recentGames, setRecentGames] = useState<GameEntryView[]>([]);
  const [inspectGameId, setInspectGameId] = useState<number | null>(null);
  const [convertGameIds, setConvertGameIds] = useState<number[] | null>(null);

  useEffect(() => {
    let active = true;
    if (systems.length === 0 || typeof tauriApi.getCollectionGames !== "function") {
      return () => {
        active = false;
      };
    }
    void tauriApi
      .getCollectionGames({
        builtIn: "recently_played",
        sortBy: "last_played",
        sortDir: "desc",
        limit: 6,
      })
      .then((res) => {
        if (active) setRecentGames(res.items);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [systems.length, refreshKey]);

  const visibleSystems = useMemo(
    () => filterVisibleSystems(systems, showEmptyFolders),
    [systems, showEmptyFolders]
  );

  const manufacturers = useMemo(() => {
    const set = new Set<string>();
    for (const sys of visibleSystems) {
      const { manufacturer } = splitSystemName(sys.name);
      if (manufacturer && manufacturer !== "Other") set.add(manufacturer);
    }
    return Array.from(set).sort((a, b) => a.localeCompare(b));
  }, [visibleSystems]);

  const effectiveMfg = manufacturers.includes(selectedMfg) ? selectedMfg : "all";

  const mfgFilteredSystems = useMemo(() => {
    if (effectiveMfg === "all") return visibleSystems;
    return visibleSystems.filter((sys) => splitSystemName(sys.name).manufacturer === effectiveMfg);
  }, [visibleSystems, effectiveMfg]);

  const filteredSystems = useMemo(
    () => sortSystems(mfgFilteredSystems, sortBy, filterText),
    [mfgFilteredSystems, sortBy, filterText]
  );

  const stats = useMemo(
    () => computeCollectionStats(systems, visibleSystems),
    [systems, visibleSystems]
  );

  const totalMatchedSize = useMemo(
    () => visibleSystems.reduce((acc, s) => acc + (s.matchedSize ?? 0), 0),
    [visibleSystems]
  );
  const totalPartial = useMemo(
    () => visibleSystems.reduce((acc, s) => acc + (s.partialCount ?? 0), 0),
    [visibleSystems]
  );
  const totalBadHash = useMemo(
    () => visibleSystems.reduce((acc, s) => acc + s.badHashCount, 0),
    [visibleSystems]
  );

  const inspectedGame = inspectGameId
    ? (recentGames.find((g) => g.id === inspectGameId) ?? null)
    : null;
  const inspectedSystem: SystemSummary | undefined = inspectedGame
    ? systems.find((s) => s.id === inspectedGame.systemId)
    : undefined;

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

  if (systems.length === 0 && systemsLoading) {
    return (
      <div className="h-full flex items-center justify-center p-8">
        <div className="flex flex-col items-center gap-3 text-center">
          <Loader2 className="w-7 h-7 text-indigo-400 animate-spin" />
          <p className="text-sm text-ink-secondary">Loading your ROM library...</p>
        </div>
      </div>
    );
  }

  if (systems.length === 0) {
    return <OnboardingWizard />;
  }

  return (
    <div className="p-6 lg:p-8 space-y-7 w-full">
      <OverviewHero
        visibleCount={visibleSystems.length}
        hasAnyLinkedFolder={systems.some((s) => Boolean(s.romFolder))}
        stats={stats}
        totalMatchedSize={totalMatchedSize}
        totalPartial={totalPartial}
        totalBadHash={totalBadHash}
        libraryMode={libraryMode}
        mainRomFolder={mainRomFolder}
        isScanning={isScanning}
        onImportFolder={() => void handleImportRomsFolder()}
        onConnectExternalFolders={() => setExternalFolderModalOpen(true)}
        onScanAll={() => void handleScanAll()}
      />

      {/* Continue Playing Shelf */}
      {recentGames.length > 0 && (
        <section className="space-y-3">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-sm font-semibold text-ink-primary">Continue Playing</h2>
            <button
              type="button"
              onClick={() => setActiveTab({ kind: "collection", builtIn: "recently_played" })}
              className="text-xs font-medium text-ink-muted hover:text-indigo-400 inline-flex items-center gap-1 transition-colors cursor-pointer"
            >
              All Recent
              <ArrowRight className="w-3.5 h-3.5" />
            </button>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-3.5">
            {recentGames.map((game) => (
              <div
                key={game.id}
                onClick={() => setInspectGameId(game.id)}
                className="group relative rounded-xl border border-border-subtle hover:border-border-strong bg-surface-card overflow-hidden transition-all cursor-pointer flex flex-col hover:-translate-y-0.5 hover:shadow-lg"
              >
                <div className="relative aspect-[3/4] flex flex-col items-center justify-center p-3 text-center bg-surface-elevated overflow-hidden">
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
                      <div className="absolute inset-x-0 bottom-0 h-20 bg-gradient-to-t from-black/85 via-black/35 to-transparent pointer-events-none" />
                      <span className="absolute inset-x-2.5 bottom-2 text-left text-[11px] font-semibold text-white line-clamp-2 drop-shadow pointer-events-none">
                        {game.name}
                      </span>
                    </>
                  )}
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
                      title="Play"
                      className="absolute top-2 right-2 px-2 py-1 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-[10px] font-semibold flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity cursor-pointer shadow-lg"
                    >
                      <Play className="w-2.5 h-2.5 fill-current" />
                      Play
                    </button>
                  )}
                </div>
                <div className="px-2.5 py-1.5 border-t border-border-subtle flex items-center justify-between gap-1 text-[10px] text-ink-muted">
                  <span className="truncate">{splitSystemName(game.systemName).consoleName}</span>
                  {(game.playTimeSecs ?? 0) > 0 && (
                    <span className="tabular-nums text-indigo-400 shrink-0">
                      {formatDuration(game.playTimeSecs)}
                    </span>
                  )}
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Consoles Section */}
      <section className="space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-3 min-w-0">
            <h2 className="text-sm font-semibold text-ink-primary shrink-0">
              Consoles ({filteredSystems.length})
            </h2>

            {manufacturers.length >= 2 && (
              <div className="flex flex-wrap items-center gap-1">
                <button
                  type="button"
                  onClick={() => setSelectedMfg("all")}
                  className={`px-2.5 py-1 rounded-full text-[11px] font-medium border transition-colors cursor-pointer ${
                    effectiveMfg === "all"
                      ? "bg-indigo-500/15 text-indigo-400 border-indigo-500/35"
                      : "bg-surface-card text-ink-secondary border-border-subtle hover:text-ink-primary"
                  }`}
                >
                  All
                </button>
                {manufacturers.map((mfg) => (
                  <button
                    key={mfg}
                    type="button"
                    onClick={() => setSelectedMfg(mfg)}
                    className={`px-2.5 py-1 rounded-full text-[11px] font-medium border transition-colors cursor-pointer ${
                      effectiveMfg === mfg
                        ? "bg-indigo-500/15 text-indigo-400 border-indigo-500/35"
                        : "bg-surface-card text-ink-secondary border-border-subtle hover:text-ink-primary"
                    }`}
                  >
                    {mfg}
                  </button>
                ))}
              </div>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="relative">
              <Search className="w-3.5 h-3.5 text-ink-muted absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                type="text"
                value={filterText}
                onChange={(e) => setFilterText(e.target.value)}
                placeholder="Filter consoles..."
                className="w-40 pl-8 pr-2.5 py-1.5 rounded-lg bg-surface-elevated border border-border-subtle text-xs text-ink-primary placeholder:text-ink-muted focus:outline-none focus:border-indigo-500"
              />
            </div>

            <button
              type="button"
              role="switch"
              aria-checked={oneG1rEnabled}
              onClick={() => void handleToggleOneG1r()}
              title="Track one preferred release per game (1G1R)"
              className={`px-2.5 py-1.5 rounded-lg border text-[11px] font-semibold transition-colors cursor-pointer ${
                oneG1rEnabled
                  ? "bg-emerald-500/12 text-emerald-500 border-emerald-500/30"
                  : "bg-surface-elevated text-ink-secondary hover:text-ink-primary border-border-subtle"
              }`}
            >
              1G1R {oneG1rEnabled ? "ON" : "OFF"}
            </button>

            <button
              type="button"
              role="switch"
              aria-checked={!showEmptyFolders}
              onClick={() => void handleToggleShowEmpty()}
              className={`px-2.5 py-1.5 rounded-lg border text-[11px] font-semibold transition-colors cursor-pointer ${
                !showEmptyFolders
                  ? "bg-indigo-500/12 text-indigo-400 border-indigo-500/30"
                  : "bg-surface-elevated text-ink-secondary hover:text-ink-primary border-border-subtle"
              }`}
            >
              {showEmptyFolders ? "All" : "My Systems"}
            </button>

            <div className="flex items-center rounded-lg bg-surface-elevated border border-border-subtle p-0.5 text-[11px]">
              {(
                [
                  { key: "name", label: "Name" },
                  { key: "pct", label: "%" },
                  { key: "total", label: "Games" },
                ] as const
              ).map((opt) => (
                <button
                  key={opt.key}
                  type="button"
                  onClick={() => setSortBy(opt.key)}
                  className={`px-2 py-1 rounded-md font-medium transition-colors cursor-pointer ${
                    sortBy === opt.key
                      ? "bg-surface-hover text-ink-primary"
                      : "text-ink-muted hover:text-ink-primary"
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>
        </div>

        <div className="grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-4">
          {filteredSystems.map((sys) => (
            <SystemCard
              key={sys.id}
              system={sys}
              isScanning={isScanning}
              onOpenSystem={(id) => setActiveTab({ kind: "system", systemId: id })}
              onLinkFolder={(id) => void handleLinkFolder(id)}
              onScanSystem={(id) => void handleScanSystem(id)}
              onDeleteSystem={handleDeleteSystem}
            />
          ))}
        </div>
      </section>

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
