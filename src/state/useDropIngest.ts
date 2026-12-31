import { useCallback, useEffect, useRef, useState } from "react";
import { onIngestProgress, parseAppError, tauriApi } from "../api/tauri";
import { onWindowDragDrop } from "../api/window";
import type {
  IngestOptions,
  IngestPreview,
  IngestProgress,
  IngestResult,
  IngestTransferMode,
} from "../types";

interface UseDropIngestOptions {
  onComplete: () => Promise<void> | void;
  onError: (err: unknown) => void;
  onClearError: () => void;
}

export function useDropIngest({ onComplete, onError, onClearError }: UseDropIngestOptions) {
  const [isDraggingDrop, setIsDraggingDrop] = useState(false);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [applyingIngest, setApplyingIngest] = useState(false);
  const [ingestProgress, setIngestProgress] = useState<IngestProgress | null>(null);
  const [ingestPreview, setIngestPreview] = useState<IngestPreview | null>(null);
  const [ingestInitialTransferMode, setIngestInitialTransferMode] =
    useState<IngestTransferMode | null>(null);
  const [ingestResult, setIngestResult] = useState<IngestResult | null>(null);
  const [ingestError, setIngestError] = useState<string | null>(null);
  const [showIngestDetails, setShowIngestDetails] = useState(false);

  const busyRef = useRef(false);
  const afterApplyRef = useRef<((res: IngestResult) => void) | null>(null);
  const callbacksRef = useRef({ onComplete, onError, onClearError });

  useEffect(() => {
    callbacksRef.current = { onComplete, onError, onClearError };
  }, [onComplete, onError, onClearError]);

  const openIngestPreview = useCallback(
    async (
      paths: string[],
      hooks?: {
        initialTransferMode?: IngestTransferMode;
        onApplied?: (res: IngestResult) => void;
      }
    ): Promise<IngestPreview | null> => {
      if (paths.length === 0 || busyRef.current) return null;

      busyRef.current = true;
      afterApplyRef.current = hooks?.onApplied ?? null;
      setIngestInitialTransferMode(hooks?.initialTransferMode ?? null);
      setPreviewLoading(true);
      setIngestProgress(null);
      setIngestPreview(null);
      setIngestResult(null);
      setIngestError(null);
      setShowIngestDetails(false);
      callbacksRef.current.onClearError();

      try {
        const preview = await tauriApi.previewIngestDroppedPaths(paths);
        setIngestPreview(preview);
        return preview;
      } catch (e) {
        afterApplyRef.current = null;
        setIngestInitialTransferMode(null);
        callbacksRef.current.onError(e);
        return null;
      } finally {
        busyRef.current = false;
        setPreviewLoading(false);
        setIngestProgress(null);
      }
    },
    []
  );

  const confirmIngestPlan = useCallback(
    async (options: IngestOptions, selectedItemIds: number[]): Promise<IngestResult | null> => {
      if (!ingestPreview || busyRef.current) return null;

      busyRef.current = true;
      setApplyingIngest(true);
      setIngestError(null);
      setIngestProgress(null);

      try {
        const res = await tauriApi.applyIngestPlan({
          planId: ingestPreview.planId,
          options,
          selectedItemIds,
        });
        setIngestPreview(null);
        setIngestInitialTransferMode(null);
        setIngestResult(res);
        setShowIngestDetails(true);
        const hook = afterApplyRef.current;
        afterApplyRef.current = null;
        hook?.(res);
        await callbacksRef.current.onComplete();
        return res;
      } catch (e) {
        setIngestError(parseAppError(e).message);
        return null;
      } finally {
        busyRef.current = false;
        setApplyingIngest(false);
        setIngestProgress(null);
      }
    },
    [ingestPreview]
  );

  const cancelIngestPreview = useCallback(() => {
    const pid = ingestPreview?.planId ?? null;
    if (pid) {
      void tauriApi.cancelIngestPreview(pid).catch(() => {});
    }
    afterApplyRef.current = null;
    setIngestPreview(null);
    setIngestInitialTransferMode(null);
    setIngestError(null);
  }, [ingestPreview]);

  const ingestPaths = useCallback(
    async (
      paths: string[],
      hooks?: {
        showDetails?: boolean;
        initialTransferMode?: IngestTransferMode;
        onApplied?: (res: IngestResult) => void;
      }
    ): Promise<IngestResult | null> => {
      await openIngestPreview(paths, {
        initialTransferMode: hooks?.initialTransferMode,
        onApplied: hooks?.onApplied,
      });
      return null;
    },
    [openIngestPreview]
  );

  useEffect(() => {
    const unlistenIngest = onIngestProgress((payload) => {
      setIngestProgress(payload);
    });

    const unlistenDrag = onWindowDragDrop(async (payload) => {
      if (payload.type === "enter" || payload.type === "over") {
        setIsDraggingDrop(true);
      } else if (payload.type === "leave") {
        setIsDraggingDrop(false);
      } else if (payload.type === "drop") {
        setIsDraggingDrop(false);
        const droppedPaths = payload.paths;
        if (!droppedPaths || droppedPaths.length === 0) return;
        await openIngestPreview(droppedPaths);
      }
    });

    return () => {
      unlistenIngest();
      unlistenDrag();
    };
  }, [openIngestPreview]);

  const dismissIngestResult = useCallback(() => {
    setIngestResult(null);
    setShowIngestDetails(false);
  }, []);

  return {
    isDraggingDrop,
    ingesting: previewLoading || applyingIngest,
    previewLoading,
    applyingIngest,
    ingestProgress,
    ingestPreview,
    ingestInitialTransferMode,
    ingestError,
    ingestResult,
    showIngestDetails,
    setShowIngestDetails,
    dismissIngestResult,
    openIngestPreview,
    confirmIngestPlan,
    cancelIngestPreview,
    ingestPaths,
  };
}
