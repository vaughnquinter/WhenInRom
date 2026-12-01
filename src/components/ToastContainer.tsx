import { CheckCircle2, AlertCircle, Info, X } from "lucide-react";

export interface ToastItem {
  id: number;
  message: string;
  tone: "success" | "info" | "error";
}

interface ToastContainerProps {
  toasts: ToastItem[];
  onDismiss: (id: number) => void;
}

export function ToastContainer({ toasts, onDismiss }: ToastContainerProps) {
  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-4 right-4 z-50 flex flex-col gap-2 max-w-sm w-full pointer-events-none">
      {toasts.map((toast) => {
        const toneClasses =
          toast.tone === "error"
            ? "bg-rose-950/95 border-rose-800/80 text-rose-100"
            : toast.tone === "info"
              ? "bg-zinc-900/95 border-zinc-700/80 text-zinc-100"
              : "bg-emerald-950/95 border-emerald-800/80 text-emerald-100";

        const Icon =
          toast.tone === "error"
            ? AlertCircle
            : toast.tone === "info"
              ? Info
              : CheckCircle2;

        const iconColor =
          toast.tone === "error"
            ? "text-rose-400"
            : toast.tone === "info"
              ? "text-indigo-400"
              : "text-emerald-400";

        return (
          <div
            key={toast.id}
            className={`pointer-events-auto rounded-xl border px-3.5 py-2.5 shadow-xl backdrop-blur-md text-xs flex items-start justify-between gap-3 transition-all ${toneClasses}`}
          >
            <span className="flex items-start gap-2 min-w-0">
              <Icon className={`w-4 h-4 shrink-0 mt-0.5 ${iconColor}`} />
              <span className="leading-relaxed break-words">{toast.message}</span>
            </span>
            <button
              onClick={() => onDismiss(toast.id)}
              className="p-0.5 rounded hover:bg-white/10 transition-colors shrink-0 cursor-pointer"
              aria-label="Dismiss notification"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}
