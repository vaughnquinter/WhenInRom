import { type MouseEvent as ReactMouseEvent, useCallback, useEffect, useRef, useState } from "react";

interface UseSidebarResizeOptions {
  storageKey?: string;
  defaultWidth?: number;
  minWidth?: number;
  maxWidth?: number;
}

export function useSidebarResize({
  storageKey = "wheninrom.sidebar.width",
  defaultWidth = 272,
  minWidth = 220,
  maxWidth = 520,
}: UseSidebarResizeOptions = {}) {
  const clampWidth = useCallback(
    (value: number) => Math.min(maxWidth, Math.max(minWidth, value)),
    [minWidth, maxWidth]
  );

  const [width, setWidth] = useState<number>(() => {
    try {
      const raw = localStorage.getItem(storageKey);
      if (raw !== null) {
        const parsed = Number(raw);
        if (Number.isFinite(parsed)) {
          return Math.min(maxWidth, Math.max(minWidth, parsed));
        }
      }
    } catch {
      // Ignore storage errors
    }
    return defaultWidth;
  });

  const [isResizing, setIsResizing] = useState(false);
  const dragRef = useRef<{ startX: number; startWidth: number } | null>(null);
  const widthRef = useRef(width);

  useEffect(() => {
    widthRef.current = width;
  }, [width]);

  useEffect(() => {
    if (!isResizing) return;
    document.body.style.cursor = "col-resize";
    document.body.style.userSelect = "none";

    const handleMouseMove = (e: MouseEvent) => {
      if (!dragRef.current) return;
      setWidth(
        clampWidth(dragRef.current.startWidth + (e.clientX - dragRef.current.startX))
      );
    };

    const handleMouseUp = () => {
      setIsResizing(false);
      dragRef.current = null;
      try {
        localStorage.setItem(storageKey, String(widthRef.current));
      } catch {
        // Ignore storage errors
      }
    };

    window.addEventListener("mousemove", handleMouseMove);
    window.addEventListener("mouseup", handleMouseUp);
    return () => {
      window.removeEventListener("mousemove", handleMouseMove);
      window.removeEventListener("mouseup", handleMouseUp);
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
    };
  }, [isResizing, clampWidth, storageKey]);

  const handleResizeStart = useCallback(
    (e: ReactMouseEvent) => {
      e.preventDefault();
      dragRef.current = { startX: e.clientX, startWidth: widthRef.current };
      setIsResizing(true);
    },
    []
  );

  const handleResizeReset = useCallback(() => {
    setWidth(defaultWidth);
    try {
      localStorage.setItem(storageKey, String(defaultWidth));
    } catch {
      // Ignore storage errors
    }
  }, [defaultWidth, storageKey]);

  return {
    width,
    isResizing,
    handleResizeStart,
    handleResizeReset,
  };
}
