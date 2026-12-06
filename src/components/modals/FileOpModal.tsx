import { useState } from "react";
import { AlertCircle, AlertTriangle, ArrowRight, CheckCircle2, X } from "lucide-react";
import { parseAppError } from "../../api/tauri";
import type { FileOpPreview } from "../../types";

interface FileOpModalProps {
  open: boolean;
  title: string;
  description: string;
  confirmLabel: string;
  preview: FileOpPreview | null;
  loading: boolean;
  onClose: () => void;
  onConfirm: () => Promise<void>;
}

const MAX_DISPLAY = 200;

export function FileOpModal({
  open,
  title,
  description,
  confirmLabel,
  preview,
  loading,
  onClose,
  onConfirm,
}: FileOpModalProps) {
  if (!open) return null;
  return (
    <FileOpModalContent
      title={title}
      description={description}
      confirmLabel={confirmLabel}
      preview={preview}
      loading={loading}
      onClose={onClose}
      onConfirm={onConfirm}
    />
  );
}

function FileOpModalContent({
  title,
  description,
  confirmLabel,
  preview,
  loading,
  onClose,
  onConfirm,
}: Omit<FileOpModalProps, "open">) {
  const [busy, setBusy] = useState(false);
  const [confirmError, setConfirmError] = useState<string | null>(null);

  const readyItems = preview?.items.filter((i) => i.status === "ready") ?? [];
  const skippedItems = preview?.items.filter((i) => i.status === "skip") ?? [];
  const displayItems = [...readyItems, ...skippedItems].slice(0, MAX_DISPLAY);
  const remaining = (preview?.items.length ?? 0) - displayItems.length;

  const handleConfirm = async () => {
    if (!preview || preview.readyCount === 0) return;
    setBusy(true);
    setConfirmError(null);
    try {
      await onConfirm();
      onClose();
    } catch (e) {
      setConfirmError(parseAppError(e).message);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-6">
      <div className="w-full max-w-3xl max-h-[82vh] rounded-2xl border border-zinc-800 bg-zinc-950 flex flex-col shadow-2xl">
        <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between gap-4">
          <div>
            <h3 className="text-base font-semibold text-zinc-100">{title}</h3>
            <p className="text-xs text-zinc-400 mt-0.5">{description}</p>
          </div>
          <button
            onClick={onClose}
            disabled={busy}
            className="p-1.5 rounded-lg text-zinc-400 hover:text-zinc-200 hover:bg-zinc-900 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-6 space-y-4">
          {confirmError && (
            <div className="px-3.5 py-2.5 rounded-xl bg-rose-950/70 border border-rose-800/60 text-rose-200 text-xs flex items-center gap-2">
              <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
              <span>{confirmError}</span>
            </div>
          )}

          {loading || !preview ? (
            <div className="py-12 text-center text-xs text-zinc-400">
              Scanning files and preparing preview...
            </div>
          ) : preview.items.length === 0 ? (
            <div className="py-12 text-center text-xs text-zinc-400">
              Everything is already clean — no files need to be changed.
            </div>
          ) : (
            <>
              <div className="flex flex-wrap items-center gap-3 text-xs">
                <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 font-medium">
                  <CheckCircle2 className="w-3.5 h-3.5" />
                  {preview.readyCount.toLocaleString()} ready
                </span>
                {preview.skipCount > 0 && (
                  <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-amber-500/15 text-amber-300 border border-amber-500/30 font-medium">
                    <AlertTriangle className="w-3.5 h-3.5" />
                    {preview.skipCount.toLocaleString()} skipped
                  </span>
                )}
              </div>

              <div className="rounded-xl border border-zinc-800 divide-y divide-zinc-800/60 overflow-hidden">
                {displayItems.map((item, idx) => (
                  <div
                    key={`${item.id}-${idx}`}
                    className={`px-4 py-2.5 text-xs space-y-1 ${
                      item.status === "skip" ? "bg-zinc-900/30 opacity-75" : "bg-zinc-950"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-medium text-zinc-200 truncate">{item.label}</span>
                      {item.status === "skip" && item.reason && (
                        <span className="text-[11px] text-amber-300 shrink-0">{item.reason}</span>
                      )}
                    </div>
                    <div className="flex items-center gap-2 text-[11px] font-mono text-zinc-400 min-w-0">
                      <span className="truncate" title={item.sourcePath}>
                        {fileNameOnly(item.sourcePath)}
                      </span>
                      {item.targetPath && (
                        <>
                          <ArrowRight className="w-3 h-3 shrink-0 text-zinc-600" />
                          <span className="truncate text-indigo-300" title={item.targetPath}>
                            {shortTarget(item.targetPath)}
                          </span>
                        </>
                      )}
                    </div>
                  </div>
                ))}
              </div>

              {remaining > 0 && (
                <p className="text-[11px] text-zinc-500 text-center">
                  Showing first {MAX_DISPLAY} items ({remaining.toLocaleString()} more will also be
                  processed).
                </p>
              )}
            </>
          )}
        </div>

        <div className="px-6 py-4 border-t border-zinc-800 flex items-center justify-end gap-2">
          <button
            onClick={onClose}
            disabled={busy}
            className="px-3.5 py-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 text-xs font-medium text-zinc-300 cursor-pointer"
          >
            Cancel
          </button>
          <button
            onClick={() => void handleConfirm()}
            disabled={busy || loading || !preview || preview.readyCount === 0}
            className="px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 text-white text-xs font-medium cursor-pointer"
          >
            {busy
              ? "Applying..."
              : `${confirmLabel}${preview && preview.readyCount > 0 ? ` (${preview.readyCount})` : ""}`}
          </button>
        </div>
      </div>
    </div>
  );
}

function fileNameOnly(fullPath: string): string {
  const parts = fullPath.split(/[/\\]/);
  return parts[parts.length - 1] || fullPath;
}

function shortTarget(fullPath: string): string {
  const parts = fullPath.split(/[/\\]/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[parts.length - 2]}/${parts[parts.length - 1]}`;
  }
  return fullPath;
}
