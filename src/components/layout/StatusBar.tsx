import { Activity, Loader2, X } from "lucide-react";
import { formatBytes } from "../../domain/formatters";
import type { JobSnapshot, SystemSummary } from "../../types";

interface StatusBarProps {
  systems: SystemSummary[];
  activeJobs: JobSnapshot[];
  onCancelJob: (jobId: string) => void;
  onOpenDrawer: () => void;
}

export function StatusBar({ systems, activeJobs, onCancelJob, onOpenDrawer }: StatusBarProps) {
  const totalGames = systems.reduce((acc, s) => acc + s.totalRoms, 0);
  const totalHave = systems.reduce((acc, s) => acc + s.haveCount, 0);
  const totalMatchedBytes = systems.reduce((acc, s) => acc + (s.matchedSize ?? 0), 0);

  const primaryJob = activeJobs[0] ?? null;
  const pct =
    primaryJob && primaryJob.total > 0
      ? Math.min(100, Math.round((primaryJob.current / primaryJob.total) * 100))
      : 0;

  return (
    <footer className="h-7 shrink-0 bg-surface-elevated border-t border-border-subtle px-3 flex items-center justify-between gap-3 text-[11px] text-ink-secondary select-none">
      <div className="flex items-center gap-2 min-w-0 flex-1">
        {primaryJob ? (
          <div className="flex items-center gap-2 min-w-0">
            <Loader2 className="w-3 h-3 text-indigo-400 animate-spin shrink-0" />
            <span className="font-medium text-ink-primary truncate">{primaryJob.title}</span>
            <span className="uppercase tracking-wider text-[10px] px-1.5 py-0.25 rounded bg-indigo-500/15 text-indigo-400 border border-indigo-500/30 shrink-0">
              {primaryJob.phase}
            </span>
            <div className="w-24 h-1.5 rounded-full bg-surface-hover overflow-hidden shrink-0">
              <div
                className={`h-full bg-indigo-500 transition-all duration-150 ${
                  primaryJob.total === 0 ? "animate-pulse w-1/3" : ""
                }`}
                style={primaryJob.total > 0 ? { width: `${pct}%` } : undefined}
              />
            </div>
            <span className="tabular-nums text-ink-muted shrink-0">
              {primaryJob.total > 0
                ? `${primaryJob.current.toLocaleString()}/${primaryJob.total.toLocaleString()} (${pct}%)`
                : "..."}
            </span>
            {primaryJob.cancellable && (
              <button
                type="button"
                onClick={() => onCancelJob(primaryJob.id)}
                className="p-0.5 rounded hover:bg-rose-500/15 text-ink-muted hover:text-rose-400 cursor-pointer shrink-0"
                title="Cancel job"
              >
                <X className="w-3 h-3" />
              </button>
            )}
          </div>
        ) : (
          <button
            type="button"
            onClick={onOpenDrawer}
            className="flex items-center gap-1.5 text-ink-muted hover:text-ink-primary transition-colors cursor-pointer"
          >
            <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 shrink-0" />
            <span>Ready</span>
          </button>
        )}
      </div>

      <div className="hidden sm:flex items-center gap-2 text-ink-muted tabular-nums shrink-0">
        <span>{systems.length} consoles</span>
        <span>·</span>
        <span>
          {totalHave.toLocaleString()} / {totalGames.toLocaleString()} owned
        </span>
        {totalMatchedBytes > 0 && (
          <>
            <span>·</span>
            <span>{formatBytes(totalMatchedBytes)}</span>
          </>
        )}
      </div>

      <button
        type="button"
        onClick={onOpenDrawer}
        className="px-2 py-0.5 rounded-md hover:bg-surface-hover text-ink-secondary hover:text-ink-primary flex items-center gap-1.5 transition-colors cursor-pointer shrink-0"
      >
        <Activity className="w-3 h-3 text-indigo-400" />
        <span>Jobs &amp; Undo</span>
        {activeJobs.length > 0 && (
          <span className="px-1 rounded bg-indigo-500 text-white text-[10px] font-semibold tabular-nums">
            {activeJobs.length}
          </span>
        )}
      </button>
    </footer>
  );
}
