import { useEffect, useState } from "react";
import { AlertTriangle, CheckCircle2, Download, Loader2, RefreshCw } from "lucide-react";
import { parseAppError, tauriApi } from "../../api/tauri";
import { formatBytes } from "../../domain/formatters";
import type { ConvertPreview, ConvertRequest } from "../../types";
import { Modal } from "../common/Modal";

interface ConvertModalProps {
  open: boolean;
  gameIds: number[];
  onClose: () => void;
  onComplete: () => void;
  onToast: (message: string, tone: "success" | "info" | "error") => void;
}

const TARGETS: Array<{
  id: ConvertRequest["target"];
  label: string;
  desc: string;
}> = [
  { id: "chd_cd", label: "CHD (CD)", desc: "BIN/CUE/GDI → lossless CHD via chdman createcd" },
  { id: "chd_dvd", label: "CHD (DVD)", desc: "ISO → lossless CHD via chdman createdvd" },
  { id: "rvz", label: "RVZ (Zstd)", desc: "GC/Wii ISO/GCM/WBFS → RVZ via DolphinTool" },
  { id: "torrentzip", label: "TorrentZip", desc: "Pure-Rust deterministic clean ZIP repack" },
];

export function ConvertModal({ open, gameIds, onClose, onComplete, onToast }: ConvertModalProps) {
  return (
    <Modal
      open={open}
      onClose={onClose}
      title={`Convert ${gameIds.length} Game${gameIds.length === 1 ? "" : "s"}`}
      subtitle="Staged .tmp output with post-conversion verification"
      maxWidthClass="max-w-xl"
    >
      {open && (
        <ConvertModalContent
          gameIds={gameIds}
          onClose={onClose}
          onComplete={onComplete}
          onToast={onToast}
        />
      )}
    </Modal>
  );
}

function ConvertModalContent({
  gameIds,
  onClose,
  onComplete,
  onToast,
}: Omit<ConvertModalProps, "open">) {
  const [target, setTarget] = useState<ConvertRequest["target"]>("torrentzip");
  const [trashSources, setTrashSources] = useState(false);
  const [preview, setPreview] = useState<ConvertPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [converting, setConverting] = useState(false);
  const [installingTool, setInstallingTool] = useState(false);
  const [refreshTick, setRefreshTick] = useState(0);

  useEffect(() => {
    let active = true;
    void tauriApi
      .previewConvertGames({ gameIds, target, trashSources })
      .then((res) => {
        if (active) {
          setPreview(res);
          setError(null);
        }
      })
      .catch((e) => {
        if (active) setError(parseAppError(e).message);
      });
    return () => {
      active = false;
    };
  }, [gameIds, target, trashSources, refreshTick]);

  const handleInstallMissingTool = async (toolId: string) => {
    setInstallingTool(true);
    try {
      await tauriApi.installTool(toolId);
      onToast(`Installed ${toolId}`, "success");
      setRefreshTick((t) => t + 1);
    } catch (e) {
      onToast(parseAppError(e).message, "error");
    } finally {
      setInstallingTool(false);
    }
  };

  const handleConvert = async () => {
    setConverting(true);
    try {
      const res = await tauriApi.applyConvertGames({ gameIds, target, trashSources });
      onToast(
        `Converted ${res.succeeded} game(s) (${res.failed} failed, saved ${formatBytes(Math.max(0, res.bytesSaved))})`,
        res.failed > 0 ? "info" : "success"
      );
      onComplete();
      onClose();
    } catch (e) {
      onToast(parseAppError(e).message, "error");
    } finally {
      setConverting(false);
    }
  };

  const lowSpace =
    preview && preview.availableBytes > 0 && preview.requiredBytes > preview.availableBytes;

  return (
    <div className="p-5 space-y-4">
      <div className="grid grid-cols-2 gap-2">
        {TARGETS.map((t) => (
          <button
            key={t.id}
            type="button"
            onClick={() => setTarget(t.id)}
            className={`p-3 rounded-xl border text-left transition-colors cursor-pointer ${
              target === t.id
                ? "bg-indigo-500/15 border-indigo-500/40"
                : "bg-surface-card border-border-subtle hover:border-border-strong"
            }`}
          >
            <div className="text-xs font-semibold text-ink-primary">{t.label}</div>
            <div className="text-[11px] text-ink-muted mt-0.5">{t.desc}</div>
          </button>
        ))}
      </div>

      <label className="flex items-center gap-2 text-xs text-ink-secondary cursor-pointer">
        <input
          type="checkbox"
          checked={trashSources}
          onChange={(e) => setTrashSources(e.target.checked)}
          className="rounded border-border-strong accent-indigo-600"
        />
        Move original source files to OS Recycle Bin after hash verification succeeds
      </label>

      {error && (
        <div className="rounded-xl bg-rose-500/10 border border-rose-500/30 p-3 text-xs text-rose-400">
          {error}
        </div>
      )}

      {preview && (
        <div className="space-y-3">
          {preview.missingTool && (
            <div className="rounded-xl bg-amber-500/10 border border-amber-500/30 p-3 flex items-center justify-between gap-3 text-xs text-amber-400">
              <span className="flex items-center gap-2">
                <AlertTriangle className="w-4 h-4 shrink-0" />
                Requires <strong>{preview.missingTool}</strong>
              </span>
              <button
                type="button"
                disabled={installingTool}
                onClick={() => void handleInstallMissingTool(preview.missingTool!)}
                className="px-2.5 py-1 rounded-lg bg-amber-500/20 hover:bg-amber-500/30 text-amber-300 font-semibold flex items-center gap-1 cursor-pointer disabled:opacity-50"
              >
                <Download className="w-3 h-3" />
                {installingTool ? "Installing..." : "1-Click Install"}
              </button>
            </div>
          )}

          <div className="rounded-xl border border-border-subtle bg-surface-card p-3 flex flex-wrap items-center justify-between gap-2 text-xs tabular-nums">
            <span className="text-ink-secondary">
              Ready: <strong className="text-emerald-500">{preview.readyCount}</strong> · Skipped:{" "}
              <strong className="text-ink-muted">{preview.skipCount}</strong>
            </span>
            <span className={lowSpace ? "text-rose-400 font-semibold" : "text-ink-muted"}>
              Need ~{formatBytes(preview.requiredBytes)} / Free{" "}
              {preview.availableBytes > 0 ? formatBytes(preview.availableBytes) : "—"}
            </span>
          </div>

          <div className="max-h-44 overflow-y-auto space-y-1.5 pr-1">
            {preview.items.map((it) => (
              <div
                key={it.gameId}
                className="px-3 py-2 rounded-lg bg-surface-base border border-border-subtle flex items-center justify-between gap-2 text-[11px]"
              >
                <span className="truncate text-ink-primary">{it.gameName}</span>
                {it.status === "ready" ? (
                  <CheckCircle2 className="w-3.5 h-3.5 text-emerald-500 shrink-0" />
                ) : (
                  <span className="text-ink-muted shrink-0">{it.reason}</span>
                )}
              </div>
            ))}
          </div>
        </div>
      )}

      <div className="pt-3 border-t border-border-subtle flex items-center justify-end gap-2">
        <button
          type="button"
          onClick={onClose}
          className="px-3.5 py-1.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-secondary cursor-pointer"
        >
          Cancel
        </button>
        <button
          type="button"
          disabled={
            converting ||
            !preview ||
            preview.readyCount === 0 ||
            Boolean(preview.missingTool) ||
            Boolean(lowSpace)
          }
          onClick={() => void handleConvert()}
          className="px-4 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 text-white text-xs font-medium flex items-center gap-1.5 cursor-pointer"
        >
          {converting ? (
            <Loader2 className="w-3.5 h-3.5 animate-spin" />
          ) : (
            <RefreshCw className="w-3.5 h-3.5" />
          )}
          {converting ? "Converting..." : `Convert ${preview?.readyCount ?? 0}`}
        </button>
      </div>
    </div>
  );
}
