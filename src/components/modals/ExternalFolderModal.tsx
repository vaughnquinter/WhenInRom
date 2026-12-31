import { useEffect, useMemo, useState } from "react";
import { AlertCircle, FolderOpen, FolderSearch, Loader2, X } from "lucide-react";
import { pickFolder } from "../../api/dialogs";
import { parseAppError, tauriApi } from "../../api/tauri";
import type { CatalogEntryView, FolderDiscoveryPreview, FolderMappingInput } from "../../types";

interface ExternalFolderModalProps {
  open: boolean;
  initialFolder?: string;
  onClose: () => void;
  onApply: (mainFolder: string, mappings: FolderMappingInput[]) => Promise<boolean>;
  onSwitchToImport: () => void;
}

export function ExternalFolderModal({
  open,
  initialFolder,
  onClose,
  onApply,
  onSwitchToImport,
}: ExternalFolderModalProps) {
  if (!open) return null;
  return (
    <ExternalFolderModalContent
      initialFolder={initialFolder}
      onClose={onClose}
      onApply={onApply}
      onSwitchToImport={onSwitchToImport}
    />
  );
}

function ExternalFolderModalContent({
  initialFolder,
  onClose,
  onApply,
  onSwitchToImport,
}: Omit<ExternalFolderModalProps, "open">) {
  const [catalog, setCatalog] = useState<CatalogEntryView[]>([]);
  const [preview, setPreview] = useState<FolderDiscoveryPreview | null>(null);
  const [includedMatchedPaths, setIncludedMatchedPaths] = useState<Record<string, boolean>>({});
  const [unmatchedMappings, setUnmatchedMappings] = useState<Record<string, string>>({});
  const [loading, setLoading] = useState(false);
  const [applying, setApplying] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    void tauriApi
      .getDatCatalog()
      .then((items) => {
        if (active) setCatalog(items);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  const loadPreviewForFolder = async (folder: string) => {
    setLoading(true);
    setError(null);
    try {
      const res = await tauriApi.previewRomFolder(folder);
      setPreview(res);
      const nextIncluded: Record<string, boolean> = {};
      for (const m of res.matched) {
        nextIncluded[m.folderPath] = true;
      }
      setIncludedMatchedPaths(nextIncluded);
      setUnmatchedMappings({});
    } catch (e) {
      setError(parseAppError(e).message);
    } finally {
      setLoading(false);
    }
  };

  const handleBrowse = async () => {
    const picked = await pickFolder("Select Main ROMs Folder to Discover Subfolders");
    if (picked) {
      await loadPreviewForFolder(picked);
    }
  };

  const coreCatalog = useMemo(() => catalog.filter((c) => c.tier === "core"), [catalog]);
  const extendedCatalog = useMemo(() => catalog.filter((c) => c.tier === "extended"), [catalog]);

  const mappings = useMemo((): FolderMappingInput[] => {
    if (!preview) return [];
    const out: FolderMappingInput[] = [];
    for (const m of preview.matched) {
      if (m.catalogId && includedMatchedPaths[m.folderPath]) {
        out.push({ catalogId: m.catalogId, folderPath: m.folderPath });
      }
    }
    for (const u of preview.unmatched) {
      const mappedId = unmatchedMappings[u.folderPath];
      if (mappedId) {
        out.push({ catalogId: mappedId, folderPath: u.folderPath });
      }
    }
    return out;
  }, [preview, includedMatchedPaths, unmatchedMappings]);

  const usedCatalogIds = useMemo(() => {
    const set = new Set<string>();
    if (!preview) return set;
    for (const m of preview.matched) {
      if (m.catalogId && includedMatchedPaths[m.folderPath]) {
        set.add(m.catalogId);
      }
    }
    for (const id of Object.values(unmatchedMappings)) {
      if (id) set.add(id);
    }
    return set;
  }, [preview, includedMatchedPaths, unmatchedMappings]);

  const handleConfirm = async () => {
    if (!preview || mappings.length === 0) return;
    setApplying(true);
    setError(null);
    const ok = await onApply(preview.mainFolder, mappings);
    setApplying(false);
    if (ok) {
      onClose();
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-6">
      <div className="w-full max-w-2xl max-h-[82vh] rounded-2xl border border-border-subtle bg-surface-card flex flex-col shadow-2xl">
        <div className="px-6 py-4 border-b border-border-subtle flex items-center justify-between gap-4">
          <div>
            <h3 className="text-base font-semibold text-ink-primary flex items-center gap-2">
              <FolderSearch className="w-4 h-4 text-emerald-500" />
              Connect External Console Folders
            </h3>
            <p className="text-xs text-ink-secondary mt-0.5">
              Preview and map subfolders to track in place without moving or renaming any files.
            </p>
          </div>
          <button
            type="button"
            disabled={applying}
            onClick={onClose}
            className="p-1.5 rounded-lg text-ink-secondary hover:text-ink-primary hover:bg-surface-hover cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-6 space-y-4">
          {error && (
            <div className="px-3.5 py-2.5 rounded-xl bg-rose-500/15 border border-rose-500/35 text-rose-400 text-xs flex items-center gap-2">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span>{error}</span>
            </div>
          )}

          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border-subtle bg-surface-elevated p-3">
            <div className="min-w-0">
              <div className="text-[11px] font-semibold text-ink-secondary">Root Folder</div>
              <div className="text-xs font-mono text-ink-primary truncate mt-0.5">
                {preview?.mainFolder || initialFolder || "No folder selected"}
              </div>
            </div>
            <div className="flex items-center gap-2 shrink-0">
              {initialFolder && !preview && (
                <button
                  type="button"
                  disabled={loading}
                  onClick={() => void loadPreviewForFolder(initialFolder)}
                  className="px-3 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium cursor-pointer"
                >
                  Scan Current Folder
                </button>
              )}
              <button
                type="button"
                disabled={loading}
                onClick={() => void handleBrowse()}
                className="px-3 py-1.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs text-ink-primary flex items-center gap-1.5 cursor-pointer"
              >
                <FolderOpen className="w-3.5 h-3.5" />
                Browse...
              </button>
            </div>
          </div>

          {loading ? (
            <div className="py-10 flex items-center justify-center gap-2 text-xs text-ink-secondary">
              <Loader2 className="w-4 h-4 animate-spin text-indigo-400" />
              Scanning subfolders...
            </div>
          ) : !preview ? (
            <div className="py-10 text-center text-xs text-ink-muted">
              Pick a parent folder containing console subfolders (e.g.{" "}
              <code className="font-mono">snes</code>, <code className="font-mono">gba</code>,{" "}
              <code className="font-mono">psx</code>) to preview matches.
            </div>
          ) : preview.matched.length === 0 && preview.unmatched.length === 0 ? (
            <div className="py-8 px-4 rounded-xl border border-border-subtle bg-surface-base text-center space-y-3">
              <p className="text-xs text-ink-secondary">
                No console subfolders were found in this folder. If these are loose ROM files, use{" "}
                <strong className="text-ink-primary">Import Folder...</strong> to hash and sort them
                instead.
              </p>
              <button
                type="button"
                onClick={() => {
                  onClose();
                  onSwitchToImport();
                }}
                className="px-3.5 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium cursor-pointer"
              >
                Import Folder Instead...
              </button>
            </div>
          ) : (
            <div className="rounded-xl border border-border-subtle bg-surface-base p-3 space-y-3">
              {preview.matched.length > 0 && (
                <div className="space-y-1.5">
                  <div className="text-[11px] font-semibold text-ink-secondary px-1">
                    Recognized console folders ({preview.matched.length})
                  </div>
                  {preview.matched.map((m) => {
                    const checked = !!includedMatchedPaths[m.folderPath];
                    return (
                      <label
                        key={m.folderPath}
                        className="flex items-center justify-between gap-3 px-2.5 py-1.5 rounded-lg bg-surface-card border border-border-subtle text-xs cursor-pointer"
                      >
                        <span className="flex items-center gap-2 min-w-0">
                          <input
                            type="checkbox"
                            checked={checked}
                            onChange={() =>
                              setIncludedMatchedPaths((prev) => ({
                                ...prev,
                                [m.folderPath]: !prev[m.folderPath],
                              }))
                            }
                            className="rounded border-border-strong accent-indigo-600"
                          />
                          <span className="text-ink-primary font-medium truncate">
                            {m.systemName ?? m.folderName}
                          </span>
                          <span className="text-ink-muted truncate">({m.folderName})</span>
                        </span>
                        <span
                          className={`text-[10px] shrink-0 ${
                            m.hasFiles ? "text-emerald-500" : "text-ink-muted"
                          }`}
                        >
                          {m.hasFiles ? "Has files" : "Empty"}
                        </span>
                      </label>
                    );
                  })}
                </div>
              )}

              {preview.unmatched.length > 0 && (
                <div className="space-y-1.5">
                  <div className="text-[11px] font-semibold text-amber-500 px-1">
                    Unrecognized folders ({preview.unmatched.length}) — map or skip
                  </div>
                  {preview.unmatched.map((u) => {
                    const currentVal = unmatchedMappings[u.folderPath] ?? "";
                    return (
                      <div
                        key={u.folderPath}
                        className="flex flex-wrap items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-surface-card border border-border-subtle text-xs"
                      >
                        <span className="text-ink-primary truncate">
                          {u.folderName}{" "}
                          <span className="text-ink-muted">
                            ({u.hasFiles ? "has files" : "empty"})
                          </span>
                        </span>
                        <select
                          value={currentVal}
                          onChange={(e) =>
                            setUnmatchedMappings((prev) => ({
                              ...prev,
                              [u.folderPath]: e.target.value,
                            }))
                          }
                          className="px-2 py-1 rounded bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
                        >
                          <option value="">Skip folder</option>
                          <optgroup label="Popular Consoles">
                            {coreCatalog.map((c) => {
                              const taken = usedCatalogIds.has(c.id) && currentVal !== c.id;
                              return (
                                <option key={c.id} value={c.id} disabled={taken}>
                                  {c.systemName}
                                  {taken ? " (already mapped)" : ""}
                                </option>
                              );
                            })}
                          </optgroup>
                          {extendedCatalog.length > 0 && (
                            <optgroup label="All Other Supported Systems (Libretro-DB)">
                              {extendedCatalog.map((c) => {
                                const taken = usedCatalogIds.has(c.id) && currentVal !== c.id;
                                return (
                                  <option key={c.id} value={c.id} disabled={taken}>
                                    {c.systemName}
                                    {taken ? " (already mapped)" : ""}
                                  </option>
                                );
                              })}
                            </optgroup>
                          )}
                        </select>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}
        </div>

        <div className="px-6 py-4 border-t border-border-subtle flex items-center justify-between">
          <span className="text-xs text-ink-secondary">
            {mappings.length} folder{mappings.length === 1 ? "" : "s"} selected
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={applying}
              onClick={onClose}
              className="px-3.5 py-2 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary cursor-pointer"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={applying || mappings.length === 0}
              onClick={() => void handleConfirm()}
              className="px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-medium flex items-center gap-1.5 cursor-pointer"
            >
              {applying && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
              Link &amp; Scan
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
