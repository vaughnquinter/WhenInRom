import { useMemo, useState } from "react";
import {
  AlertCircle,
  AlertTriangle,
  Archive,
  ArrowRight,
  CheckCircle2,
  Copy,
  FileArchive,
  FolderInput,
  HelpCircle,
  Loader2,
  UploadCloud,
  X,
} from "lucide-react";
import { formatBytes } from "../../domain/formatters";
import { evaluateIngestPreview } from "../../domain/ingestPreview";
import { formatMatchMethodLabel } from "../../domain/mismatch";
import { useLocalStorageState } from "../../hooks/useLocalStorageState";
import type {
  IngestConflictPolicy,
  IngestOptions,
  IngestPreview,
  IngestProgress,
  IngestResult,
  IngestTransferMode,
} from "../../types";
import { StatusBadge } from "../common/Badges";

type PreviewFilterTab = "all" | "ready" | "issues" | "skipped" | "unmatched";

const MAX_RENDERED_ROWS = 300;

interface DropIngestOverlayProps {
  isDragging: boolean;
  previewLoading: boolean;
  applying: boolean;
  progress: IngestProgress | null;
  preview: IngestPreview | null;
  initialTransferMode?: IngestTransferMode | null;
  error: string | null;
  result: IngestResult | null;
  onCancelScan: () => void;
  onCancelPreview: () => void;
  onConfirmApply: (options: IngestOptions, selectedIds: number[]) => void;
  onCloseResult: () => void;
}

export function DropIngestOverlay({
  isDragging,
  previewLoading,
  applying,
  progress,
  preview,
  initialTransferMode,
  error,
  result,
  onCancelScan,
  onCancelPreview,
  onConfirmApply,
  onCloseResult,
}: DropIngestOverlayProps) {
  if (isDragging && !previewLoading && !preview && !applying) {
    return (
      <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-8 pointer-events-none">
        <div className="w-full max-w-xl rounded-3xl border-2 border-dashed border-indigo-500/70 bg-indigo-950/30 p-12 text-center space-y-4 shadow-2xl">
          <div className="w-16 h-16 mx-auto rounded-2xl bg-indigo-500/20 border border-indigo-400/30 flex items-center justify-center text-indigo-300">
            <UploadCloud className="w-8 h-8" />
          </div>
          <div className="space-y-1.5">
            <h3 className="text-lg font-semibold text-zinc-100">Drop ROM Files or Folders</h3>
            <p className="text-xs text-zinc-300 leading-relaxed">
              WhenInRom will scan and show a full preview with Move / Copy, Unzip, and rename
              options before anything is moved on disk.
            </p>
          </div>
        </div>
      </div>
    );
  }

  if (previewLoading) {
    const pct =
      progress && progress.total > 0
        ? Math.min(100, Math.round((progress.current / progress.total) * 100))
        : 0;
    return (
      <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-6">
        <div className="w-full max-w-md rounded-2xl border border-border-strong bg-surface-elevated p-6 space-y-4 shadow-2xl">
          <div className="flex items-center gap-3">
            <Loader2 className="w-5 h-5 text-indigo-400 animate-spin shrink-0" />
            <div className="min-w-0">
              <h3 className="text-sm font-semibold text-ink-primary">Scanning Dropped Items...</h3>
              <p className="text-[11px] text-ink-muted truncate">
                {progress?.currentFile || "Preparing file list — nothing will be moved yet."}
              </p>
            </div>
          </div>

          <div className="space-y-1.5">
            <div className="h-2 rounded-full bg-surface-hover overflow-hidden">
              <div className="h-full bg-indigo-500 transition-all" style={{ width: `${pct}%` }} />
            </div>
            <div className="flex items-center justify-between text-[11px] text-ink-muted tabular-nums">
              <span className="capitalize">{progress?.phase ?? "discovering"}</span>
              <span>
                {progress && progress.total > 0
                  ? `${progress.current} / ${progress.total}`
                  : "Scanning..."}
              </span>
            </div>
          </div>

          <div className="flex justify-end">
            <button
              type="button"
              onClick={onCancelScan}
              className="px-3 py-1.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-secondary cursor-pointer"
            >
              Cancel
            </button>
          </div>
        </div>
      </div>
    );
  }

  if (preview) {
    return (
      <IngestReviewModal
        key={preview.planId}
        preview={preview}
        initialTransferMode={initialTransferMode}
        applying={applying}
        progress={progress}
        error={error}
        onCancel={onCancelPreview}
        onConfirm={onConfirmApply}
      />
    );
  }

  if (!result) return null;

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-6">
      <div className="w-full max-w-2xl max-h-[82vh] rounded-2xl border border-border-strong bg-surface-elevated flex flex-col shadow-2xl">
        <div className="px-6 py-4 border-b border-border-subtle flex items-center justify-between gap-4">
          <div>
            <h3 className="text-base font-semibold text-ink-primary">Import Complete</h3>
            <p className="text-xs text-ink-muted mt-0.5">
              Processed {result.totalFiles.toLocaleString()} candidate file
              {result.totalFiles === 1 ? "" : "s"}
            </p>
          </div>
          <button
            onClick={onCloseResult}
            className="p-1.5 rounded-lg text-ink-muted hover:text-ink-primary hover:bg-surface-hover cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-6 space-y-4">
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 font-medium">
              <FolderInput className="w-3.5 h-3.5" />
              {result.movedCount} imported
            </span>
            {result.skippedCount > 0 && (
              <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-amber-500/15 text-amber-300 border border-amber-500/30 font-medium">
                <AlertTriangle className="w-3.5 h-3.5" />
                {result.skippedCount} skipped
              </span>
            )}
            {result.unmatchedCount > 0 && (
              <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-surface-card text-ink-secondary border border-border-subtle font-medium">
                <HelpCircle className="w-3.5 h-3.5" />
                {result.unmatchedCount} unmatched
              </span>
            )}
            {result.errorCount > 0 && (
              <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-rose-500/15 text-rose-300 border border-rose-500/30 font-medium">
                <AlertCircle className="w-3.5 h-3.5" />
                {result.errorCount} failed
              </span>
            )}
          </div>

          {result.items.length === 0 ? (
            <div className="py-10 text-center text-xs text-ink-muted">
              No supported ROM files were found in the dropped items.
            </div>
          ) : (
            <div className="rounded-xl border border-border-subtle divide-y divide-border-subtle overflow-hidden bg-surface-card">
              {result.items.slice(0, 200).map((item, idx) => (
                <div key={idx} className="px-4 py-2.5 text-xs space-y-1">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-medium text-ink-primary truncate">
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
                              : "bg-surface-hover text-ink-muted"
                      }`}
                    >
                      {item.status === "moved"
                        ? "Imported"
                        : item.status === "already_placed"
                          ? "Already Placed"
                          : item.status === "skipped"
                            ? "Skipped"
                            : item.status === "error"
                              ? "Error"
                              : "Unmatched"}
                    </span>
                  </div>
                  <div className="flex items-center gap-2 text-[11px] text-ink-muted min-w-0">
                    <span className="truncate font-mono">{item.fileName}</span>
                    {item.systemName && (
                      <>
                        <ArrowRight className="w-3 h-3 shrink-0 opacity-50" />
                        <span className="truncate text-indigo-300">{item.systemName}</span>
                      </>
                    )}
                    {item.reason && <span className="truncate ml-auto">{item.reason}</span>}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="px-6 py-4 border-t border-border-subtle flex items-center justify-end">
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

function IngestReviewModal({
  preview,
  initialTransferMode,
  applying,
  progress,
  error,
  onCancel,
  onConfirm,
}: {
  preview: IngestPreview;
  initialTransferMode?: IngestTransferMode | null;
  applying: boolean;
  progress: IngestProgress | null;
  error: string | null;
  onCancel: () => void;
  onConfirm: (options: IngestOptions, selectedIds: number[]) => void;
}) {
  const [storedTransferMode, setStoredTransferMode] = useLocalStorageState<IngestTransferMode>(
    "wheninrom.ingest.transferMode",
    "move"
  );
  const [transferModeOverride, setTransferModeOverride] = useState<IngestTransferMode | null>(
    initialTransferMode ?? null
  );
  const transferMode = transferModeOverride ?? storedTransferMode;
  const setTransferMode = (mode: IngestTransferMode) => {
    setTransferModeOverride(mode);
    setStoredTransferMode(mode);
  };
  const [extractArchives, setExtractArchives] = useLocalStorageState<boolean>(
    "wheninrom.ingest.extractArchives",
    false
  );
  const [renameToCanonical, setRenameToCanonical] = useLocalStorageState<boolean>(
    "wheninrom.ingest.renameToCanonical",
    false
  );
  const [conflictPolicy, setConflictPolicy] = useLocalStorageState<IngestConflictPolicy>(
    "wheninrom.ingest.conflictPolicy",
    "skip"
  );
  const [verifiedOnly, setVerifiedOnly] = useState(false);
  const [includeSidecars, setIncludeSidecars] = useState(true);
  const [apply1g1rFilter, setApply1g1rFilter] = useState(preview.defaultApply1g1r);
  const [deselectedIds, setDeselectedIds] = useState<Set<number>>(new Set());
  const [filterTab, setFilterTab] = useState<PreviewFilterTab>("all");
  const [showAllRows, setShowAllRows] = useState(false);

  const options: IngestOptions = useMemo(
    () => ({
      transferMode,
      extractArchives,
      renameToCanonical,
      verifiedOnly,
      conflictPolicy,
      includeSidecars,
      apply1g1rFilter,
    }),
    [
      transferMode,
      extractArchives,
      renameToCanonical,
      verifiedOnly,
      conflictPolicy,
      includeSidecars,
      apply1g1rFilter,
    ]
  );

  const evaluated = useMemo(
    () => evaluateIngestPreview(preview, options, deselectedIds),
    [preview, options, deselectedIds]
  );

  const filteredItems = useMemo(() => {
    switch (filterTab) {
      case "ready":
        return evaluated.items.filter((e) => e.effectiveState === "ready");
      case "issues":
        return evaluated.items.filter((e) => e.item.matchStatus === "bad_hash");
      case "skipped":
        return evaluated.items.filter(
          (e) => e.effectiveState === "skipped" || e.effectiveState === "already_placed"
        );
      case "unmatched":
        return evaluated.items.filter((e) => e.effectiveState === "unmatched");
      default:
        return evaluated.items;
    }
  }, [evaluated.items, filterTab]);

  const visibleItems = showAllRows ? filteredItems : filteredItems.slice(0, MAX_RENDERED_ROWS);
  const selectableItems = evaluated.items.filter((e) => e.selectable);
  const allSelectableChecked =
    selectableItems.length > 0 && selectableItems.every((e) => e.selected);
  const anyTrashArchive =
    transferMode === "move" &&
    extractArchives &&
    evaluated.items.some((e) => e.selected && e.willTrashSourceArchive);

  const toggleItem = (id: number) => {
    setDeselectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleAllSelectable = () => {
    if (allSelectableChecked) {
      setDeselectedIds(new Set(selectableItems.map((e) => e.item.id)));
    } else {
      setDeselectedIds(new Set());
    }
  };

  const handleConfirm = () => {
    const selectedIds = evaluated.items.filter((e) => e.selected).map((e) => e.item.id);
    if (selectedIds.length === 0) return;
    onConfirm(options, selectedIds);
  };

  const { counts } = evaluated;

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4 sm:p-6">
      <div className="w-full max-w-4xl max-h-[88vh] rounded-2xl border border-border-strong bg-surface-elevated flex flex-col shadow-2xl">
        {/* Header */}
        <div className="px-6 py-4 border-b border-border-subtle flex items-center justify-between gap-4 shrink-0">
          <div>
            <h3 className="text-base font-semibold text-ink-primary">Review Ingest</h3>
            <p className="text-xs text-ink-muted mt-0.5 tabular-nums">
              {counts.total.toLocaleString()} item{counts.total === 1 ? "" : "s"} scanned
              {counts.systemNames.length > 0
                ? ` · ${counts.systemNames.length} system${counts.systemNames.length === 1 ? "" : "s"}`
                : ""}
              {counts.totalSelectedBytes > 0
                ? ` · ${formatBytes(counts.totalSelectedBytes)} selected`
                : ""}
            </p>
          </div>
          <button
            type="button"
            disabled={applying}
            onClick={onCancel}
            className="p-1.5 rounded-lg text-ink-muted hover:text-ink-primary hover:bg-surface-hover cursor-pointer disabled:opacity-40"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Options Panel */}
        <div className="px-6 py-3.5 border-b border-border-subtle bg-surface-card/60 space-y-3 shrink-0">
          <div className="flex flex-wrap items-center justify-between gap-3">
            {/* Move vs Copy */}
            <div className="flex items-center gap-2">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-ink-muted">
                Action
              </span>
              <div className="inline-flex rounded-lg border border-border-subtle bg-surface-base p-0.5 text-xs">
                <button
                  type="button"
                  disabled={applying}
                  onClick={() => setTransferMode("move")}
                  className={`px-3 py-1 rounded-md font-medium flex items-center gap-1.5 transition-colors cursor-pointer ${
                    transferMode === "move"
                      ? "bg-indigo-600 text-white"
                      : "text-ink-secondary hover:text-ink-primary"
                  }`}
                >
                  <FolderInput className="w-3.5 h-3.5" />
                  Move
                </button>
                <button
                  type="button"
                  disabled={applying}
                  onClick={() => setTransferMode("copy")}
                  className={`px-3 py-1 rounded-md font-medium flex items-center gap-1.5 transition-colors cursor-pointer ${
                    transferMode === "copy"
                      ? "bg-indigo-600 text-white"
                      : "text-ink-secondary hover:text-ink-primary"
                  }`}
                >
                  <Copy className="w-3.5 h-3.5" />
                  Copy
                </button>
              </div>
            </div>

            {/* Conflict Policy */}
            <div className="flex items-center gap-2">
              <label
                htmlFor="ingest-conflict-policy"
                className="text-[11px] font-semibold uppercase tracking-wider text-ink-muted"
              >
                If exists
              </label>
              <select
                id="ingest-conflict-policy"
                disabled={applying}
                value={conflictPolicy}
                onChange={(e) => setConflictPolicy(e.target.value as IngestConflictPolicy)}
                className="px-2.5 py-1.5 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
              >
                <option value="skip">Skip existing</option>
                <option value="keep_both">Keep both (auto-number)</option>
                <option value="overwrite">Overwrite (Recycle Bin)</option>
              </select>
            </div>
          </div>

          {/* Checkboxes */}
          <div className="flex flex-wrap items-center gap-x-5 gap-y-2 text-xs text-ink-secondary">
            <label className="inline-flex items-center gap-2 cursor-pointer select-none">
              <input
                type="checkbox"
                disabled={applying}
                checked={extractArchives}
                onChange={(e) => setExtractArchives(e.target.checked)}
                className="rounded border-border-strong accent-indigo-600 cursor-pointer"
              />
              <FileArchive className="w-3.5 h-3.5 text-ink-muted" />
              <span>
                Unzip archives
                {counts.archiveCount > 0 && (
                  <span className="ml-1 text-[10px] text-indigo-300 font-semibold">
                    ({counts.archiveCount})
                  </span>
                )}
              </span>
            </label>

            <label className="inline-flex items-center gap-2 cursor-pointer select-none">
              <input
                type="checkbox"
                disabled={applying}
                checked={renameToCanonical}
                onChange={(e) => setRenameToCanonical(e.target.checked)}
                className="rounded border-border-strong accent-indigo-600 cursor-pointer"
              />
              <span>Rename to DAT filename</span>
            </label>

            <label className="inline-flex items-center gap-2 cursor-pointer select-none">
              <input
                type="checkbox"
                disabled={applying}
                checked={verifiedOnly}
                onChange={(e) => setVerifiedOnly(e.target.checked)}
                className="rounded border-border-strong accent-indigo-600 cursor-pointer"
              />
              <span>Verified hashes only</span>
            </label>

            {counts.sidecarCount > 0 && (
              <label className="inline-flex items-center gap-2 cursor-pointer select-none">
                <input
                  type="checkbox"
                  disabled={applying}
                  checked={includeSidecars}
                  onChange={(e) => setIncludeSidecars(e.target.checked)}
                  className="rounded border-border-strong accent-indigo-600 cursor-pointer"
                />
                <span>Include disc sidecars ({counts.sidecarCount})</span>
              </label>
            )}

            {counts.filteredBy1g1rCount > 0 && (
              <label className="inline-flex items-center gap-2 cursor-pointer select-none">
                <input
                  type="checkbox"
                  disabled={applying}
                  checked={apply1g1rFilter}
                  onChange={(e) => setApply1g1rFilter(e.target.checked)}
                  className="rounded border-border-strong accent-indigo-600 cursor-pointer"
                />
                <span>Apply 1G1R filter ({counts.filteredBy1g1rCount})</span>
              </label>
            )}
          </div>
        </div>

        {/* Filter Bar + Select All */}
        <div className="px-6 py-2.5 border-b border-border-subtle flex flex-wrap items-center justify-between gap-2 text-xs shrink-0">
          <div className="flex flex-wrap items-center gap-1.5">
            {(
              [
                { id: "all", label: `All (${counts.total})` },
                { id: "ready", label: `Ready (${counts.ready})` },
                {
                  id: "issues",
                  label: `Mismatch / Unverified (${evaluated.items.filter((e) => e.item.matchStatus === "bad_hash").length})`,
                },
                { id: "skipped", label: `Skipped (${counts.skipped + counts.alreadyPlaced})` },
                { id: "unmatched", label: `Unmatched (${counts.unmatched})` },
              ] satisfies Array<{ id: PreviewFilterTab; label: string }>
            ).map((tab) => (
              <button
                key={tab.id}
                type="button"
                onClick={() => setFilterTab(tab.id)}
                className={`px-2.5 py-1 rounded-full text-[11px] font-medium border transition-colors cursor-pointer ${
                  filterTab === tab.id
                    ? "bg-indigo-500/15 text-indigo-300 border-indigo-500/35"
                    : "bg-surface-card text-ink-muted border-border-subtle hover:text-ink-primary"
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>

          {selectableItems.length > 0 && (
            <label className="inline-flex items-center gap-1.5 text-[11px] text-ink-secondary cursor-pointer select-none">
              <input
                type="checkbox"
                checked={allSelectableChecked}
                onChange={toggleAllSelectable}
                disabled={applying}
                className="rounded border-border-strong accent-indigo-600 cursor-pointer"
              />
              <span>
                Select all ({counts.selectedReady}/{selectableItems.length})
              </span>
            </label>
          )}
        </div>

        {/* Error banner */}
        {error && (
          <div className="mx-6 mt-3 px-3.5 py-2 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-300 text-xs flex items-center gap-2 shrink-0">
            <AlertCircle className="w-4 h-4 shrink-0" />
            <span>{error}</span>
          </div>
        )}

        {/* Item List */}
        <div className="flex-1 overflow-y-auto px-6 py-3">
          {filteredItems.length === 0 ? (
            <div className="py-12 text-center text-xs text-ink-muted">
              No items in this category.
            </div>
          ) : (
            <div className="rounded-xl border border-border-subtle divide-y divide-border-subtle overflow-hidden bg-surface-card">
              {visibleItems.map((entry) => {
                const { item } = entry;
                const methodLabel = formatMatchMethodLabel(item.matchMethod);
                const archiveBadge =
                  item.archiveKind === "single_zip"
                    ? "ZIP"
                    : item.archiveKind === "multi_zip"
                      ? "ZIP Pack"
                      : item.archiveKind === "nested_zip"
                        ? "Nested ZIP"
                        : item.archiveKind === "single_7z"
                          ? "7Z"
                          : item.isSidecar
                            ? "Sidecar"
                            : null;

                return (
                  <div
                    key={item.id}
                    className={`px-3.5 py-2.5 text-xs flex items-start gap-3 ${
                      entry.effectiveState === "skipped" || entry.effectiveState === "unmatched"
                        ? "opacity-70"
                        : ""
                    }`}
                  >
                    <input
                      type="checkbox"
                      checked={entry.selected}
                      disabled={!entry.selectable || applying}
                      onChange={() => toggleItem(item.id)}
                      aria-label={`Select ${item.gameName ?? item.fileName}`}
                      className="mt-1 rounded border-border-strong accent-indigo-600 cursor-pointer disabled:opacity-40"
                    />
                    <div className="min-w-0 flex-1 space-y-1">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-2 min-w-0">
                          <span className="font-medium text-ink-primary truncate">
                            {item.gameName ?? item.fileName}
                          </span>
                          {archiveBadge && (
                            <span className="px-1.5 py-0.25 rounded bg-surface-hover border border-border-subtle text-[9px] font-semibold uppercase tracking-wider text-ink-secondary shrink-0 inline-flex items-center gap-1">
                              <Archive className="w-2.5 h-2.5" />
                              {archiveBadge}
                            </span>
                          )}
                          {methodLabel && (
                            <span className="text-[10px] text-ink-muted shrink-0 hidden sm:inline">
                              via {methodLabel}
                            </span>
                          )}
                        </div>
                        <div className="flex items-center gap-2 shrink-0">
                          <span className="text-[10px] text-ink-muted tabular-nums">
                            {formatBytes(item.fileSize)}
                          </span>
                          {item.matchStatus === "have" || item.matchStatus === "bad_hash" ? (
                            <StatusBadge
                              status={item.matchStatus}
                              mismatchReason={item.mismatchReason}
                              matchMethod={item.matchMethod}
                            />
                          ) : item.matchStatus === "sidecar" ? (
                            <span className="px-2 py-0.5 rounded-full text-[10px] font-medium bg-sky-500/15 text-sky-300 border border-sky-500/30">
                              Sidecar
                            </span>
                          ) : (
                            <span className="px-2 py-0.5 rounded-full text-[10px] font-medium bg-surface-hover text-ink-muted border border-border-subtle">
                              Unmatched
                            </span>
                          )}
                        </div>
                      </div>

                      <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-ink-muted min-w-0">
                        <span className="font-mono truncate max-w-[260px]" title={item.sourcePath}>
                          {item.fileName}
                        </span>
                        {entry.actionLabel && item.systemName && (
                          <>
                            <ArrowRight className="w-3 h-3 shrink-0 opacity-50" />
                            <span className="px-1.5 py-0.25 rounded bg-indigo-500/10 text-indigo-300 text-[10px] font-medium shrink-0">
                              {entry.actionLabel}
                            </span>
                            <span className="text-indigo-300/90 truncate">{item.systemName}</span>
                            {entry.computedTargetName &&
                              entry.computedTargetName !== item.fileName && (
                                <span
                                  className="font-mono text-ink-secondary truncate max-w-[260px]"
                                  title={entry.computedTargetName}
                                >
                                  / {entry.computedTargetName}
                                </span>
                              )}
                          </>
                        )}
                      </div>

                      {entry.effectiveReason && (
                        <p
                          className={`text-[10px] ${
                            entry.effectiveState === "ready" ? "text-amber-300" : "text-ink-muted"
                          }`}
                        >
                          {entry.effectiveReason}
                        </p>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}

          {!showAllRows && filteredItems.length > MAX_RENDERED_ROWS && (
            <div className="mt-3 text-center">
              <button
                type="button"
                onClick={() => setShowAllRows(true)}
                className="px-3 py-1.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs text-ink-secondary cursor-pointer"
              >
                Show all {filteredItems.length.toLocaleString()} items
              </button>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="px-6 py-4 border-t border-border-subtle flex flex-wrap items-center justify-between gap-3 shrink-0">
          <div className="text-[11px] text-ink-muted space-y-0.5">
            {applying && progress ? (
              <span className="inline-flex items-center gap-1.5 text-indigo-300">
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
                {progress.phase}: {progress.current}/{progress.total} ({progress.currentFile})
              </span>
            ) : (
              <>
                <p>Nothing has been moved or copied yet.</p>
                {anyTrashArchive && (
                  <p className="text-amber-300/90">
                    Unzipping in Move mode sends original single-ROM archives to the Recycle Bin.
                  </p>
                )}
              </>
            )}
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={applying}
              onClick={onCancel}
              className="px-3.5 py-2 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-secondary cursor-pointer disabled:opacity-40"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={applying || counts.selectedReady === 0}
              onClick={handleConfirm}
              className="px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 text-white text-xs font-medium flex items-center gap-1.5 cursor-pointer"
            >
              {applying ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : transferMode === "copy" ? (
                <Copy className="w-3.5 h-3.5" />
              ) : (
                <FolderInput className="w-3.5 h-3.5" />
              )}
              {transferMode === "copy" ? "Copy" : "Move"}{" "}
              {counts.selectedReady > 0
                ? `${counts.selectedReady} Item${counts.selectedReady === 1 ? "" : "s"}`
                : "ROMs"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
