import { useMemo } from "react";
import { FileWarning, HeartPulse, ListTodo } from "lucide-react";
import { filterVisibleSystems } from "../../domain/systems";
import { useAppContext } from "../../state/context";
import { ExtrasView } from "../extras/ExtrasView";
import { MissingTracker } from "../missing/MissingTracker";

interface LibraryHealthViewProps {
  activeSubtab: "missing" | "extras";
  extraCategory?: string;
}

export function LibraryHealthView({ activeSubtab, extraCategory }: LibraryHealthViewProps) {
  const { systems, showEmptyFolders, setActiveTab, ensureExtrasLoaded } = useAppContext();

  const visibleSystems = useMemo(
    () => filterVisibleSystems(systems, showEmptyFolders),
    [systems, showEmptyFolders]
  );

  const totalMissing = useMemo(
    () => visibleSystems.reduce((acc, s) => acc + s.missingCount + s.badHashCount, 0),
    [visibleSystems]
  );
  const totalExtras = useMemo(() => systems.reduce((acc, s) => acc + s.extraCount, 0), [systems]);

  return (
    <div className="h-full flex flex-col">
      <header className="px-6 py-4 border-b border-border-subtle bg-surface-elevated/60 flex flex-wrap items-center justify-between gap-4 shrink-0">
        <div className="flex items-center gap-3 min-w-0">
          <div className="w-10 h-10 rounded-xl border border-border-subtle bg-amber-500/12 flex items-center justify-center shrink-0">
            <HeartPulse className="w-5 h-5 text-amber-500" />
          </div>
          <div className="min-w-0">
            <h2 className="text-lg font-semibold tracking-tight text-ink-primary truncate">
              Library Health
            </h2>
            <p className="text-[11px] text-ink-muted truncate">
              Track missing ROMs, hash mismatches, duplicates, and unmatched files
            </p>
          </div>
        </div>

        <div className="flex items-center gap-1 rounded-xl bg-surface-base border border-border-subtle p-1 text-xs">
          <button
            type="button"
            onClick={() => setActiveTab({ kind: "missing" })}
            className={`px-3 py-1.5 rounded-lg font-medium flex items-center gap-2 transition-colors cursor-pointer ${
              activeSubtab === "missing"
                ? "bg-surface-hover text-ink-primary"
                : "text-ink-secondary hover:text-ink-primary"
            }`}
          >
            <ListTodo className="w-3.5 h-3.5" />
            <span>Missing &amp; Mismatches</span>
            {totalMissing > 0 && (
              <span className="px-1.5 py-0.25 rounded-full bg-amber-500/15 text-amber-500 text-[10px] font-semibold tabular-nums">
                {totalMissing.toLocaleString()}
              </span>
            )}
          </button>

          <button
            type="button"
            onClick={() => {
              ensureExtrasLoaded();
              setActiveTab({ kind: "extras", category: "all" });
            }}
            className={`px-3 py-1.5 rounded-lg font-medium flex items-center gap-2 transition-colors cursor-pointer ${
              activeSubtab === "extras"
                ? "bg-surface-hover text-ink-primary"
                : "text-ink-secondary hover:text-ink-primary"
            }`}
          >
            <FileWarning className="w-3.5 h-3.5" />
            <span>Extra Files</span>
            {totalExtras > 0 && (
              <span className="px-1.5 py-0.25 rounded-full bg-surface-card border border-border-subtle text-ink-secondary text-[10px] font-semibold tabular-nums">
                {totalExtras.toLocaleString()}
              </span>
            )}
          </button>
        </div>
      </header>

      <div className="flex-1 min-h-0 overflow-hidden">
        {activeSubtab === "missing" ? (
          <MissingTracker embedded />
        ) : (
          <ExtrasView activeCategory={extraCategory ?? "all"} embedded />
        )}
      </div>
    </div>
  );
}
