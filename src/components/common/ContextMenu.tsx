import { type ReactNode, useEffect, useLayoutEffect, useRef } from "react";

export interface ContextMenuItem {
  label: string;
  icon?: ReactNode;
  onClick: () => void;
  disabled?: boolean;
  dividerBefore?: boolean;
}

interface ContextMenuProps {
  position: { x: number; y: number } | null;
  items: ContextMenuItem[];
  onClose: () => void;
}

export function ContextMenu({ position, items, onClose }: ContextMenuProps) {
  const menuRef = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const el = menuRef.current;
    if (!position || !el) return;
    const clampedX = Math.max(8, Math.min(position.x, window.innerWidth - el.offsetWidth - 8));
    const clampedY = Math.max(8, Math.min(position.y, window.innerHeight - el.offsetHeight - 8));
    el.style.left = `${clampedX}px`;
    el.style.top = `${clampedY}px`;
  }, [position, items.length]);

  useEffect(() => {
    if (!position) return;
    const handleMouseDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    const handleScroll = () => onClose();

    window.addEventListener("mousedown", handleMouseDown);
    window.addEventListener("keydown", handleKey);
    window.addEventListener("scroll", handleScroll, true);
    return () => {
      window.removeEventListener("mousedown", handleMouseDown);
      window.removeEventListener("keydown", handleKey);
      window.removeEventListener("scroll", handleScroll, true);
    };
  }, [position, onClose]);

  if (!position) return null;

  const initialX = Math.max(8, Math.min(position.x, window.innerWidth - 208));
  const initialY = Math.max(8, Math.min(position.y, window.innerHeight - items.length * 34 - 8));

  return (
    <div
      ref={menuRef}
      style={{ left: initialX, top: initialY }}
      className="fixed z-50 min-w-[190px] rounded-xl border border-zinc-800 bg-zinc-950/95 backdrop-blur-md shadow-2xl py-1.5 text-xs text-zinc-200"
    >
      {items.map((item, idx) => (
        <div key={`${item.label}-${idx}`}>
          {item.dividerBefore && <div className="my-1 border-t border-zinc-800/80" />}
          <button
            disabled={item.disabled}
            onClick={() => {
              item.onClick();
              onClose();
            }}
            className="w-full px-3 py-1.5 text-left flex items-center gap-2 hover:bg-zinc-800/80 disabled:opacity-40 disabled:pointer-events-none transition-colors cursor-pointer"
          >
            {item.icon && <span className="text-zinc-400 shrink-0">{item.icon}</span>}
            <span className="truncate">{item.label}</span>
          </button>
        </div>
      ))}
    </div>
  );
}
