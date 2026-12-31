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

type TierFilter = "core" | "extended" | "all";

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
  const [tierFilter, setTierFilter] = useState<TierFilter>("core");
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

  const coreCount = catalogState.items.filter((i) => i.tier === "core").length;
  const extendedCount = catalogState.items.filter((i) => i.tier === "extended").length;
  const totalCount = catalogState.items.length;
  const trimmedSearch = search.trim().toLowerCase();

  const filtered = catalogState.items.filter((item) => {
    if (trimmedSearch.length > 0) {
      return (
        item.systemName.toLowerCase().includes(trimmedSearch) ||
        item.category.toLowerCase().includes(trimmedSearch) ||
        item.id.toLowerCase().includes(trimmedSearch)
      );
    }
    if (tierFilter === "all") return true;
    return item.tier === tierFilter;
  });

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
      <div className="w-full max-w-2xl max-h-[82vh] rounded-2xl border border-border-subtle bg-surface-card flex flex-col shadow-2xl">
        <div className="px-6 py-4 border-b border-border-subtle flex items-center justify-between gap-4">
          <div>
            <h3 className="text-base font-semibold text-ink-primary">Add / Preload Consoles</h3>
            <p className="text-xs text-ink-secondary mt-0.5">
              Choose from popular consoles or the full{" "}
              <span className="text-ink-primary font-medium">libretro-database</span> No-Intro &amp;
              Redump catalog. Search always covers all systems.
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg text-ink-secondary hover:text-ink-primary hover:bg-surface-hover cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="px-6 py-3 border-b border-border-subtle space-y-2.5">
          <div className="flex items-center gap-3">
            <div className="relative flex-1">
              <Search className="w-3.5 h-3.5 text-ink-muted absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search all systems (e.g. SNES, X68000, Wii U, CD-i, PC-98)..."
                className="w-full pl-8 pr-3 py-1.5 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary placeholder:text-ink-muted focus:outline-none focus:border-indigo-500"
              />
            </div>
            <button
              type="button"
              onClick={() => {
                const next: Record<string, boolean> = { ...selected };
                for (const item of filtered) {
                  if (!item.alreadyImported) next[item.id] = true;
                }
                setSelected(next);
              }}
              className="px-2.5 py-1.5 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs text-ink-primary cursor-pointer shrink-0"
            >
              Select Visible
            </button>
          </div>

          <div className="flex items-center gap-1.5 text-xs">
            {(
              [
                { id: "core", label: `Popular (${coreCount})` },
                { id: "extended", label: `Extended (${extendedCount})` },
                { id: "all", label: `All (${totalCount})` },
              ] as const
            ).map((tab) => (
              <button
                key={tab.id}
                type="button"
                onClick={() => setTierFilter(tab.id)}
                className={`px-2.5 py-1 rounded-lg font-medium border transition-colors cursor-pointer ${
                  trimmedSearch.length === 0 && tierFilter === tab.id
                    ? "bg-indigo-500/15 border-indigo-500/40 text-indigo-400"
                    : "bg-surface-elevated border-border-subtle text-ink-secondary hover:text-ink-primary"
                }`}
              >
                {tab.label}
              </button>
            ))}
            {trimmedSearch.length > 0 && (
              <span className="ml-auto text-[11px] text-ink-muted">
                Showing {filtered.length} match{filtered.length === 1 ? "" : "es"} across all
                systems
              </span>
            )}
          </div>
        </div>

        <div className="flex-1 overflow-y-auto divide-y divide-border-subtle/60">
          {catalogState.error && (
            <div className="m-4 px-3.5 py-2.5 rounded-xl bg-rose-500/15 border border-rose-500/35 text-rose-400 text-xs flex items-center gap-2">
              <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
              <span>{catalogState.error}</span>
            </div>
          )}

          {!catalogState.loaded ? (
            <div className="py-12 flex items-center justify-center gap-2 text-xs text-ink-secondary">
              <Loader2 className="w-4 h-4 animate-spin text-indigo-400" />
              Loading DAT catalog...
            </div>
          ) : filtered.length === 0 ? (
            <div className="py-12 text-center text-xs text-ink-muted">
              No systems match &quot;{search}&quot;.
            </div>
          ) : (
            filtered.map((item) => {
              const isChecked = !!selected[item.id];
              return (
                <label
                  key={item.id}
                  className={`px-6 py-2.5 flex items-center justify-between gap-3 text-xs cursor-pointer hover:bg-surface-hover/50 ${
                    item.alreadyImported ? "opacity-55" : ""
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <input
                      type="checkbox"
                      disabled={item.alreadyImported || busy}
                      checked={item.alreadyImported || isChecked}
                      onChange={() => toggle(item.id)}
                      className="rounded border-border-strong accent-indigo-600"
                    />
                    <span className="font-medium text-ink-primary truncate">{item.systemName}</span>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    {item.tier === "extended" && (
                      <span className="px-2 py-0.5 rounded bg-surface-elevated border border-border-subtle text-[10px] text-ink-muted">
                        Extended
                      </span>
                    )}
                    <span className="px-2 py-0.5 rounded bg-surface-base border border-border-subtle text-[10px] text-ink-secondary">
                      {item.category}
                    </span>
                    {item.alreadyImported && (
                      <span className="inline-flex items-center gap-1 text-[11px] text-emerald-500">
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

        <div className="px-6 py-4 border-t border-border-subtle flex items-center justify-between">
          <span className="text-xs text-ink-secondary">
            {selectedIds.length} system{selectedIds.length === 1 ? "" : "s"} selected
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              disabled={busy}
              className="px-3.5 py-2 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary cursor-pointer"
            >
              Cancel
            </button>
            <button
              type="button"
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
