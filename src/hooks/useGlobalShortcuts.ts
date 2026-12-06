import { useEffect, useRef } from "react";

interface UseGlobalShortcutsOptions {
  onToggleQuickJump: () => void;
  onOpenSettings: () => void;
  onScanAll: () => void;
  isScanning: boolean;
}

export function useGlobalShortcuts({
  onToggleQuickJump,
  onOpenSettings,
  onScanAll,
  isScanning,
}: UseGlobalShortcutsOptions): void {
  const callbacksRef = useRef({
    onToggleQuickJump,
    onOpenSettings,
    onScanAll,
    isScanning,
  });

  useEffect(() => {
    callbacksRef.current = {
      onToggleQuickJump,
      onOpenSettings,
      onScanAll,
      isScanning,
    };
  }, [onToggleQuickJump, onOpenSettings, onScanAll, isScanning]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      if (mod && key === "k") {
        e.preventDefault();
        callbacksRef.current.onToggleQuickJump();
      } else if (mod && e.key === ",") {
        e.preventDefault();
        callbacksRef.current.onOpenSettings();
      } else if (e.key === "F5" || (mod && key === "r")) {
        e.preventDefault();
        if (!callbacksRef.current.isScanning) {
          callbacksRef.current.onScanAll();
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
}
