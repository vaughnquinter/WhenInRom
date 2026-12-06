import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  CheckCircle2,
  Copy,
  Gamepad2,
  Loader2,
  Minus,
  Search,
  Square,
  X,
} from "lucide-react";
import type { IngestProgress, IngestResult, ScanProgress } from "../types";

interface TitlebarProps {
  ingesting?: boolean;
  ingestProgress?: IngestProgress | null;
  ingestResult?: IngestResult | null;
  onCancelIngest?: () => void;
  onOpenIngestDetails?: () => void;
  onDismissIngestResult?: () => void;
  isScanning?: boolean;
  scanProgress?: ScanProgress | null;
  onCancelScan?: () => void;
  onOpenQuickJump?: () => void;
}

export function Titlebar({
  ingesting = false,
  ingestProgress = null,
  ingestResult = null,
  onCancelIngest,
  onOpenIngestDetails,
  onDismissIngestResult,
  isScanning = false,
  scanProgress = null,
  onCancelScan,
  onOpenQuickJump,
}: TitlebarProps) {
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    try {
      const win = getCurrentWindow();
      win.isMaximized().then(setIsMaximized).catch(() => {});
      win
        .onResized(() => {
          win.isMaximized().then(setIsMaximized).catch(() => {});
        })
        .then((fn) => {
          unlisten = fn;
        })
        .catch(() => {});
    } catch {
      // Ignore outside Tauri
    }
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleMinimize = () => {
    try {
      getCurrentWindow().minimize().catch(() => {});
    } catch {
      // Ignore outside Tauri
    }
  };

  const handleToggleMaximize = () => {
    try {
      getCurrentWindow().toggleMaximize().catch(() => {});
    } catch {
      // Ignore outside Tauri
    }
  };

  const handleClose = () => {
    try {
      getCurrentWindow().close().catch(() => {});
    } catch {
      // Ignore outside Tauri
    }
  };

  const total = ingestProgress?.total ?? 0;
  const current = ingestProgress?.current ?? 0;
  const pct = total > 0 ? Math.min(100, Math.round((current / total) * 100)) : 0;

  const scanTotal = scanProgress?.total ?? 0;
  const scanCurrent = scanProgress?.current ?? 0;
  const scanPct =
    scanTotal > 0 ? Math.min(100, Math.round((scanCurrent / scanTotal) * 100)) : 0;

  return (
    <header
      data-tauri-drag-region
      onDoubleClick={handleToggleMaximize}
      className="relative h-10 shrink-0 bg-surface-base/95 backdrop-blur-md border-b border-border-subtle flex items-center justify-between select-none z-40"
    >
      <div
        data-tauri-drag-region
        className="flex items-center gap-2.5 px-3.5 h-full text-xs text-zinc-400 shrink-0"
      >
        <span className="w-5 h-5 rounded-md bg-indigo-500/15 border border-indigo-500/30 flex items-center justify-center pointer-events-none">
          <Gamepad2 className="w-3.5 h-3.5 text-indigo-400" />
        </span>
        <span className="font-semibold tracking-tight text-zinc-100 pointer-events-none">
          WhenInRom
        </span>
      </div>

      {ingesting ? (
        <div
          data-tauri-drag-region
          className="flex-1 min-w-0 px-3 flex items-center justify-end gap-2.5 text-[11px]"
          title={ingestProgress?.currentFile || "Scanning & sorting dropped ROMs..."}
        >
          <span className="min-w-0 truncate font-mono text-zinc-400 text-right pointer-events-none">
            {ingestProgress?.currentFile || "Scanning dropped items..."}
          </span>
          <div className="shrink-0 flex items-center gap-2.5 pointer-events-none">
            <Loader2 className="w-3.5 h-3.5 text-indigo-400 animate-spin shrink-0" />
            <span className="uppercase tracking-wider text-[10px] font-semibold px-1.5 py-0.5 rounded bg-indigo-500/15 text-indigo-300 border border-indigo-500/30">
              {ingestProgress?.phase ?? "preparing"}
            </span>
            <span className="tabular-nums text-zinc-400 flex items-center gap-1.5">
              <span className="text-emerald-300 font-medium">
                {(ingestProgress?.movedCount ?? 0).toLocaleString()} moved
              </span>
              <span>·</span>
              <span className="text-amber-300 font-medium">
                {(ingestProgress?.skippedCount ?? 0).toLocaleString()} skipped
              </span>
              <span>·</span>
              <span className="text-zinc-400">
                {(ingestProgress?.unmatchedCount ?? 0).toLocaleString()} unmatched
              </span>
            </span>
            <div className="w-24 h-1.5 rounded-full bg-zinc-800 overflow-hidden shrink-0">
              <div
                className={`h-full bg-indigo-500 transition-all duration-150 ${
                  total === 0 ? "animate-pulse w-1/3" : ""
                }`}
                style={total > 0 ? { width: `${pct}%` } : undefined}
              />
            </div>
            <span className="tabular-nums text-indigo-300 font-medium min-w-[78px] text-right">
              {total > 0
                ? `${current.toLocaleString()}/${total.toLocaleString()} (${pct}%)`
                : "..."}
            </span>
          </div>
          {onCancelIngest && (
            <button
              onClick={onCancelIngest}
              className="px-2 py-0.5 rounded bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/30 text-rose-300 font-medium transition-colors shrink-0 cursor-pointer"
              title="Cancel ingest"
            >
              Cancel
            </button>
          )}
        </div>
      ) : isScanning ? (
        <div
          data-tauri-drag-region
          className="flex-1 min-w-0 px-3 flex items-center justify-end gap-2.5 text-[11px]"
          title={scanProgress?.currentFile || "Scanning..."}
        >
          <span className="min-w-0 truncate font-mono text-zinc-400 text-right pointer-events-none">
            {scanProgress?.currentFile || "Preparing scan..."}
          </span>
          <div className="shrink-0 flex items-center gap-2.5 pointer-events-none">
            <Loader2 className="w-3.5 h-3.5 text-indigo-400 animate-spin shrink-0" />
            {scanProgress?.systemName && (
              <span className="font-medium text-zinc-200 truncate max-w-[180px]">
                {scanProgress.systemName}
              </span>
            )}
            <span className="uppercase tracking-wider text-[10px] font-semibold px-1.5 py-0.5 rounded bg-indigo-500/15 text-indigo-300 border border-indigo-500/30">
              {scanProgress?.phase ?? "scanning"}
            </span>
            <div className="w-24 h-1.5 rounded-full bg-zinc-800 overflow-hidden shrink-0">
              <div
                className={`h-full bg-indigo-500 transition-all duration-150 ${
                  scanTotal === 0 ? "animate-pulse w-1/3" : ""
                }`}
                style={scanTotal > 0 ? { width: `${scanPct}%` } : undefined}
              />
            </div>
            <span className="tabular-nums text-indigo-300 font-medium min-w-[78px] text-right">
              {scanTotal > 0
                ? `${scanCurrent.toLocaleString()}/${scanTotal.toLocaleString()} (${scanPct}%)`
                : "..."}
            </span>
          </div>
          {onCancelScan && (
            <button
              onClick={onCancelScan}
              className="px-2 py-0.5 rounded bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/30 text-rose-300 font-medium transition-colors shrink-0 cursor-pointer"
              title="Cancel scan"
            >
              Cancel
            </button>
          )}
        </div>
      ) : ingestResult ? (
        <div
          data-tauri-drag-region
          className="flex-1 min-w-0 px-3 flex items-center justify-end gap-2 text-[11px]"
        >
          <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400 shrink-0 pointer-events-none" />
          <span className="text-zinc-300 truncate pointer-events-none tabular-nums">
            Drop &amp; Sort:{" "}
            <span className="text-emerald-300 font-medium">
              {ingestResult.movedCount} moved
            </span>
            {ingestResult.skippedCount > 0 && (
              <>
                {" · "}
                <span className="text-amber-300 font-medium">
                  {ingestResult.skippedCount} skipped
                </span>
              </>
            )}
            {ingestResult.unmatchedCount > 0 && (
              <>
                {" · "}
                <span className="text-zinc-400">
                  {ingestResult.unmatchedCount} unmatched
                </span>
              </>
            )}
            {ingestResult.errorCount > 0 && (
              <>
                {" · "}
                <span className="text-rose-300 font-medium">
                  {ingestResult.errorCount} errors
                </span>
              </>
            )}
          </span>
          {onOpenIngestDetails && (
            <button
              type="button"
              onClick={onOpenIngestDetails}
              className="px-2 py-0.5 rounded bg-zinc-800 hover:bg-zinc-700 text-zinc-200 border border-zinc-700 text-[10px] font-medium shrink-0 cursor-pointer"
            >
              Details
            </button>
          )}
          {onDismissIngestResult && (
            <button
              type="button"
              onClick={onDismissIngestResult}
              title="Dismiss"
              className="p-0.5 rounded text-zinc-500 hover:text-zinc-200 hover:bg-zinc-800 shrink-0 cursor-pointer"
            >
              <X className="w-3 h-3" />
            </button>
          )}
        </div>
      ) : onOpenQuickJump ? (
        <div
          data-tauri-drag-region
          className="flex-1 min-w-0 px-4 flex items-center justify-center"
        >
          <button
            type="button"
            onClick={onOpenQuickJump}
            className="w-full max-w-sm h-7 px-2.5 rounded-lg bg-surface-elevated/90 hover:bg-zinc-800/80 border border-border-subtle hover:border-border-strong text-zinc-400 hover:text-zinc-200 text-xs flex items-center justify-between gap-2 transition-colors cursor-pointer"
          >
            <span className="flex items-center gap-2 truncate">
              <Search className="w-3.5 h-3.5 text-zinc-500 shrink-0" />
              <span className="truncate">Quick jump to system or ROM...</span>
            </span>
            <kbd className="px-1.5 py-0.5 rounded bg-zinc-950/80 border border-border-subtle text-[10px] font-mono text-zinc-500 shrink-0">
              Ctrl+K
            </kbd>
          </button>
        </div>
      ) : null}

      <div className="flex items-center h-full">
        <button
          type="button"
          onClick={handleMinimize}
          title="Minimize"
          className="h-full w-11 flex items-center justify-center text-zinc-400 hover:text-zinc-100 hover:bg-zinc-800/80 transition-colors cursor-pointer"
        >
          <Minus className="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          onClick={handleToggleMaximize}
          title={isMaximized ? "Restore" : "Maximize"}
          className="h-full w-11 flex items-center justify-center text-zinc-400 hover:text-zinc-100 hover:bg-zinc-800/80 transition-colors cursor-pointer"
        >
          {isMaximized ? (
            <Copy className="w-3 h-3" />
          ) : (
            <Square className="w-3 h-3" />
          )}
        </button>
        <button
          type="button"
          onClick={handleClose}
          title="Close"
          className="h-full w-11 flex items-center justify-center text-zinc-400 hover:text-white hover:bg-rose-600 transition-colors cursor-pointer"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
      {ingesting && (
        <div className="absolute bottom-0 left-0 right-0 h-0.5 bg-zinc-800/70 pointer-events-none overflow-hidden">
          <div
            className={`h-full bg-indigo-500 transition-all duration-150 ${
              total === 0 ? "animate-pulse w-1/3" : ""
            }`}
            style={total > 0 ? { width: `${pct}%` } : undefined}
          />
        </div>
      )}
    </header>
  );
}
