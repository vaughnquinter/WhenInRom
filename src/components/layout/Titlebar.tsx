import { useEffect, useState } from "react";
import { Activity, Copy, Inbox, Minus, Search, Square, X } from "lucide-react";
import {
  closeWindow,
  isWindowMaximized,
  minimizeWindow,
  onWindowResized,
  toggleMaximizeWindow,
} from "../../api/window";
import { useAppContext } from "../../state/context";

interface TitlebarProps {
  inboxPendingCount?: number;
  activeJobCount?: number;
  onSortInbox?: () => void;
  onOpenJobs?: () => void;
}

export function Titlebar({
  inboxPendingCount = 0,
  activeJobCount = 0,
  onSortInbox,
  onOpenJobs,
}: TitlebarProps) {
  const { setQuickJumpOpen } = useAppContext();
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    void isWindowMaximized().then(setIsMaximized);
    return onWindowResized(() => {
      void isWindowMaximized().then(setIsMaximized);
    });
  }, []);

  return (
    <header
      data-tauri-drag-region
      onDoubleClick={() => void toggleMaximizeWindow()}
      className="relative h-10 shrink-0 bg-surface-base/95 backdrop-blur-md border-b border-border-subtle flex items-center justify-between select-none z-40"
    >
      <div
        data-tauri-drag-region
        className="flex items-center gap-2.5 px-3.5 h-full text-xs text-ink-secondary shrink-0"
      >
        <span className="w-5 h-5 rounded-md bg-indigo-500/15 border border-indigo-500/35 flex items-center justify-center pointer-events-none">
          <svg viewBox="0 0 24 24" className="w-3.5 h-3.5 text-indigo-400" fill="none">
            <rect
              x="3"
              y="6"
              width="18"
              height="12"
              rx="3"
              stroke="currentColor"
              strokeWidth="2.2"
            />
            <path d="M8 10v4M6 12h4" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
            <circle cx="15.5" cy="11" r="1.2" fill="currentColor" />
            <circle cx="18" cy="13" r="1.2" fill="currentColor" />
          </svg>
        </span>
        <span className="font-semibold tracking-tight text-ink-primary pointer-events-none">
          WhenInRom
        </span>
      </div>

      <div
        data-tauri-drag-region
        className="flex-1 min-w-0 px-4 flex items-center justify-center gap-2"
      >
        <button
          type="button"
          onClick={() => setQuickJumpOpen(true)}
          className="w-full max-w-md h-7 px-3 rounded-full bg-surface-elevated hover:bg-surface-hover border border-border-subtle hover:border-border-strong text-ink-muted hover:text-ink-primary text-xs flex items-center justify-between gap-2 transition-colors cursor-pointer"
        >
          <span className="flex items-center gap-2 truncate">
            <Search className="w-3.5 h-3.5 shrink-0" />
            <span className="truncate">Search games, consoles, CRC...</span>
          </span>
          <kbd className="px-1.5 py-0.5 rounded bg-surface-base border border-border-subtle text-[10px] font-mono text-ink-muted shrink-0">
            Ctrl+K
          </kbd>
        </button>

        {inboxPendingCount > 0 && (
          <button
            type="button"
            onClick={onSortInbox}
            className="h-6 px-2.5 rounded-full bg-amber-500/15 border border-amber-500/35 text-amber-500 text-[10px] font-semibold flex items-center gap-1 cursor-pointer shrink-0"
            title="Verify and sort pending files from your Downloads Inbox into linked console folders"
          >
            <Inbox className="w-3 h-3" />
            Sort {inboxPendingCount}
          </button>
        )}
      </div>

      <div className="flex items-center h-full shrink-0">
        {onOpenJobs && (
          <button
            type="button"
            onClick={onOpenJobs}
            title="Jobs & Undo"
            className="h-7 mr-1 px-2 rounded-md text-ink-secondary hover:text-ink-primary hover:bg-surface-hover flex items-center gap-1.5 transition-colors cursor-pointer text-[11px]"
          >
            <Activity
              className={`w-3.5 h-3.5 ${activeJobCount > 0 ? "text-indigo-400 animate-pulse" : ""}`}
            />
            {activeJobCount > 0 && (
              <span className="px-1 rounded bg-indigo-500 text-white text-[10px] font-semibold tabular-nums">
                {activeJobCount}
              </span>
            )}
          </button>
        )}
        <button
          type="button"
          onClick={() => void minimizeWindow()}
          title="Minimize"
          className="h-full w-11 flex items-center justify-center text-ink-secondary hover:text-ink-primary hover:bg-surface-hover transition-colors cursor-pointer"
        >
          <Minus className="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          onClick={() => void toggleMaximizeWindow()}
          title={isMaximized ? "Restore" : "Maximize"}
          className="h-full w-11 flex items-center justify-center text-ink-secondary hover:text-ink-primary hover:bg-surface-hover transition-colors cursor-pointer"
        >
          {isMaximized ? <Copy className="w-3 h-3" /> : <Square className="w-3 h-3" />}
        </button>
        <button
          type="button"
          onClick={() => void closeWindow()}
          title="Close"
          className="h-full w-11 flex items-center justify-center text-ink-secondary hover:text-white hover:bg-rose-600 transition-colors cursor-pointer"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
    </header>
  );
}
