import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import type { ToastItem } from "../../state/useToasts";

interface ToastContainerProps {
  toasts: ToastItem[];
  onDismiss: (id: number) => void;
}

export function ToastContainer({ toasts, onDismiss }: ToastContainerProps) {
  if (toasts.length === 0) return null;

  return (
    <div
      aria-live="polite"
      className="fixed bottom-10 right-5 z-[60] flex flex-col gap-2 max-w-sm w-full pointer-events-none"
    >
      {toasts.map((toast) => {
        const toneClasses =
          toast.tone === "success"
            ? "bg-surface-elevated border-emerald-500/40 text-ink-primary"
            : toast.tone === "error"
              ? "bg-surface-elevated border-rose-500/40 text-ink-primary"
              : "bg-surface-elevated border-border-strong text-ink-primary";

        return (
          <div
            key={toast.id}
            className={`pointer-events-auto rounded-xl border px-3.5 py-2.5 shadow-xl backdrop-blur-md flex items-start gap-2.5 text-xs ${toneClasses}`}
          >
            {toast.tone === "success" && (
              <CheckCircle2 className="w-4 h-4 text-emerald-500 shrink-0 mt-0.5" />
            )}
            {toast.tone === "error" && (
              <AlertCircle className="w-4 h-4 text-rose-500 shrink-0 mt-0.5" />
            )}
            {toast.tone === "info" && <Info className="w-4 h-4 text-indigo-400 shrink-0 mt-0.5" />}
            <span className="flex-1 leading-relaxed">{toast.message}</span>
            {toast.action && (
              <button
                type="button"
                onClick={() => {
                  toast.action?.onClick();
                  onDismiss(toast.id);
                }}
                className="px-2 py-0.5 rounded-md bg-indigo-500/15 hover:bg-indigo-500/25 border border-indigo-500/30 text-indigo-400 font-semibold text-[11px] shrink-0 cursor-pointer"
              >
                {toast.action.label}
              </button>
            )}
            <button
              type="button"
              onClick={() => onDismiss(toast.id)}
              className="p-0.5 rounded hover:bg-surface-hover text-ink-muted hover:text-ink-primary shrink-0 cursor-pointer"
              title="Dismiss"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}
