import { useEffect, useRef, useState } from "react";
import {
  LayoutDashboard,
  ListTodo,
  FileWarning,
  Settings,
  HardDrive,
  ChevronRight,
  ChevronDown,
  Globe,
  Tag,
  Folder,
  FolderOpen,
  History,
} from "lucide-react";
import { formatPercent, getPercentColorClass } from "../api";
import type { SystemSummary } from "../types";

const SIDEBAR_WIDTH_STORAGE_KEY = "wheninrom.sidebar.width";
const DEFAULT_SIDEBAR_WIDTH = 272;
const MIN_SIDEBAR_WIDTH = 220;
const MAX_SIDEBAR_WIDTH = 520;

function splitSystemName(name: string): {
  manufacturer: string;
  consoleName: string;
} {
  const idx = name.indexOf(" - ");
  if (idx > 0) {
    const manufacturer = name.slice(0, idx).trim();
    const consoleName = name.slice(idx + 3).trim();
    if (manufacturer && consoleName) {
      return { manufacturer, consoleName };
    }
  }
  return { manufacturer: "Other", consoleName: name.trim() };
}

export type NavTab =
  | { kind: "overview" }
  | { kind: "missing" }
  | { kind: "extras"; category?: string }
  | { kind: "settings" }
  | { kind: "system"; systemId: number; subcategory?: string };

const EXTRA_SUBCATEGORIES = [
  { key: "wrong_system", label: "Wrong System" },
  { key: "duplicate", label: "Duplicates" },
  { key: "hack", label: "Hacks & Trans" },
  { key: "disc_compressed", label: "Compressed Discs" },
  { key: "homebrew", label: "Homebrew" },
  { key: "bios", label: "BIOS" },
  { key: "prototype", label: "Prototypes" },
  { key: "unidentified", label: "Unidentified" },
];

interface SidebarProps {
  systems: SystemSummary[];
  extraCounts: Record<string, number>;
  activeTab: NavTab;
  showEmptyFolders: boolean;
  onSelectTab: (tab: NavTab) => void;
  onOpenActivity: () => void;
}

export function Sidebar({
  systems,
  extraCounts,
  activeTab,
  showEmptyFolders,
  onSelectTab,
  onOpenActivity,
}: SidebarProps) {
  const [expandedIds, setExpandedIds] = useState<Record<number, boolean>>(() => {
    try {
      const raw = localStorage.getItem("wheninrom.sidebar.expandedSystems");
      return raw ? (JSON.parse(raw) as Record<number, boolean>) : {};
    } catch {
      return {};
    }
  });
  const [expandedMfgs, setExpandedMfgs] = useState<Record<string, boolean>>(() => {
    try {
      const raw = localStorage.getItem("wheninrom.sidebar.expandedMfgs");
      return raw ? (JSON.parse(raw) as Record<string, boolean>) : {};
    } catch {
      return {};
    }
  });
  const [extrasExpanded, setExtrasExpanded] = useState<boolean | null>(null);
  const [width, setWidth] = useState<number>(() => {
    try {
      const raw = localStorage.getItem(SIDEBAR_WIDTH_STORAGE_KEY);
      if (raw !== null) {
        const parsed = Number(raw);
        if (Number.isFinite(parsed)) {
          return Math.min(MAX_SIDEBAR_WIDTH, Math.max(MIN_SIDEBAR_WIDTH, parsed));
        }
      }
    } catch {
      // Ignore storage errors
    }
    return DEFAULT_SIDEBAR_WIDTH;
  });
  const [isResizing, setIsResizing] = useState(false);
  const dragRef = useRef<{ startX: number; startWidth: number } | null>(null);
  const widthRef = useRef(width);
  widthRef.current = width;

  useEffect(() => {
    if (!isResizing) return;
    document.body.style.cursor = "col-resize";
    document.body.style.userSelect = "none";

    const handleMouseMove = (e: MouseEvent) => {
      if (!dragRef.current) return;
      const next = Math.min(
        MAX_SIDEBAR_WIDTH,
        Math.max(
          MIN_SIDEBAR_WIDTH,
          dragRef.current.startWidth + (e.clientX - dragRef.current.startX)
        )
      );
      setWidth(next);
    };

    const handleMouseUp = () => {
      setIsResizing(false);
      dragRef.current = null;
      try {
        localStorage.setItem(
          SIDEBAR_WIDTH_STORAGE_KEY,
          String(widthRef.current)
        );
      } catch {
        // Ignore storage errors
      }
    };

    window.addEventListener("mousemove", handleMouseMove);
    window.addEventListener("mouseup", handleMouseUp);
    return () => {
      window.removeEventListener("mousemove", handleMouseMove);
      window.removeEventListener("mouseup", handleMouseUp);
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
    };
  }, [isResizing]);

  const handleResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    dragRef.current = { startX: e.clientX, startWidth: width };
    setIsResizing(true);
  };

  const handleResizeReset = () => {
    setWidth(DEFAULT_SIDEBAR_WIDTH);
    try {
      localStorage.setItem(
        SIDEBAR_WIDTH_STORAGE_KEY,
        String(DEFAULT_SIDEBAR_WIDTH)
      );
    } catch {
      // Ignore storage errors
    }
  };

  const visibleSystems = showEmptyFolders
    ? systems
    : systems.filter(
        (s) => !s.romFolder || s.folderHasFiles || s.haveCount > 0
      );

  const totalMissing = visibleSystems.reduce(
    (acc, s) => acc + s.missingCount + s.badHashCount,
    0
  );
  const totalExtras = systems.reduce((acc, s) => acc + s.extraCount, 0);
  const populatedExtraCats = EXTRA_SUBCATEGORIES.filter(
    (c) => (extraCounts[c.key] ?? 0) > 0
  );
  const isExtrasExpanded = extrasExpanded ?? activeTab.kind === "extras";
  const isExtrasSelected = activeTab.kind === "extras";
  const isExtrasAllActive =
    isExtrasSelected && (!activeTab.category || activeTab.category === "all");

  const toggleExpand = (systemId: number) => {
    setExpandedIds((prev) => {
      const next = {
        ...prev,
        [systemId]: !(prev[systemId] ?? false),
      };
      try {
        localStorage.setItem(
          "wheninrom.sidebar.expandedSystems",
          JSON.stringify(next)
        );
      } catch {
        // Ignore storage errors
      }
      return next;
    });
  };

  const toggleMfg = (mfg: string, currentlyExpanded: boolean) => {
    setExpandedMfgs((prev) => {
      const next = {
        ...prev,
        [mfg]: !currentlyExpanded,
      };
      try {
        localStorage.setItem(
          "wheninrom.sidebar.expandedMfgs",
          JSON.stringify(next)
        );
      } catch {
        // Ignore storage errors
      }
      return next;
    });
  };

  const manufacturerGroups = (() => {
    const map = new Map<
      string,
      { sys: SystemSummary; consoleName: string }[]
    >();
    for (const sys of visibleSystems) {
      const { manufacturer, consoleName } = splitSystemName(sys.name);
      const list = map.get(manufacturer) ?? [];
      list.push({ sys, consoleName });
      map.set(manufacturer, list);
    }
    return Array.from(map.entries())
      .sort(([a], [b]) => {
        if (a === "Other") return 1;
        if (b === "Other") return -1;
        return a.localeCompare(b);
      })
      .map(([manufacturer, items]) => ({
        manufacturer,
        items: items.sort((a, b) =>
          a.consoleName.localeCompare(b.consoleName)
        ),
      }));
  })();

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
            onClick={() => onSelectTab({ kind: "overview" })}
            icon={<LayoutDashboard className="w-4 h-4" />}
            label="Overview"
          />
          <NavButton
            active={activeTab.kind === "missing"}
            onClick={() => onSelectTab({ kind: "missing" })}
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
                  onClick={() => setExtrasExpanded(!isExtrasExpanded)}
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
                  setExtrasExpanded(true);
                  onSelectTab({ kind: "extras", category: "all" });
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
                  const isCatActive =
                    isExtrasSelected && activeTab.category === cat.key;
                  return (
                    <button
                      key={cat.key}
                      onClick={() =>
                        onSelectTab({ kind: "extras", category: cat.key })
                      }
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
                  activeTab.kind === "system" &&
                  items.some((i) => i.sys.id === activeTab.systemId);
                const isMfgExpanded =
                  expandedMfgs[manufacturer] ?? hasSelectedSystem;
                const mfgTotal = items.reduce(
                  (acc, i) => acc + i.sys.totalRoms,
                  0
                );
                const mfgHave = items.reduce(
                  (acc, i) => acc + i.sys.haveCount,
                  0
                );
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
                        <span className="font-semibold truncate">
                          {manufacturer}
                        </span>
                        <span className="text-[10px] text-zinc-500 shrink-0">
                          ({items.length})
                        </span>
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
                          const pctStr = formatPercent(
                            sys.haveCount,
                            sys.totalRoms,
                            2
                          );
                          const isSelectedSystem =
                            activeTab.kind === "system" &&
                            activeTab.systemId === sys.id;
                          const isAllActive =
                            isSelectedSystem &&
                            (!activeTab.subcategory ||
                              activeTab.subcategory === "all");
                          const hasSubs = sys.subcategories.length > 0;
                          const isExpanded =
                            expandedIds[sys.id] ?? isSelectedSystem;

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
                                    onSelectTab({
                                      kind: "system",
                                      systemId: sys.id,
                                      subcategory: "all",
                                    });
                                  }}
                                  className="flex-1 min-w-0 py-1.5 pr-2 text-left flex items-center justify-between gap-2 cursor-pointer"
                                >
                                  <div className="min-w-0 flex items-center gap-1.5">
                                    <HardDrive className="w-3 h-3 shrink-0 text-zinc-500" />
                                    <span
                                      className="text-xs font-medium truncate"
                                      title={sys.name}
                                    >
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
                                      isSelectedSystem &&
                                      activeTab.subcategory === sub.key;
                                    const subPctStr = formatPercent(
                                      sub.haveCount,
                                      sub.totalRoms,
                                      2
                                    );
                                    return (
                                      <button
                                        key={sub.key}
                                        onClick={() =>
                                          onSelectTab({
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
                                          <span className="truncate">
                                            {sub.label}
                                          </span>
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
          onClick={onOpenActivity}
          icon={<History className="w-4 h-4" />}
          label="Recent Activity"
        />
        <NavButton
          active={activeTab.kind === "settings"}
          onClick={() => onSelectTab({ kind: "settings" })}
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
  icon: React.ReactNode;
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
            badgeTone === "amber"
              ? "bg-amber-500/15 text-amber-300"
              : "bg-zinc-800 text-zinc-400"
          }`}
        >
          {badge}
        </span>
      )}
    </button>
  );
}
