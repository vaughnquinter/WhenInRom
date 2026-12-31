import { type ReactNode, useEffect, useMemo, useState } from "react";
import {
  Bookmark,
  ChevronDown,
  ChevronRight,
  Folder,
  FolderOpen,
  HeartPulse,
  Layers,
  LayoutGrid,
  List,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
} from "lucide-react";
import { tauriApi } from "../../api/tauri";
import { formatPercent } from "../../domain/formatters";
import { filterVisibleSystems, groupByManufacturer, splitSystemName } from "../../domain/systems";
import { useLocalStorageState } from "../../hooks/useLocalStorageState";
import { useSidebarResize } from "../../hooks/useSidebarResize";
import { useAppContext } from "../../state/context";
import type { LibraryCountsView } from "../../types";
import { ConsoleIcon } from "../common/ConsoleIcon";

export function Sidebar() {
  const { systems, activeTab, showEmptyFolders, refreshKey, setActiveTab, ensureExtrasLoaded } =
    useAppContext();

  const [libCounts, setLibCounts] = useState<LibraryCountsView | null>(null);
  const [collapsed, setCollapsed] = useLocalStorageState<boolean>(
    "wheninrom.sidebar.collapsed",
    false
  );
  const [groupByMaker, setGroupByMaker] = useLocalStorageState<boolean>(
    "wheninrom.sidebar.groupByMaker",
    false
  );
  const [expandedMfgs, setExpandedMfgs] = useLocalStorageState<Record<string, boolean>>(
    "wheninrom.sidebar.expandedMfgs",
    {}
  );

  const { width, isResizing, handleResizeStart, handleResizeReset } = useSidebarResize();

  useEffect(() => {
    let active = true;
    if (typeof tauriApi.getLibraryCounts !== "function") {
      return () => {
        active = false;
      };
    }
    void tauriApi
      .getLibraryCounts()
      .then((counts) => {
        if (active) setLibCounts(counts);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [refreshKey]);

  const visibleSystems = useMemo(
    () => filterVisibleSystems(systems, showEmptyFolders),
    [systems, showEmptyFolders]
  );

  const flatSystems = useMemo(
    () =>
      visibleSystems
        .map((sys) => ({ sys, consoleName: splitSystemName(sys.name).consoleName }))
        .sort((a, b) => a.consoleName.localeCompare(b.consoleName)),
    [visibleSystems]
  );

  const manufacturerGroups = useMemo(() => groupByManufacturer(visibleSystems), [visibleSystems]);

  const totalActionableIssues = useMemo(
    () => visibleSystems.reduce((acc, s) => acc + s.badHashCount + s.extraCount, 0),
    [visibleSystems]
  );
  const totalMissing = useMemo(
    () => visibleSystems.reduce((acc, s) => acc + s.missingCount, 0),
    [visibleSystems]
  );

  const collectionsCount = useMemo(() => {
    if (!libCounts) return 0;
    return libCounts.favorites + libCounts.playNext;
  }, [libCounts]);

  const isHealthActive = activeTab.kind === "missing" || activeTab.kind === "extras";
  const isCollectionsActive = activeTab.kind === "collection";

  const toggleMfg = (mfg: string, currentlyExpanded: boolean) => {
    setExpandedMfgs((prev) => ({
      ...prev,
      [mfg]: !currentlyExpanded,
    }));
  };

  return (
    <aside
      style={{ width: collapsed ? "60px" : `${width}px` }}
      className="relative shrink-0 border-r border-border-subtle bg-surface-elevated/85 flex flex-col h-full select-none transition-[width] duration-150"
    >
      <div className={`flex-1 overflow-y-auto py-3 space-y-5 ${collapsed ? "px-1.5" : "px-2.5"}`}>
        {/* Primary Navigation */}
        <nav className="space-y-0.5" aria-label="Primary navigation">
          <NavButton
            collapsed={collapsed}
            active={activeTab.kind === "overview"}
            onClick={() => setActiveTab({ kind: "overview" })}
            icon={<LayoutGrid className="w-4 h-4 shrink-0" />}
            label="Library"
          />
          <NavButton
            collapsed={collapsed}
            active={isCollectionsActive}
            onClick={() => {
              if (!isCollectionsActive) {
                setActiveTab({ kind: "collection", builtIn: "favorites" });
              }
            }}
            icon={<Bookmark className="w-4 h-4 shrink-0" />}
            label="Collections"
            badge={collectionsCount > 0 ? collectionsCount.toLocaleString() : undefined}
          />
          <NavButton
            collapsed={collapsed}
            active={isHealthActive}
            onClick={() => {
              if (activeTab.kind === "extras") {
                ensureExtrasLoaded();
              } else {
                setActiveTab({ kind: "missing" });
              }
            }}
            icon={<HeartPulse className="w-4 h-4 shrink-0" />}
            label="Library Health"
            badge={
              totalActionableIssues > 0
                ? totalActionableIssues.toLocaleString()
                : totalMissing > 0
                  ? totalMissing.toLocaleString()
                  : undefined
            }
            badgeTone={totalActionableIssues > 0 ? "amber" : "neutral"}
          />
        </nav>

        {/* Consoles List */}
        <div className="space-y-1.5">
          {!collapsed && (
            <div className="px-2.5 flex items-center justify-between gap-1.5">
              <span className="text-[10px] font-semibold uppercase tracking-wider text-ink-muted truncate">
                Consoles ({visibleSystems.length})
              </span>
              <button
                type="button"
                onClick={() => setGroupByMaker((v) => !v)}
                title={groupByMaker ? "Switch to flat list" : "Group by manufacturer"}
                className="p-1 rounded-md text-ink-muted hover:text-ink-primary hover:bg-surface-hover transition-colors cursor-pointer"
              >
                {groupByMaker ? (
                  <List className="w-3.5 h-3.5" />
                ) : (
                  <Layers className="w-3.5 h-3.5" />
                )}
              </button>
            </div>
          )}

          {collapsed && <div className="mx-2 border-t border-border-subtle" />}

          {visibleSystems.length === 0 ? (
            !collapsed && (
              <div className="px-2.5 py-3 text-xs text-ink-muted">
                {systems.length === 0 ? "No consoles loaded yet." : "All linked folders are empty."}
              </div>
            )
          ) : collapsed ? (
            <div className="space-y-1 flex flex-col items-center">
              {flatSystems.map(({ sys, consoleName }) => {
                const isSelected = activeTab.kind === "system" && activeTab.systemId === sys.id;
                return (
                  <button
                    key={sys.id}
                    type="button"
                    onClick={() =>
                      setActiveTab({ kind: "system", systemId: sys.id, subcategory: "all" })
                    }
                    title={`${consoleName} — ${sys.haveCount.toLocaleString()}/${sys.totalRoms.toLocaleString()} owned`}
                    className={`relative w-10 h-10 rounded-xl flex items-center justify-center transition-colors cursor-pointer ${
                      isSelected
                        ? "bg-indigo-500/15 text-ink-primary"
                        : "text-ink-secondary hover:bg-surface-hover hover:text-ink-primary"
                    }`}
                  >
                    {isSelected && (
                      <span className="absolute left-0 top-2 bottom-2 w-0.5 rounded-r bg-indigo-500" />
                    )}
                    <ConsoleIcon
                      systemName={sys.name}
                      catalogId={sys.catalogId}
                      className="w-5 h-5"
                    />
                  </button>
                );
              })}
            </div>
          ) : groupByMaker ? (
            <div className="space-y-1">
              {manufacturerGroups.map(({ manufacturer, items }) => {
                const hasSelectedSystem =
                  activeTab.kind === "system" && items.some((i) => i.sys.id === activeTab.systemId);
                const isMfgExpanded = expandedMfgs[manufacturer] ?? hasSelectedSystem;
                return (
                  <div key={manufacturer} className="space-y-0.5">
                    <button
                      type="button"
                      onClick={() => toggleMfg(manufacturer, isMfgExpanded)}
                      className={`w-full px-2 py-1.5 rounded-lg flex items-center justify-between gap-2 text-xs transition-colors cursor-pointer ${
                        hasSelectedSystem
                          ? "text-ink-primary bg-surface-hover/70"
                          : "text-ink-secondary hover:bg-surface-hover hover:text-ink-primary"
                      }`}
                    >
                      <span className="flex items-center gap-1.5 min-w-0">
                        {isMfgExpanded ? (
                          <ChevronDown className="w-3.5 h-3.5 text-ink-muted shrink-0" />
                        ) : (
                          <ChevronRight className="w-3.5 h-3.5 text-ink-muted shrink-0" />
                        )}
                        {isMfgExpanded ? (
                          <FolderOpen className="w-3.5 h-3.5 text-indigo-400 shrink-0" />
                        ) : (
                          <Folder className="w-3.5 h-3.5 text-ink-muted shrink-0" />
                        )}
                        <span className="font-semibold truncate">{manufacturer}</span>
                      </span>
                      <span className="text-[10px] text-ink-muted tabular-nums shrink-0">
                        {items.length}
                      </span>
                    </button>

                    {isMfgExpanded && (
                      <div className="ml-3 pl-2 border-l border-border-subtle space-y-0.5">
                        {items.map(({ sys, consoleName }) => (
                          <ConsoleRow
                            key={sys.id}
                            sys={sys}
                            consoleName={consoleName}
                            selected={activeTab.kind === "system" && activeTab.systemId === sys.id}
                            onClick={() =>
                              setActiveTab({
                                kind: "system",
                                systemId: sys.id,
                                subcategory: "all",
                              })
                            }
                          />
                        ))}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="space-y-0.5">
              {flatSystems.map(({ sys, consoleName }) => (
                <ConsoleRow
                  key={sys.id}
                  sys={sys}
                  consoleName={consoleName}
                  selected={activeTab.kind === "system" && activeTab.systemId === sys.id}
                  onClick={() =>
                    setActiveTab({
                      kind: "system",
                      systemId: sys.id,
                      subcategory: "all",
                    })
                  }
                />
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Footer */}
      <div
        className={`border-t border-border-subtle space-y-0.5 ${
          collapsed ? "p-1.5 flex flex-col items-center" : "p-2.5"
        }`}
      >
        <NavButton
          collapsed={collapsed}
          active={activeTab.kind === "settings"}
          onClick={() => setActiveTab({ kind: "settings" })}
          icon={<Settings className="w-4 h-4 shrink-0" />}
          label="Settings"
        />
        <button
          type="button"
          onClick={() => setCollapsed((v) => !v)}
          title={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          className={`rounded-lg text-xs font-medium text-ink-muted hover:text-ink-primary hover:bg-surface-hover transition-colors cursor-pointer flex items-center ${
            collapsed ? "w-10 h-9 justify-center" : "w-full px-2.5 py-2 gap-2.5"
          }`}
        >
          {collapsed ? (
            <PanelLeftOpen className="w-4 h-4 shrink-0" />
          ) : (
            <>
              <PanelLeftClose className="w-4 h-4 shrink-0" />
              <span>Collapse</span>
            </>
          )}
        </button>
      </div>

      {!collapsed && (
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize sidebar"
          title="Drag to resize sidebar (double-click to reset)"
          onMouseDown={handleResizeStart}
          onDoubleClick={handleResizeReset}
          className={`absolute top-0 right-0 bottom-0 w-1.5 -mr-0.5 cursor-col-resize z-20 transition-colors ${
            isResizing ? "bg-indigo-500/70" : "hover:bg-indigo-500/40"
          }`}
        />
      )}
    </aside>
  );
}

function ConsoleRow({
  sys,
  consoleName,
  selected,
  onClick,
}: {
  sys: {
    id: number;
    name: string;
    catalogId?: string | null;
    haveCount: number;
    totalRoms: number;
  };
  consoleName: string;
  selected: boolean;
  onClick: () => void;
}) {
  const pct = Number(formatPercent(sys.haveCount, sys.totalRoms, 0)) || 0;
  return (
    <button
      type="button"
      onClick={onClick}
      className={`group relative w-full px-2 py-1.5 rounded-lg text-left overflow-hidden transition-colors cursor-pointer ${
        selected
          ? "bg-indigo-500/15 text-ink-primary"
          : "text-ink-secondary hover:bg-surface-hover hover:text-ink-primary"
      }`}
    >
      {selected && (
        <span className="absolute left-0 top-1.5 bottom-1.5 w-0.5 rounded-r bg-indigo-500" />
      )}
      <div className="flex items-center justify-between gap-2">
        <span className="min-w-0 flex items-center gap-2">
          <ConsoleIcon
            systemName={sys.name}
            catalogId={sys.catalogId}
            className="w-4 h-4 shrink-0"
          />
          <span className="text-xs font-medium truncate" title={sys.name}>
            {consoleName}
          </span>
        </span>
        {sys.haveCount > 0 && (
          <span className="text-[10px] tabular-nums text-ink-muted shrink-0">
            {sys.haveCount.toLocaleString()}
          </span>
        )}
      </div>
      <div
        className={`mt-1 h-[2px] w-full rounded-full bg-surface-hover overflow-hidden transition-opacity ${
          selected ? "opacity-100" : "opacity-0 group-hover:opacity-100"
        }`}
      >
        <div
          className="h-full bg-emerald-500/80 transition-all"
          style={{ width: `${Math.min(100, Math.max(0, pct))}%` }}
        />
      </div>
    </button>
  );
}

function NavButton({
  collapsed,
  active,
  onClick,
  icon,
  label,
  badge,
  badgeTone = "neutral",
}: {
  collapsed: boolean;
  active: boolean;
  onClick: () => void;
  icon: ReactNode;
  label: string;
  badge?: string;
  badgeTone?: "amber" | "neutral";
}) {
  if (collapsed) {
    return (
      <button
        type="button"
        onClick={onClick}
        title={badge ? `${label} (${badge})` : label}
        className={`relative w-10 h-10 mx-auto rounded-xl flex items-center justify-center transition-colors cursor-pointer ${
          active
            ? "bg-indigo-500/15 text-ink-primary"
            : "text-ink-secondary hover:bg-surface-hover hover:text-ink-primary"
        }`}
      >
        {active && (
          <span className="absolute left-0 top-2 bottom-2 w-0.5 rounded-r bg-indigo-500" />
        )}
        {icon}
        {badge && badgeTone === "amber" && (
          <span className="absolute top-2 right-2 w-1.5 h-1.5 rounded-full bg-amber-500" />
        )}
      </button>
    );
  }

  return (
    <button
      type="button"
      onClick={onClick}
      className={`relative w-full px-2.5 py-2 rounded-lg text-xs font-medium flex items-center justify-between gap-2 transition-colors cursor-pointer ${
        active
          ? "bg-surface-hover text-ink-primary"
          : "text-ink-secondary hover:bg-surface-hover/70 hover:text-ink-primary"
      }`}
    >
      {active && <span className="absolute left-0 top-2 bottom-2 w-0.5 rounded-r bg-indigo-500" />}
      <span className="flex items-center gap-2.5 min-w-0">
        {icon}
        <span className="truncate">{label}</span>
      </span>
      {badge && (
        <span
          className={`px-1.5 py-0.5 rounded-md text-[10px] tabular-nums font-semibold shrink-0 ${
            badgeTone === "amber"
              ? "bg-amber-500/15 text-amber-500"
              : "bg-surface-card text-ink-muted border border-border-subtle"
          }`}
        >
          {badge}
        </span>
      )}
    </button>
  );
}
