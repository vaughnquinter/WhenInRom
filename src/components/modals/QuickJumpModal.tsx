import { type KeyboardEvent, type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import {
  CornerDownLeft,
  FileWarning,
  Gamepad2,
  History,
  LayoutDashboard,
  ListTodo,
  Loader2,
  Search,
  Settings,
} from "lucide-react";
import { tauriApi } from "../../api/tauri";
import { formatPercent, getPercentColorClass } from "../../domain/formatters";
import { useDebouncedValue } from "../../hooks/useDebouncedValue";
import type { NavTab, RomEntryView, SystemSummary } from "../../types";

interface QuickJumpModalProps {
  open: boolean;
  systems: SystemSummary[];
  onClose: () => void;
  onSelectTab: (tab: NavTab) => void;
  onOpenActivity: () => void;
}

type JumpItem =
  | {
      id: string;
      kind: "nav";
      label: string;
      sublabel: string;
      icon: ReactNode;
      action: () => void;
    }
  | {
      id: string;
      kind: "system";
      system: SystemSummary;
      action: () => void;
    }
  | {
      id: string;
      kind: "rom";
      rom: RomEntryView;
      action: () => void;
    };

export function QuickJumpModal({
  open,
  systems,
  onClose,
  onSelectTab,
  onOpenActivity,
}: QuickJumpModalProps) {
  if (!open) return null;
  return (
    <QuickJumpModalContent
      systems={systems}
      onClose={onClose}
      onSelectTab={onSelectTab}
      onOpenActivity={onOpenActivity}
    />
  );
}

function QuickJumpModalContent({
  systems,
  onClose,
  onSelectTab,
  onOpenActivity,
}: Omit<QuickJumpModalProps, "open">) {
  const [query, setQuery] = useState("");
  const [searchState, setSearchState] = useState<{
    query: string;
    results: RomEntryView[];
  }>({
    query: "",
    results: [],
  });
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  const trimmedQuery = query.trim();
  const debouncedQuery = useDebouncedValue(trimmedQuery, 180);

  useEffect(() => {
    const raf = requestAnimationFrame(() => inputRef.current?.focus());
    return () => cancelAnimationFrame(raf);
  }, []);

  useEffect(() => {
    if (debouncedQuery.length < 2) return;
    let cancelled = false;
    tauriApi
      .searchAllRoms(debouncedQuery, 25)
      .then((res) => {
        if (!cancelled) {
          setSearchState({ query: debouncedQuery, results: res });
        }
      })
      .catch(() => {
        if (!cancelled) {
          setSearchState({ query: debouncedQuery, results: [] });
        }
      });

    return () => {
      cancelled = true;
    };
  }, [debouncedQuery]);

  const searchingRoms = debouncedQuery.length >= 2 && searchState.query !== debouncedQuery;
  const romResults = useMemo(
    () =>
      trimmedQuery.length >= 2 && searchState.query === debouncedQuery ? searchState.results : [],
    [trimmedQuery.length, searchState.query, searchState.results, debouncedQuery]
  );

  const items: JumpItem[] = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list: JumpItem[] = [];

    const navCandidates: JumpItem[] = [
      {
        id: "nav-overview",
        kind: "nav",
        label: "Overview",
        sublabel: "Collection dashboard & stats",
        icon: <LayoutDashboard className="w-4 h-4 text-indigo-400" />,
        action: () => {
          onSelectTab({ kind: "overview" });
          onClose();
        },
      },
      {
        id: "nav-missing",
        kind: "nav",
        label: "Missing Tracker",
        sublabel: "View all missing & mismatched ROMs",
        icon: <ListTodo className="w-4 h-4 text-amber-400" />,
        action: () => {
          onSelectTab({ kind: "missing" });
          onClose();
        },
      },
      {
        id: "nav-extras",
        kind: "nav",
        label: "Extras & Unmatched",
        sublabel: "Wrong system, duplicates, hacks, BIOS",
        icon: <FileWarning className="w-4 h-4 text-zinc-400" />,
        action: () => {
          onSelectTab({ kind: "extras" });
          onClose();
        },
      },
      {
        id: "nav-activity",
        kind: "nav",
        label: "Recent Activity",
        sublabel: "Scans, ingests & file operations log",
        icon: <History className="w-4 h-4 text-zinc-400" />,
        action: () => {
          onClose();
          onOpenActivity();
        },
      },
      {
        id: "nav-settings",
        kind: "nav",
        label: "Settings & Tools",
        sublabel: "DAT setup, 1G1R, 7-Zip, RetroAchievements",
        icon: <Settings className="w-4 h-4 text-zinc-400" />,
        action: () => {
          onSelectTab({ kind: "settings" });
          onClose();
        },
      },
    ];

    for (const nav of navCandidates) {
      if (
        !q ||
        (nav.kind === "nav" &&
          (nav.label.toLowerCase().includes(q) || nav.sublabel.toLowerCase().includes(q)))
      ) {
        list.push(nav);
      }
    }

    const matchingSystems = systems
      .filter((s) => !q || s.name.toLowerCase().includes(q))
      .slice(0, q ? 12 : 8);

    for (const sys of matchingSystems) {
      list.push({
        id: `sys-${sys.id}`,
        kind: "system",
        system: sys,
        action: () => {
          onSelectTab({ kind: "system", systemId: sys.id });
          onClose();
        },
      });
    }

    for (const rom of romResults) {
      list.push({
        id: `rom-${rom.id}`,
        kind: "rom",
        rom,
        action: () => {
          onSelectTab({
            kind: "system",
            systemId: rom.systemId,
            initialSearch: rom.gameName,
          });
          onClose();
        },
      });
    }

    return list;
  }, [query, systems, romResults, onSelectTab, onOpenActivity, onClose]);

  const activeIndex = items.length === 0 ? 0 : Math.min(selectedIndex, items.length - 1);

  const handleKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelectedIndex((i) => (items.length === 0 ? 0 : (i + 1) % items.length));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelectedIndex((i) => (items.length === 0 ? 0 : (i - 1 + items.length) % items.length));
    } else if (e.key === "Enter") {
      e.preventDefault();
      const target = items[activeIndex];
      if (target) target.action();
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-start justify-center pt-[12vh] p-4"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="w-full max-w-xl rounded-2xl border border-zinc-800 bg-zinc-950 shadow-2xl overflow-hidden flex flex-col max-h-[70vh]"
        onKeyDown={handleKeyDown}
      >
        <div className="px-4 py-3 border-b border-zinc-800 flex items-center gap-3">
          <Search className="w-4 h-4 text-zinc-400 shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelectedIndex(0);
            }}
            placeholder="Jump to system, view, or search ROMs by name / CRC..."
            className="flex-1 bg-transparent text-sm text-zinc-100 placeholder:text-zinc-500 focus:outline-none"
          />
          {searchingRoms && <Loader2 className="w-4 h-4 text-indigo-400 animate-spin shrink-0" />}
          <kbd className="px-1.5 py-0.5 rounded bg-zinc-900 border border-zinc-800 text-[10px] text-zinc-500">
            Esc
          </kbd>
        </div>

        <div className="flex-1 overflow-y-auto p-2 space-y-0.5">
          {items.length === 0 ? (
            <div className="py-10 text-center text-xs text-zinc-500">
              No matching views, systems, or ROMs.
            </div>
          ) : (
            items.map((item, idx) => {
              const active = idx === activeIndex;
              if (item.kind === "nav") {
                return (
                  <button
                    key={item.id}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={item.action}
                    className={`w-full px-3 py-2 rounded-xl text-left flex items-center justify-between gap-3 transition-colors cursor-pointer ${
                      active ? "bg-zinc-800/90" : "hover:bg-zinc-900"
                    }`}
                  >
                    <span className="flex items-center gap-2.5 min-w-0">
                      {item.icon}
                      <span className="min-w-0">
                        <span className="text-xs font-medium text-zinc-100 block">
                          {item.label}
                        </span>
                        <span className="text-[11px] text-zinc-500 block truncate">
                          {item.sublabel}
                        </span>
                      </span>
                    </span>
                    {active && <CornerDownLeft className="w-3.5 h-3.5 text-zinc-400 shrink-0" />}
                  </button>
                );
              }

              if (item.kind === "system") {
                const sys = item.system;
                const pct = formatPercent(sys.haveCount, sys.totalRoms, 1);
                return (
                  <button
                    key={item.id}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={item.action}
                    className={`w-full px-3 py-2 rounded-xl text-left flex items-center justify-between gap-3 transition-colors cursor-pointer ${
                      active ? "bg-zinc-800/90" : "hover:bg-zinc-900"
                    }`}
                  >
                    <span className="flex items-center gap-2.5 min-w-0">
                      <Gamepad2 className="w-4 h-4 text-indigo-400 shrink-0" />
                      <span className="min-w-0">
                        <span className="text-xs font-medium text-zinc-100 block truncate">
                          {sys.name}
                        </span>
                        <span className="text-[11px] text-zinc-500 block">
                          {sys.haveCount.toLocaleString()} / {sys.totalRoms.toLocaleString()}{" "}
                          verified
                        </span>
                      </span>
                    </span>
                    <span
                      className={`text-xs tabular-nums font-medium shrink-0 ${getPercentColorClass(
                        sys.haveCount,
                        sys.totalRoms
                      )}`}
                    >
                      {pct}%
                    </span>
                  </button>
                );
              }

              const rom = item.rom;
              const statusDot =
                rom.status === "have"
                  ? "bg-emerald-400"
                  : rom.status === "bad_hash"
                    ? "bg-rose-400"
                    : "bg-amber-400";
              return (
                <button
                  key={item.id}
                  onMouseEnter={() => setSelectedIndex(idx)}
                  onClick={item.action}
                  className={`w-full px-3 py-2 rounded-xl text-left flex items-center justify-between gap-3 transition-colors cursor-pointer ${
                    active ? "bg-zinc-800/90" : "hover:bg-zinc-900"
                  }`}
                >
                  <span className="flex items-center gap-2.5 min-w-0">
                    <span className={`w-2 h-2 rounded-full shrink-0 ${statusDot}`} />
                    <span className="min-w-0">
                      <span className="text-xs font-medium text-zinc-100 block truncate">
                        {rom.gameName}
                      </span>
                      <span className="text-[11px] text-zinc-500 block truncate">
                        {rom.systemName} · {rom.region}
                        {rom.crc ? ` · ${rom.crc.toUpperCase()}` : ""}
                      </span>
                    </span>
                  </span>
                  <span className="text-[10px] uppercase tracking-wider text-zinc-500 shrink-0">
                    ROM
                  </span>
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
