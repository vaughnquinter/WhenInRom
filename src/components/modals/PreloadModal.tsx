import { useEffect, useState } from "react";
import { AlertCircle, Check, Download, Loader2, Search, X } from "lucide-react";
import { parseAppError, tauriApi } from "../../api/tauri";
import type { CatalogEntryView } from "../../types";

interface PreloadModalProps {
  open: boolean;
  onClose: () => void;
  onPreload: (catalogIds: string[]) => Promise<void>;
}

export function PreloadModal({ open, onClose, onPreload }: PreloadModalProps) {
  if (!open) return null;
  return <PreloadModalContent onClose={onClose} onPreload={onPreload} />;
}

function PreloadModalContent({ onClose, onPreload }: Omit<PreloadModalProps, "open">) {
  const [catalogState, setCatalogState] = useState<{
    loaded: boolean;
    items: CatalogEntryView[];
    error: string | null;
  }>({
    loaded: false,
    items: [],
    error: null,
  });
  const [selected, setSelected] = useState<Record<string, boolean>>({});
  const [search, setSearch] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let active = true;
    tauriApi
      .getDatCatalog()
      .then((items) => {
        if (active) setCatalogState({ loaded: true, items, error: null });
      })
      .catch((e) => {
        if (active) {
          setCatalogState({
            loaded: true,
            items: [],
            error: parseAppError(e).message,
          });
        }
      });
    return () => {
      active = false;
    };
  }, []);

  const filtered = catalogState.items.filter(
    (item) =>
      item.systemName.toLowerCase().includes(search.toLowerCase()) ||
      item.category.toLowerCase().includes(search.toLowerCase())
  );

  const selectedIds = Object.entries(selected)
    .filter(([, v]) => v)
    .map(([k]) => k);

  const toggle = (id: string) => {
    setSelected((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const handleConfirm = async () => {
    if (selectedIds.length === 0) return;
    setBusy(true);
    try {
      await onPreload(selectedIds);
      onClose();
    } catch (e) {
      setCatalogState((prev) => ({
        ...prev,
        error: parseAppError(e).message,
      }));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-6">
      <div className="w-full max-w-2xl max-h-[80vh] rounded-2xl border border-zinc-800 bg-zinc-950 flex flex-col shadow-2xl">
        <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between">
          <div>
            <h3 className="text-base font-semibold text-zinc-100">Preload DAT Files</h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Download DATs from <span className="text-zinc-300">libretro-database</span>{" "}
              (convenient, but can lag behind official No-Intro / Redump releases — use Import DAT
              Pack on Overview to load official packs).
            </p>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg text-zinc-400 hover:text-zinc-200 hover:bg-zinc-900 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="px-6 py-3 border-b border-zinc-800/80 flex items-center gap-3">
          <div className="relative flex-1">
            <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search systems (e.g. SNES, PlayStation, Game Boy)..."
              className="w-full pl-8 pr-3 py-1.5 rounded-lg bg-zinc-900 border border-zinc-800 text-xs text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-indigo-500"
            />
          </div>
          <button
            onClick={() => {
              const next: Record<string, boolean> = {};
              for (const item of filtered) {
                if (!item.alreadyImported) next[item.id] = true;
              }
              setSelected(next);
            }}
            className="px-2.5 py-1.5 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs text-zinc-300 cursor-pointer"
          >
            Select Visible
          </button>
        </div>

        <div className="flex-1 overflow-y-auto divide-y divide-zinc-800/50">
          {catalogState.error && (
            <div className="m-4 px-3.5 py-2.5 rounded-xl bg-rose-950/70 border border-rose-800/60 text-rose-200 text-xs flex items-center gap-2">
              <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
              <span>{catalogState.error}</span>
            </div>
          )}

          {!catalogState.loaded ? (
            <div className="py-12 flex items-center justify-center gap-2 text-xs text-zinc-400">
              <Loader2 className="w-4 h-4 animate-spin text-indigo-400" />
              Loading DAT catalog...
            </div>
          ) : (
            filtered.map((item) => {
              const isChecked = !!selected[item.id];
              return (
                <label
                  key={item.id}
                  className={`px-6 py-2.5 flex items-center justify-between gap-3 text-xs cursor-pointer hover:bg-zinc-900/50 ${
                    item.alreadyImported ? "opacity-55" : ""
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <input
                      type="checkbox"
                      disabled={item.alreadyImported || busy}
                      checked={item.alreadyImported || isChecked}
                      onChange={() => toggle(item.id)}
                      className="rounded border-zinc-700 bg-zinc-900 text-indigo-600 focus:ring-indigo-500"
                    />
                    <span className="font-medium text-zinc-100 truncate">{item.systemName}</span>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <span className="px-2 py-0.5 rounded bg-zinc-900 border border-zinc-800 text-[10px] text-zinc-400">
                      {item.category}
                    </span>
                    {item.alreadyImported && (
                      <span className="inline-flex items-center gap-1 text-[11px] text-emerald-400">
                        <Check className="w-3 h-3" />
                        Imported
                      </span>
                    )}
                  </div>
                </label>
              );
            })
          )}
        </div>

        <div className="px-6 py-4 border-t border-zinc-800 flex items-center justify-between">
          <span className="text-xs text-zinc-400">
            {selectedIds.length} system{selectedIds.length === 1 ? "" : "s"} selected
          </span>
          <div className="flex items-center gap-2">
            <button
              onClick={onClose}
              disabled={busy}
              className="px-3.5 py-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 text-xs font-medium text-zinc-300 cursor-pointer"
            >
              Cancel
            </button>
            <button
              onClick={() => void handleConfirm()}
              disabled={busy || selectedIds.length === 0}
              className="px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 text-white text-xs font-medium flex items-center gap-1.5 cursor-pointer"
            >
              <Download className="w-3.5 h-3.5" />
              {busy ? "Downloading..." : "Download & Import"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
