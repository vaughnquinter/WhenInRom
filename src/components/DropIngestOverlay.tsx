import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  FolderInput,
  HelpCircle,
  Loader2,
  UploadCloud,
  X,
} from "lucide-react";
import type { IngestProgress, IngestResult } from "../types";

interface DropIngestOverlayProps {
  isDragging: boolean;
  ingesting: boolean;
  progress: IngestProgress | null;
  result: IngestResult | null;
  onCloseResult: () => void;
}

export function DropIngestOverlay({
  isDragging,
  ingesting,
  progress,
  result,
  onCloseResult,
}: DropIngestOverlayProps) {
  if (!isDragging && !ingesting && !result) return null;

  if (isDragging && !ingesting) {
    return (
      <div className="fixed inset-0 z-50 bg-zinc-950/85 backdrop-blur-sm flex items-center justify-center p-8 pointer-events-none">
        <div className="w-full max-w-xl rounded-3xl border-2 border-dashed border-indigo-500/70 bg-indigo-950/25 p-12 text-center space-y-4 shadow-2xl">
          <div className="w-16 h-16 mx-auto rounded-2xl bg-indigo-500/20 border border-indigo-400/30 flex items-center justify-center text-indigo-300">
            <UploadCloud className="w-8 h-8" />
          </div>
          <div className="space-y-1.5">
            <h3 className="text-lg font-semibold text-zinc-100">
              Drop ROM Files or Folders
            </h3>
            <p className="text-xs text-zinc-300 leading-relaxed">
              Romulation will hash, identify, and move matching ROMs into their
              linked system folders automatically. Unmatched files are left
              untouched.
            </p>
          </div>
        </div>
      </div>
    );
  }

  if (ingesting) {
    const total = progress?.total ?? 0;
    const current = progress?.current ?? 0;
    const pct = total > 0 ? Math.min(100, Math.round((current / total) * 100)) : 0;

    return (
      <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-6">
        <div className="w-full max-w-md rounded-2xl border border-zinc-800 bg-zinc-950 p-6 space-y-5 shadow-2xl">
          <div className="flex items-center gap-3">
            <div className="w-10 h-10 rounded-xl bg-indigo-500/15 border border-indigo-500/30 flex items-center justify-center text-indigo-400 shrink-0">
              <Loader2 className="w-5 h-5 animate-spin" />
            </div>
            <div className="min-w-0">
              <h3 className="text-sm font-semibold text-zinc-100">
                Scanning &amp; Sorting Dropped ROMs
              </h3>
              <p className="text-xs text-zinc-400 capitalize mt-0.5">
                {progress?.phase ?? "preparing"}
                {total > 0 ? ` · ${current.toLocaleString()} / ${total.toLocaleString()}` : ""}
              </p>
            </div>
          </div>

          <div className="space-y-2">
            <div className="h-2 w-full rounded-full bg-zinc-800 overflow-hidden">
              <div
                className={`h-full bg-indigo-500 transition-all duration-200 ${
                  total === 0 ? "animate-pulse w-1/3" : ""
                }`}
                style={total > 0 ? { width: `${pct}%` } : undefined}
              />
            </div>
            <p className="text-[11px] font-mono text-zinc-400 truncate">
              {progress?.currentFile || "Preparing..."}
            </p>
          </div>
        </div>
      </div>
    );
  }

  if (!result) return null;

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-6">
      <div className="w-full max-w-2xl max-h-[82vh] rounded-2xl border border-zinc-800 bg-zinc-950 flex flex-col shadow-2xl">
        <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between gap-4">
          <div>
            <h3 className="text-base font-semibold text-zinc-100">
              Drop &amp; Sort Complete
            </h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Processed {result.totalFiles.toLocaleString()} candidate file
              {result.totalFiles === 1 ? "" : "s"}
            </p>
          </div>
          <button
            onClick={onCloseResult}
            className="p-1.5 rounded-lg text-zinc-400 hover:text-zinc-200 hover:bg-zinc-900 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-6 space-y-4">
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 font-medium">
              <FolderInput className="w-3.5 h-3.5" />
              {result.movedCount} moved
            </span>
            {result.skippedCount > 0 && (
              <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-amber-500/15 text-amber-300 border border-amber-500/30 font-medium">
                <AlertTriangle className="w-3.5 h-3.5" />
                {result.skippedCount} skipped
              </span>
            )}
            {result.unmatchedCount > 0 && (
              <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-zinc-800 text-zinc-300 border border-zinc-700 font-medium">
                <HelpCircle className="w-3.5 h-3.5" />
                {result.unmatchedCount} unmatched
              </span>
            )}
          </div>

          {result.items.length === 0 ? (
            <div className="py-10 text-center text-xs text-zinc-500">
              No supported ROM files were found in the dropped items.
            </div>
          ) : (
            <div className="rounded-xl border border-zinc-800 divide-y divide-zinc-800/60 overflow-hidden">
              {result.items.slice(0, 200).map((item, idx) => (
                <div key={idx} className="px-4 py-2.5 text-xs space-y-1">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-medium text-zinc-200 truncate">
                      {item.gameName ?? item.fileName}
                    </span>
                    <span
                      className={`text-[10px] font-medium px-2 py-0.5 rounded-full shrink-0 ${
                        item.status === "moved"
                          ? "bg-emerald-500/15 text-emerald-300"
                          : item.status === "already_placed"
                            ? "bg-indigo-500/15 text-indigo-300"
                            : item.status === "error"
                              ? "bg-rose-500/15 text-rose-300"
                              : "bg-zinc-800 text-zinc-400"
                      }`}
                    >
                      {item.status === "moved"
                        ? "Moved"
                        : item.status === "already_placed"
                          ? "Already Placed"
                          : item.status === "skipped"
                            ? "Skipped"
                            : item.status === "error"
                              ? "Error"
                              : "Unmatched"}
                    </span>
                  </div>
                  <div className="flex items-center gap-2 text-[11px] text-zinc-400 min-w-0">
                    <span className="truncate font-mono">{item.fileName}</span>
                    {item.systemName && (
                      <>
                        <ArrowRight className="w-3 h-3 shrink-0 text-zinc-600" />
                        <span className="truncate text-indigo-300">
                          {item.systemName}
                        </span>
                      </>
                    )}
                    {item.reason && (
                      <span className="text-zinc-500 truncate ml-auto">
                        {item.reason}
                      </span>
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="px-6 py-4 border-t border-zinc-800 flex items-center justify-end">
          <button
            onClick={onCloseResult}
            className="px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium flex items-center gap-1.5 cursor-pointer"
          >
            <CheckCircle2 className="w-3.5 h-3.5" />
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
