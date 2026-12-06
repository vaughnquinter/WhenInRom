import { useEffect, useRef, useState } from "react";

interface UseVirtualRowsOptions {
  totalCount: number;
  rowHeight?: number;
  overscan?: number;
  threshold?: number;
  resetKey?: unknown;
}

export function useVirtualRows({
  totalCount,
  rowHeight = 52,
  overscan = 12,
  threshold = 100,
  resetKey,
}: UseVirtualRowsOptions) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const resetKeyRef = useRef(resetKey);
  const [scrollState, setScrollState] = useState<{
    key: unknown;
    top: number;
  }>({ key: resetKey, top: 0 });
  const [viewportHeight, setViewportHeight] = useState(600);

  useEffect(() => {
    resetKeyRef.current = resetKey;
    if (scrollRef.current) {
      scrollRef.current.scrollTop = 0;
    }
  }, [resetKey]);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;

    const initRaf = requestAnimationFrame(() => {
      setViewportHeight(el.clientHeight || 600);
    });

    let rafId = 0;
    const onScroll = () => {
      if (rafId) return;
      rafId = requestAnimationFrame(() => {
        rafId = 0;
        setScrollState({ key: resetKeyRef.current, top: el.scrollTop });
      });
    };

    const observer = new ResizeObserver(() => {
      setViewportHeight(el.clientHeight || 600);
    });
    observer.observe(el);
    el.addEventListener("scroll", onScroll, { passive: true });

    return () => {
      cancelAnimationFrame(initRaf);
      if (rafId) cancelAnimationFrame(rafId);
      observer.disconnect();
      el.removeEventListener("scroll", onScroll);
    };
  }, []);

  if (totalCount <= threshold) {
    return {
      scrollRef,
      startIdx: 0,
      endIdx: totalCount,
      topPad: 0,
      bottomPad: 0,
    };
  }

  const scrollTop = scrollState.key === resetKey ? scrollState.top : 0;
  const startIdx = Math.max(0, Math.floor(scrollTop / rowHeight) - overscan);
  const visibleCount = Math.ceil(viewportHeight / rowHeight) + overscan * 2;
  const endIdx = Math.min(totalCount, startIdx + visibleCount);
  const topPad = startIdx * rowHeight;
  const bottomPad = Math.max(0, (totalCount - endIdx) * rowHeight);

  return {
    scrollRef,
    startIdx,
    endIdx,
    topPad,
    bottomPad,
  };
}
