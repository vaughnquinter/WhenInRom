import { useMemo, useState } from "react";
import { FolderSearch, Loader2, Search, Settings, Sparkles } from "lucide-react";
import {
  computeCollectionStats,
  filterVisibleSystems,
  sortSystems,
  type SystemSortKey,
} from "../../domain/systems";
import { useAppContext } from "../../state/context";
import { OverviewHero } from "./OverviewHero";
import { SystemCard } from "./SystemCard";

export function Overview() {
  const {
    systems,
    systemsLoading,
    showEmptyFolders,
    oneG1rEnabled,
    isScanning,
    handleToggleShowEmpty,
    handleToggleOneG1r,
    handlePickMainFolder,
    handleScanAll,
    setActiveTab,
    handleLoadSample,
    handleLinkFolder,
    handleScanSystem,
    handleDeleteSystem,
  } = useAppContext();

  const [filterText, setFilterText] = useState("");
  const [sortBy, setSortBy] = useState<SystemSortKey>("name");

  const visibleSystems = useMemo(
    () => filterVisibleSystems(systems, showEmptyFolders),
    [systems, showEmptyFolders]
  );

  const filteredSystems = useMemo(
    () => sortSystems(visibleSystems, sortBy, filterText),
    [visibleSystems, sortBy, filterText]
  );

  const stats = useMemo(
    () => computeCollectionStats(systems, visibleSystems),
    [systems, visibleSystems]
  );

  if (systems.length === 0 && systemsLoading) {
    return (
      <div className="h-full flex items-center justify-center p-8">
        <div className="flex flex-col items-center gap-3 text-center">
          <Loader2 className="w-7 h-7 text-indigo-400 animate-spin" />
          <p className="text-sm text-zinc-400">Loading your ROM collection...</p>
        </div>
      </div>
    );
  }

  if (systems.length === 0) {
    return (
      <div className="h-full flex items-center justify-center p-8">
        <div className="max-w-xl w-full rounded-2xl border border-zinc-800 bg-zinc-900/50 p-8 text-center space-y-6">
          <div className="w-14 h-14 mx-auto rounded-2xl bg-indigo-500/15 border border-indigo-500/30 flex items-center justify-center text-indigo-400">
            <Sparkles className="w-7 h-7" />
          </div>
          <div className="space-y-2">
            <h2 className="text-xl font-semibold text-zinc-100">Welcome to WhenInRom</h2>
            <p className="text-sm text-zinc-400 leading-relaxed">
              Point WhenInRom at your main ROMs folder to automatically detect system subfolders and
              download matching No-Intro &amp; Redump DATs, or preload/import DAT files manually.
            </p>
          </div>
          <div className="flex flex-wrap items-center justify-center gap-3 pt-2">
            <button
              onClick={() => void handlePickMainFolder()}
              className="px-4 py-2.5 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-sm font-medium flex items-center gap-2 transition-colors cursor-pointer"
            >
              <FolderSearch className="w-4 h-4" />
              Select Main ROMs Folder
            </button>
            <button
              onClick={() => setActiveTab({ kind: "settings" })}
              className="px-4 py-2.5 rounded-xl bg-zinc-800 hover:bg-zinc-700 text-zinc-200 text-sm font-medium flex items-center gap-2 transition-colors cursor-pointer"
            >
              <Settings className="w-4 h-4" />
              DAT Setup in Settings
            </button>
            <button
              onClick={() => void handleLoadSample()}
              className="px-4 py-2.5 rounded-xl bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-zinc-400 text-sm font-medium transition-colors cursor-pointer"
            >
              Load Sample
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="p-6 lg:p-8 space-y-6 w-full">
      <OverviewHero
        visibleCount={visibleSystems.length}
        hasAnyLinkedFolder={systems.some((s) => Boolean(s.romFolder))}
        stats={stats}
        oneG1rEnabled={oneG1rEnabled}
        showEmptyFolders={showEmptyFolders}
        isScanning={isScanning}
        onToggleOneG1r={() => void handleToggleOneG1r()}
        onToggleShowEmpty={() => void handleToggleShowEmpty()}
        onPickMainFolder={() => void handlePickMainFolder()}
        onScanAll={() => void handleScanAll()}
      />

      <div className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h3 className="text-sm font-semibold text-zinc-200">
            Systems ({filteredSystems.length})
          </h3>
          <div className="flex items-center gap-2">
            <div className="relative">
              <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                type="text"
                value={filterText}
                onChange={(e) => setFilterText(e.target.value)}
                placeholder="Filter systems..."
                className="w-44 pl-8 pr-2.5 py-1.5 rounded-lg bg-surface-elevated border border-border-subtle text-xs text-zinc-200 placeholder:text-zinc-500 focus:outline-none focus:border-indigo-500"
              />
            </div>
            <div className="flex items-center rounded-lg bg-surface-elevated border border-border-subtle p-0.5 text-[11px]">
              {(
                [
                  { key: "name", label: "Name" },
                  { key: "pct", label: "%" },
                  { key: "total", label: "ROMs" },
                ] as const
              ).map((opt) => (
                <button
                  key={opt.key}
                  type="button"
                  onClick={() => setSortBy(opt.key)}
                  className={`px-2 py-1 rounded-md font-medium transition-colors cursor-pointer ${
                    sortBy === opt.key
                      ? "bg-zinc-800 text-zinc-100"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>
        </div>

        <div className="grid grid-cols-[repeat(auto-fill,minmax(235px,1fr))] gap-4">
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
      </div>
    </div>
  );
}
