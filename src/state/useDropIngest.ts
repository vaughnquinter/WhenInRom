import { useCallback, useEffect, useRef, useState } from "react";
import { onIngestProgress, tauriApi } from "../api/tauri";
import { onWindowDragDrop } from "../api/window";
import type { IngestProgress, IngestResult } from "../types";

interface UseDropIngestOptions {
  onComplete: () => Promise<void> | void;
  onError: (err: unknown) => void;
  onClearError: () => void;
}

export function useDropIngest({ onComplete, onError, onClearError }: UseDropIngestOptions) {
  const [isDraggingDrop, setIsDraggingDrop] = useState(false);
  const [ingesting, setIngesting] = useState(false);
  const [ingestProgress, setIngestProgress] = useState<IngestProgress | null>(null);
  const [ingestResult, setIngestResult] = useState<IngestResult | null>(null);
  const [showIngestDetails, setShowIngestDetails] = useState(false);
  const ingestingRef = useRef(false);
  const callbacksRef = useRef({ onComplete, onError, onClearError });

  useEffect(() => {
    callbacksRef.current = { onComplete, onError, onClearError };
  }, [onComplete, onError, onClearError]);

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
        if (ingestingRef.current) return;

        ingestingRef.current = true;
        setIngesting(true);
        setIngestProgress(null);
        setIngestResult(null);
        setShowIngestDetails(false);
        callbacksRef.current.onClearError();

        try {
          const res = await tauriApi.ingestDroppedPaths(droppedPaths);
          setIngestResult(res);
          await callbacksRef.current.onComplete();
        } catch (e) {
          callbacksRef.current.onError(e);
        } finally {
          ingestingRef.current = false;
          setIngesting(false);
          setIngestProgress(null);
        }
      }
    });

    return () => {
      unlistenIngest();
      unlistenDrag();
    };
  }, []);

  const dismissIngestResult = useCallback(() => {
    setIngestResult(null);
    setShowIngestDetails(false);
  }, []);

  return {
    isDraggingDrop,
    ingesting,
    ingestProgress,
    ingestResult,
    showIngestDetails,
    setShowIngestDetails,
    dismissIngestResult,
  };
}
