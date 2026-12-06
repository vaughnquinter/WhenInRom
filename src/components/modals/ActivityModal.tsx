import { useEffect, useState } from "react";
import { AlertCircle, History, Loader2, Trash2, X } from "lucide-react";
import { parseAppError, tauriApi } from "../../api/tauri";
import { formatEpoch } from "../../domain/formatters";
import type { ActivityEntry } from "../../types";

interface ActivityModalProps {
  open: boolean;
  onClose: () => void;
}

export function ActivityModal({ open, onClose }: ActivityModalProps) {
  if (!open) return null;
  return <ActivityModalContent onClose={onClose} />;
}

function ActivityModalContent({ onClose }: { onClose: () => void }) {
  const [state, setState] = useState<{
    loaded: boolean;
    entries: ActivityEntry[];
    error: string | null;
  }>({
    loaded: false,
    entries: [],
    error: null,
  });

  useEffect(() => {
    let active = true;
    tauriApi
      .getActivityLog(100)
      .then((entries) => {
        if (active) setState({ loaded: true, entries, error: null });
      })
      .catch((e) => {
        if (active) {
          setState({
            loaded: true,
            entries: [],
            error: parseAppError(e).message,
          });
        }
      });
    return () => {
      active = false;
    };
  }, []);

  const handleClear = async () => {
    try {
      await tauriApi.clearActivityLog();
      setState({ loaded: true, entries: [], error: null });
    } catch (e) {
      setState((prev) => ({
        ...prev,
        error: parseAppError(e).message,
      }));
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="w-full max-w-2xl max-h-[80vh] rounded-2xl border border-zinc-800 bg-zinc-950 shadow-2xl flex flex-col overflow-hidden">
        <div className="px-5 py-4 border-b border-zinc-800 flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-lg bg-indigo-500/15 text-indigo-400 border border-indigo-500/30 flex items-center justify-center">
              <History className="w-4 h-4" />
            </div>
            <div>
              <h3 className="text-sm font-semibold text-zinc-100">Recent Activity</h3>
              <p className="text-[11px] text-zinc-500">
                Scans, drag-and-drop ingests, and file operations
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            {state.entries.length > 0 && (
              <button
                onClick={() => void handleClear()}
                className="px-2.5 py-1.5 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-[11px] font-medium text-zinc-400 hover:text-rose-300 flex items-center gap-1.5 transition-colors cursor-pointer"
              >
                <Trash2 className="w-3.5 h-3.5" />
                Clear
              </button>
            )}
            <button
              onClick={onClose}
              className="p-1.5 rounded-lg text-zinc-400 hover:text-zinc-200 hover:bg-zinc-900 cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto p-4 space-y-2">
          {state.error && (
            <div className="px-3.5 py-2.5 rounded-xl bg-rose-950/70 border border-rose-800/60 text-rose-200 text-xs flex items-center gap-2">
              <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
              <span>{state.error}</span>
            </div>
          )}

          {!state.loaded ? (
            <div className="py-12 flex items-center justify-center gap-2 text-xs text-zinc-400">
              <Loader2 className="w-4 h-4 animate-spin text-indigo-400" />
              Loading activity log...
            </div>
          ) : state.entries.length === 0 ? (
            <div className="py-12 text-center text-xs text-zinc-500">No activity recorded yet.</div>
          ) : (
            state.entries.map((entry) => {
              const badgeClass =
                entry.kind === "file_op"
                  ? "bg-amber-500/15 text-amber-300 border-amber-500/30"
                  : entry.kind === "ingest"
                    ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                    : "bg-indigo-500/15 text-indigo-300 border-indigo-500/30";
              return (
                <div
                  key={entry.id}
                  className="rounded-xl border border-zinc-800/80 bg-zinc-900/40 px-3.5 py-2.5 flex items-start justify-between gap-3"
                >
                  <div className="min-w-0 space-y-0.5">
                    <div className="flex items-center gap-2">
                      <span
                        className={`px-1.5 py-0.5 rounded text-[10px] font-semibold uppercase tracking-wider border ${badgeClass}`}
                      >
                        {entry.kind === "file_op" ? "File Op" : entry.kind}
                      </span>
                      <span className="text-xs font-medium text-zinc-200 truncate">
                        {entry.summary}
                      </span>
                    </div>
                    {entry.details && <p className="text-[11px] text-zinc-400">{entry.details}</p>}
                  </div>
                  <span className="text-[11px] text-zinc-500 tabular-nums shrink-0">
                    {formatEpoch(entry.timestamp)}
                  </span>
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
