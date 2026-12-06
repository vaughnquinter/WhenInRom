import { type ReactNode, useMemo, useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  FileWarning,
  Folder,
  FolderOpen,
  Globe,
  HardDrive,
  History,
  LayoutDashboard,
  ListTodo,
  Settings,
  Tag,
} from "lucide-react";
import { EXTRA_CATEGORIES } from "../../domain/extras";
import { formatPercent, getPercentColorClass } from "../../domain/formatters";
import { filterVisibleSystems, groupByManufacturer } from "../../domain/systems";
import { useLocalStorageState } from "../../hooks/useLocalStorageState";
import { useSidebarResize } from "../../hooks/useSidebarResize";
import { useAppContext } from "../../state/context";

export function Sidebar() {
  const {
    systems,
    extraCounts,
    ensureExtrasLoaded,
    activeTab,
    showEmptyFolders,
    setActiveTab,
    setActivityOpen,
  } = useAppContext();

  const [expandedIds, setExpandedIds] = useLocalStorageState<Record<number, boolean>>(
    "wheninrom.sidebar.expandedSystems",
    {}
  );
  const [expandedMfgs, setExpandedMfgs] = useLocalStorageState<Record<string, boolean>>(
    "wheninrom.sidebar.expandedMfgs",
    {}
  );
  const [extrasExpanded, setExtrasExpanded] = useState<boolean | null>(null);

  const { width, isResizing, handleResizeStart, handleResizeReset } = useSidebarResize();

  const visibleSystems = useMemo(
    () => filterVisibleSystems(systems, showEmptyFolders),
    [systems, showEmptyFolders]
  );

  const totalMissing = useMemo(
    () => visibleSystems.reduce((acc, s) => acc + s.missingCount + s.badHashCount, 0),
    [visibleSystems]
  );

  const totalExtras = useMemo(() => systems.reduce((acc, s) => acc + s.extraCount, 0), [systems]);

  const populatedExtraCats = useMemo(
    () => EXTRA_CATEGORIES.filter((c) => (extraCounts[c.key] ?? 0) > 0),
    [extraCounts]
  );

  const manufacturerGroups = useMemo(() => groupByManufacturer(visibleSystems), [visibleSystems]);

  const isExtrasExpanded = extrasExpanded ?? activeTab.kind === "extras";
  const isExtrasSelected = activeTab.kind === "extras";
  const isExtrasAllActive =
    isExtrasSelected && (!activeTab.category || activeTab.category === "all");

  const toggleExpand = (systemId: number) => {
    setExpandedIds((prev) => ({
      ...prev,
      [systemId]: !(prev[systemId] ?? false),
    }));
  };

  const toggleMfg = (mfg: string, currentlyExpanded: boolean) => {
    setExpandedMfgs((prev) => ({
      ...prev,
      [mfg]: !currentlyExpanded,
    }));
  };

  return (
    <aside
      style={{ width: `${width}px` }}
      className="relative shrink-0 border-r border-border-subtle bg-surface-elevated/60 flex flex-col h-full select-none"
    >
      {/* Navigation */}
      <div className="flex-1 overflow-y-auto px-3 py-3 space-y-6">
        <div className="space-y-1">
          <NavButton
            active={activeTab.kind === "overview"}
            onClick={() => setActiveTab({ kind: "overview" })}
            icon={<LayoutDashboard className="w-4 h-4" />}
            label="Overview"
          />
          <NavButton
            active={activeTab.kind === "missing"}
            onClick={() => setActiveTab({ kind: "missing" })}
            icon={<ListTodo className="w-4 h-4" />}
            label="What I Need"
            badge={totalMissing > 0 ? totalMissing.toLocaleString() : undefined}
            badgeTone="amber"
          />
          <div className="space-y-0.5">
            <div
              className={`w-full rounded-lg transition-colors flex items-center gap-1 ${
                isExtrasAllActive
                  ? "bg-zinc-800/90 text-zinc-100"
                  : isExtrasSelected
                    ? "bg-zinc-900/80 text-zinc-200"
                    : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-200"
              }`}
            >
              {populatedExtraCats.length > 0 ? (
                <button
                  onClick={() => {
                    ensureExtrasLoaded();
                    setExtrasExpanded(!isExtrasExpanded);
                  }}
                  className="p-1.5 pl-2 text-zinc-500 hover:text-zinc-300 cursor-pointer shrink-0"
                  title={isExtrasExpanded ? "Collapse" : "Expand"}
                >
                  {isExtrasExpanded ? (
                    <ChevronDown className="w-3.5 h-3.5" />
                  ) : (
                    <ChevronRight className="w-3.5 h-3.5" />
                  )}
                </button>
              ) : (
                <span className="w-6 shrink-0" />
              )}

              <button
                onClick={() => {
                  ensureExtrasLoaded();
                  setExtrasExpanded(true);
                  setActiveTab({ kind: "extras", category: "all" });
                }}
                className="flex-1 min-w-0 py-2 pr-2.5 text-left text-xs font-medium flex items-center justify-between gap-2 cursor-pointer"
              >
                <span className="flex items-center gap-2.5 min-w-0 truncate">
                  <FileWarning className="w-4 h-4 shrink-0" />
                  <span className="truncate">Extra Files</span>
                </span>
                {totalExtras > 0 && (
                  <span className="px-1.5 py-0.5 rounded-md text-[10px] tabular-nums font-semibold bg-zinc-800 text-zinc-400 shrink-0">
                    {totalExtras.toLocaleString()}
                  </span>
                )}
              </button>
            </div>

            {populatedExtraCats.length > 0 && isExtrasExpanded && (
              <div className="ml-5 pl-2.5 border-l border-zinc-800/80 space-y-0.5 py-0.5">
                {populatedExtraCats.map((cat) => {
                  const count = extraCounts[cat.key] ?? 0;
                  const isCatActive = isExtrasSelected && activeTab.category === cat.key;
                  return (
                    <button
                      key={cat.key}
                      onClick={() => setActiveTab({ kind: "extras", category: cat.key })}
                      className={`w-full px-2 py-1.5 rounded-md text-[11px] flex items-center justify-between gap-2 transition-colors cursor-pointer ${
                        isCatActive
                          ? "bg-indigo-500/15 text-indigo-300 font-medium"
                          : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-200"
                      }`}
                    >
                      <span className="flex items-center gap-1.5 min-w-0 truncate">
                        <Tag className="w-3 h-3 shrink-0 text-zinc-500" />
                        <span className="truncate">{cat.label}</span>
                      </span>
                      <span className="text-[10px] tabular-nums text-zinc-500 shrink-0">
                        {count.toLocaleString()}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        </div>

        {/* Systems List */}
        <div>
          <div className="px-2.5 mb-2 flex items-center justify-between gap-1.5">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-zinc-500 truncate">
              Systems ({visibleSystems.length})
            </span>
          </div>

          {visibleSystems.length === 0 ? (
            <div className="px-2.5 py-3 text-xs text-zinc-600">
              {systems.length === 0
                ? "No DATs imported yet."
                : "All linked folders are empty. Toggle 'All' in Overview to show them."}
            </div>
          ) : (
            <div className="space-y-1.5">
              {manufacturerGroups.map(({ manufacturer, items }) => {
                const hasSelectedSystem =
                  activeTab.kind === "system" && items.some((i) => i.sys.id === activeTab.systemId);
                const isMfgExpanded = expandedMfgs[manufacturer] ?? hasSelectedSystem;
                const mfgTotal = items.reduce((acc, i) => acc + i.sys.totalRoms, 0);
                const mfgHave = items.reduce((acc, i) => acc + i.sys.haveCount, 0);
                const mfgPct = formatPercent(mfgHave, mfgTotal, 1);

                return (
                  <div key={manufacturer} className="space-y-0.5">
                    <button
                      onClick={() => toggleMfg(manufacturer, isMfgExpanded)}
                      className={`w-full px-2 py-1.5 rounded-lg flex items-center justify-between gap-2 text-xs transition-colors cursor-pointer ${
                        hasSelectedSystem
                          ? "text-zinc-100 bg-zinc-900/60"
                          : "text-zinc-300 hover:bg-zinc-900 hover:text-zinc-100"
                      }`}
                    >
                      <span className="flex items-center gap-1.5 min-w-0">
                        {isMfgExpanded ? (
                          <ChevronDown className="w-3.5 h-3.5 text-zinc-500 shrink-0" />
                        ) : (
                          <ChevronRight className="w-3.5 h-3.5 text-zinc-500 shrink-0" />
                        )}
                        {isMfgExpanded ? (
                          <FolderOpen className="w-3.5 h-3.5 text-indigo-400/80 shrink-0" />
                        ) : (
                          <Folder className="w-3.5 h-3.5 text-zinc-500 shrink-0" />
                        )}
                        <span className="font-semibold truncate">{manufacturer}</span>
                        <span className="text-[10px] text-zinc-500 shrink-0">({items.length})</span>
                      </span>
                      <span
                        className={`text-[10px] tabular-nums font-medium shrink-0 ${getPercentColorClass(
                          mfgHave,
                          mfgTotal
                        )}`}
                      >
                        {mfgPct}%
                      </span>
                    </button>

                    {isMfgExpanded && (
                      <div className="ml-3.5 pl-2 border-l border-zinc-800/80 space-y-0.5">
                        {items.map(({ sys, consoleName }) => {
                          const pctStr = formatPercent(sys.haveCount, sys.totalRoms, 2);
                          const isSelectedSystem =
                            activeTab.kind === "system" && activeTab.systemId === sys.id;
                          const isAllActive =
                            isSelectedSystem &&
                            (!activeTab.subcategory || activeTab.subcategory === "all");
                          const hasSubs = sys.subcategories.length > 0;
                          const isExpanded = expandedIds[sys.id] ?? isSelectedSystem;

                          return (
                            <div key={sys.id} className="space-y-0.5">
                              <div
                                className={`w-full rounded-lg transition-colors flex items-center gap-1 ${
                                  isAllActive
                                    ? "bg-zinc-800/90 text-zinc-100"
                                    : isSelectedSystem
                                      ? "bg-zinc-900/80 text-zinc-200"
                                      : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-200"
                                }`}
                              >
                                {hasSubs ? (
                                  <button
                                    onClick={() => toggleExpand(sys.id)}
                                    className="p-1.5 pl-1.5 text-zinc-500 hover:text-zinc-300 cursor-pointer shrink-0"
                                    title={isExpanded ? "Collapse" : "Expand"}
                                  >
                                    {isExpanded ? (
                                      <ChevronDown className="w-3 h-3" />
                                    ) : (
                                      <ChevronRight className="w-3 h-3" />
                                    )}
                                  </button>
                                ) : (
                                  <span className="w-5 shrink-0" />
                                )}

                                <button
                                  onClick={() => {
                                    setExpandedIds((prev) => ({
                                      ...prev,
                                      [sys.id]: true,
                                    }));
                                    setActiveTab({
                                      kind: "system",
                                      systemId: sys.id,
                                      subcategory: "all",
                                    });
                                  }}
                                  className="flex-1 min-w-0 py-1.5 pr-2 text-left flex items-center justify-between gap-2 cursor-pointer"
                                >
                                  <div className="min-w-0 flex items-center gap-1.5">
                                    <HardDrive className="w-3 h-3 shrink-0 text-zinc-500" />
                                    <span className="text-xs font-medium truncate" title={sys.name}>
                                      {consoleName}
                                    </span>
                                  </div>
                                  <span
                                    className={`text-[11px] tabular-nums shrink-0 font-medium ${getPercentColorClass(
                                      sys.haveCount,
                                      sys.totalRoms
                                    )}`}
                                  >
                                    {pctStr}%
                                  </span>
                                </button>
                              </div>

                              {hasSubs && isExpanded && (
                                <div className="ml-4 pl-2 border-l border-zinc-800/80 space-y-0.5 py-0.5">
                                  {sys.subcategories.map((sub) => {
                                    const isSubActive =
                                      isSelectedSystem && activeTab.subcategory === sub.key;
                                    const subPctStr = formatPercent(
                                      sub.haveCount,
                                      sub.totalRoms,
                                      2
                                    );
                                    return (
                                      <button
                                        key={sub.key}
                                        onClick={() =>
                                          setActiveTab({
                                            kind: "system",
                                            systemId: sys.id,
                                            subcategory: sub.key,
                                          })
                                        }
                                        className={`w-full px-2 py-1 rounded-md text-[11px] flex items-center justify-between gap-2 transition-colors cursor-pointer ${
                                          isSubActive
                                            ? "bg-indigo-500/15 text-indigo-300 font-medium"
                                            : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-200"
                                        }`}
                                      >
                                        <span className="flex items-center gap-1.5 min-w-0 truncate">
                                          <Globe className="w-3 h-3 shrink-0 text-zinc-500" />
                                          <span className="truncate">{sub.label}</span>
                                        </span>
                                        <span className="flex items-center gap-1.5 shrink-0 tabular-nums">
                                          <span className="text-[10px] text-zinc-500">
                                            {sub.haveCount}/{sub.totalRoms}
                                          </span>
                                          <span
                                            className={`text-[10px] font-medium ${getPercentColorClass(
                                              sub.haveCount,
                                              sub.totalRoms
                                            )}`}
                                          >
                                            {subPctStr}%
                                          </span>
                                        </span>
                                      </button>
                                    );
                                  })}
                                </div>
                              )}
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>

      {/* Footer Settings & Activity */}
      <div className="p-3 border-t border-zinc-800/80 space-y-1">
        <NavButton
          active={false}
          onClick={() => setActivityOpen(true)}
          icon={<History className="w-4 h-4" />}
          label="Recent Activity"
        />
        <NavButton
          active={activeTab.kind === "settings"}
          onClick={() => setActiveTab({ kind: "settings" })}
          icon={<Settings className="w-4 h-4" />}
          label="Settings & Tools"
        />
      </div>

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
    </aside>
  );
}

function NavButton({
  active,
  onClick,
  icon,
  label,
  badge,
  badgeTone = "zinc",
}: {
  active: boolean;
  onClick: () => void;
  icon: ReactNode;
  label: string;
  badge?: string;
  badgeTone?: "amber" | "zinc";
}) {
  return (
    <button
      onClick={onClick}
      className={`w-full px-2.5 py-2 rounded-lg text-xs font-medium flex items-center justify-between transition-colors cursor-pointer ${
        active
          ? "bg-zinc-800/90 text-zinc-100"
          : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-200"
      }`}
    >
      <span className="flex items-center gap-2.5">
        {icon}
        {label}
      </span>
      {badge && (
        <span
          className={`px-1.5 py-0.5 rounded-md text-[10px] tabular-nums font-semibold ${
            badgeTone === "amber" ? "bg-amber-500/15 text-amber-300" : "bg-zinc-800 text-zinc-400"
          }`}
        >
          {badge}
        </span>
      )}
    </button>
  );
}
