import { useEffect, useState } from "react";
import { CheckCircle2, History, Loader2, RotateCcw, Trash2, XCircle } from "lucide-react";
import { parseAppError, tauriApi } from "../../api/tauri";
import type { ActivityEntry, FileOpBatchView, JobSnapshot } from "../../types";
import { Drawer } from "../common/Drawer";

interface JobQueueDrawerProps {
  open: boolean;
  onClose: () => void;
  jobs: JobSnapshot[];
  onCancelJob: (jobId: string) => void;
  onClearCompletedJobs: () => void;
  onUndoSuccess: () => void;
  onToast: (message: string, tone: "success" | "info" | "error") => void;
}

export function JobQueueDrawer({
  open,
  onClose,
  jobs,
  onCancelJob,
  onClearCompletedJobs,
  onUndoSuccess,
  onToast,
}: JobQueueDrawerProps) {
  return (
    <Drawer
      open={open}
      onClose={onClose}
      title="Jobs, Undo & Activity"
      subtitle="Live background queue, rollback journal, and history"
      widthClass="w-full max-w-lg"
    >
      {open && (
        <JobQueueDrawerContent
          jobs={jobs}
          onCancelJob={onCancelJob}
          onClearCompletedJobs={onClearCompletedJobs}
          onUndoSuccess={onUndoSuccess}
          onToast={onToast}
        />
      )}
    </Drawer>
  );
}

function JobQueueDrawerContent({
  jobs,
  onCancelJob,
  onClearCompletedJobs,
  onUndoSuccess,
  onToast,
}: Omit<JobQueueDrawerProps, "open" | "onClose">) {
  const [tab, setTab] = useState<"jobs" | "undo">("jobs");
  const [batches, setBatches] = useState<FileOpBatchView[]>([]);
  const [activity, setActivity] = useState<ActivityEntry[]>([]);
  const [undoingId, setUndoingId] = useState<number | null>(null);
  const [reloadTick, setReloadTick] = useState(0);

  useEffect(() => {
    let active = true;
    void Promise.all([tauriApi.getFileOpBatches(40), tauriApi.getActivityLog(60)])
      .then(([b, a]) => {
        if (!active) return;
        setBatches(b);
        setActivity(a);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [reloadTick]);

  const handleUndo = async (batch: FileOpBatchView) => {
    setUndoingId(batch.id);
    try {
      const res = await tauriApi.undoFileOpBatch(batch.id);
      onToast(
        `Undo ${batch.action}: ${res.reverted} reverted, ${res.skipped} skipped, ${res.failed} failed`,
        res.failed > 0 ? "info" : "success"
      );
      setReloadTick((t) => t + 1);
      onUndoSuccess();
    } catch (e) {
      onToast(parseAppError(e).message, "error");
    } finally {
      setUndoingId(null);
    }
  };

  const handleClearLog = async () => {
    try {
      await tauriApi.clearActivityLog();
      setActivity([]);
    } catch (e) {
      onToast(parseAppError(e).message, "error");
    }
  };

  const activeCount = jobs.filter((j) => j.status === "running" || j.status === "queued").length;

  return (
    <div className="flex flex-col h-full">
      <div className="px-5 pt-3 pb-2 border-b border-border-subtle flex items-center justify-between gap-2">
        <div className="flex items-center gap-1 rounded-lg bg-surface-base p-0.5 border border-border-subtle text-xs">
          <button
            type="button"
            onClick={() => setTab("jobs")}
            className={`px-3 py-1 rounded-md font-medium transition-colors cursor-pointer ${
              tab === "jobs"
                ? "bg-surface-hover text-ink-primary"
                : "text-ink-muted hover:text-ink-primary"
            }`}
          >
            Jobs ({jobs.length})
          </button>
          <button
            type="button"
            onClick={() => setTab("undo")}
            className={`px-3 py-1 rounded-md font-medium transition-colors cursor-pointer ${
              tab === "undo"
                ? "bg-surface-hover text-ink-primary"
                : "text-ink-muted hover:text-ink-primary"
            }`}
          >
            Undo &amp; Activity
          </button>
        </div>

        {tab === "jobs" && jobs.length > activeCount && (
          <button
            type="button"
            onClick={onClearCompletedJobs}
            className="text-[11px] text-ink-muted hover:text-ink-primary cursor-pointer"
          >
            Clear finished
          </button>
        )}
        {tab === "undo" && activity.length > 0 && (
          <button
            type="button"
            onClick={() => void handleClearLog()}
            className="text-[11px] text-ink-muted hover:text-rose-400 flex items-center gap-1 cursor-pointer"
          >
            <Trash2 className="w-3 h-3" />
            Clear log
          </button>
        )}
      </div>

      <div className="flex-1 overflow-y-auto p-5 space-y-4">
        {tab === "jobs" ? (
          jobs.length === 0 ? (
            <div className="py-16 text-center text-xs text-ink-muted">
              No background jobs yet. Scans, DAT refreshes, ingests, and conversions appear here.
            </div>
          ) : (
            jobs.map((job) => {
              const pct =
                job.total > 0 ? Math.min(100, Math.round((job.current / job.total) * 100)) : 0;
              return (
                <div
                  key={job.id}
                  className="rounded-xl border border-border-subtle bg-surface-card p-3.5 space-y-2"
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        {job.status === "running" && (
                          <Loader2 className="w-3.5 h-3.5 text-indigo-400 animate-spin shrink-0" />
                        )}
                        {job.status === "completed" && (
                          <CheckCircle2 className="w-3.5 h-3.5 text-emerald-500 shrink-0" />
                        )}
                        {(job.status === "failed" || job.status === "cancelled") && (
                          <XCircle className="w-3.5 h-3.5 text-rose-400 shrink-0" />
                        )}
                        <span className="text-xs font-semibold text-ink-primary truncate">
                          {job.title}
                        </span>
                      </div>
                      <p className="text-[11px] text-ink-muted mt-0.5 truncate font-mono">
                        {job.currentItem || job.phase}
                      </p>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <span className="text-[10px] uppercase tracking-wider px-1.5 py-0.5 rounded bg-surface-hover text-ink-secondary font-medium">
                        {job.status}
                      </span>
                      {job.cancellable && job.status === "running" && (
                        <button
                          type="button"
                          onClick={() => onCancelJob(job.id)}
                          className="px-2 py-0.5 rounded bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/30 text-rose-400 text-[10px] font-medium cursor-pointer"
                        >
                          Cancel
                        </button>
                      )}
                    </div>
                  </div>
                  {job.status === "running" && (
                    <div className="h-1.5 rounded-full bg-surface-hover overflow-hidden">
                      <div
                        className={`h-full bg-indigo-500 transition-all ${
                          job.total === 0 ? "animate-pulse w-1/3" : ""
                        }`}
                        style={job.total > 0 ? { width: `${pct}%` } : undefined}
                      />
                    </div>
                  )}
                  {job.error && <p className="text-[11px] text-rose-400">{job.error}</p>}
                </div>
              );
            })
          )
        ) : (
          <div className="space-y-6">
            <section className="space-y-2.5">
              <h4 className="text-[11px] font-semibold uppercase tracking-wider text-ink-muted">
                Undo Journal ({batches.length})
              </h4>
              {batches.length === 0 ? (
                <p className="text-xs text-ink-muted py-4">
                  No recorded file operations yet. Renames, moves, organizes, and ingests can be
                  rolled back here.
                </p>
              ) : (
                batches.map((b) => (
                  <div
                    key={b.id}
                    className="rounded-xl border border-border-subtle bg-surface-card p-3 flex items-center justify-between gap-3"
                  >
                    <div className="min-w-0">
                      <p className="text-xs font-medium text-ink-primary truncate">{b.summary}</p>
                      <p className="text-[11px] text-ink-muted mt-0.5">
                        {b.action} · {b.entryCount} item(s) · {b.status}
                      </p>
                    </div>
                    {b.canUndo ? (
                      <button
                        type="button"
                        disabled={undoingId === b.id}
                        onClick={() => void handleUndo(b)}
                        className="px-2.5 py-1 rounded-lg bg-indigo-500/15 hover:bg-indigo-500/25 border border-indigo-500/30 text-indigo-400 text-[11px] font-semibold flex items-center gap-1 shrink-0 cursor-pointer disabled:opacity-50"
                      >
                        <RotateCcw className="w-3 h-3" />
                        {undoingId === b.id ? "Undoing..." : "Undo"}
                      </button>
                    ) : (
                      <span className="text-[10px] text-ink-muted uppercase tracking-wider shrink-0">
                        {b.status}
                      </span>
                    )}
                  </div>
                ))
              )}
            </section>

            <section className="space-y-2">
              <h4 className="text-[11px] font-semibold uppercase tracking-wider text-ink-muted flex items-center gap-1.5">
                <History className="w-3 h-3" />
                Recent Activity
              </h4>
              {activity.length === 0 ? (
                <p className="text-xs text-ink-muted py-2">No activity logged yet.</p>
              ) : (
                activity.map((entry) => (
                  <div
                    key={entry.id}
                    className="py-2 border-b border-border-subtle last:border-b-0 flex items-start justify-between gap-2 text-xs"
                  >
                    <div className="min-w-0">
                      <p className="font-medium text-ink-primary truncate">{entry.summary}</p>
                      {entry.details && (
                        <p className="text-[11px] text-ink-muted truncate">{entry.details}</p>
                      )}
                    </div>
                    <span className="text-[10px] text-ink-muted shrink-0 uppercase">
                      {entry.kind}
                    </span>
                  </div>
                ))
              )}
            </section>
          </div>
        )}
      </div>
    </div>
  );
}
