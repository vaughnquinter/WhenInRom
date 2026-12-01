import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Loader2, AlertCircle, X } from "lucide-react";
import { api } from "./api";
import type {
  DiscoverResult,
  ExtraFileView,
  FileOpPreview,
  FileOpResult,
  IngestProgress,
  IngestResult,
  OrganizeOptions,
  ScanProgress,
  SystemSummary,
} from "./types";
import { Sidebar, type NavTab } from "./components/Sidebar";
import { Overview } from "./components/Overview";
import { SystemDetail } from "./components/SystemDetail";
import { MissingTracker } from "./components/MissingTracker";
import { ExtrasView } from "./components/ExtrasView";
import { SettingsView } from "./components/SettingsView";
import { PreloadModal } from "./components/PreloadModal";
import { FileOpModal } from "./components/FileOpModal";
import { DropIngestOverlay } from "./components/DropIngestOverlay";
import { Titlebar } from "./components/Titlebar";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { ToastContainer, type ToastItem } from "./components/ToastContainer";
import { ConfirmModal } from "./components/ConfirmModal";
import { ActivityModal } from "./components/ActivityModal";
import { QuickJumpModal } from "./components/QuickJumpModal";

const ACTIVE_TAB_STORAGE_KEY = "wheninrom.activeTab";

function loadSavedTab(): NavTab {
  try {
    const raw = localStorage.getItem(ACTIVE_TAB_STORAGE_KEY);
    if (!raw) return { kind: "overview" };
    const parsed = JSON.parse(raw) as NavTab;
    if (parsed && typeof parsed === "object" && "kind" in parsed) {
      return parsed;
    }
  } catch {
    // Ignore invalid storage
  }
  return { kind: "overview" };
}

export function App() {
  const [systems, setSystems] = useState<SystemSummary[]>([]);
  const [systemsLoading, setSystemsLoading] = useState(true);
  const [extras, setExtras] = useState<ExtraFileView[]>([]);
  const [extrasLoading, setExtrasLoading] = useState(false);
  const [extrasError, setExtrasError] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<NavTab>(loadSavedTab);
  const [showEmptyFolders, setShowEmptyFolders] = useState(true);
  const [oneG1rEnabled, setOneG1rEnabled] = useState(false);
  const [preloadOpen, setPreloadOpen] = useState(false);
  const [activityOpen, setActivityOpen] = useState(false);
  const [quickJumpOpen, setQuickJumpOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<SystemSummary | null>(null);
  const [isScanning, setIsScanning] = useState(false);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const nextToastId = useRef(1);

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const pushToast = useCallback(
    (message: string, tone: ToastItem["tone"] = "success") => {
      const id = nextToastId.current++;
      setToasts((prev) => [...prev.slice(-3), { id, message, tone }]);
      setTimeout(() => {
        setToasts((prev) => prev.filter((t) => t.id !== id));
      }, 4500);
    },
    []
  );

  const setNotice = useCallback(
    (message: string | null) => {
      if (message) {
        pushToast(message, "success");
      }
    },
    [pushToast]
  );

  useEffect(() => {
    try {
      localStorage.setItem(ACTIVE_TAB_STORAGE_KEY, JSON.stringify(activeTab));
    } catch {
      // Ignore storage errors
    }
  }, [activeTab]);

  useEffect(() => {
    if (
      !systemsLoading &&
      activeTab.kind === "system" &&
      !systems.some((s) => s.id === activeTab.systemId)
    ) {
      setActiveTab({ kind: "overview" });
    }
  }, [systemsLoading, systems, activeTab]);
  const [refreshKey, setRefreshKey] = useState(0);
  const [isDraggingDrop, setIsDraggingDrop] = useState(false);
  const [ingesting, setIngesting] = useState(false);
  const ingestingRef = useRef(false);
  const [ingestProgress, setIngestProgress] = useState<IngestProgress | null>(null);
  const [ingestResult, setIngestResult] = useState<IngestResult | null>(null);
  const [showIngestDetails, setShowIngestDetails] = useState(false);
  const [fileOpModal, setFileOpModal] = useState<{
    open: boolean;
    kind: "rename" | "move_wrong_system" | "move_duplicates" | "organize";
    title: string;
    description: string;
    confirmLabel: string;
    systemId?: number;
    organizeOptions?: OrganizeOptions;
    alsoHideEmpty?: boolean;
    preview: FileOpPreview | null;
    loading: boolean;
  }>({
    open: false,
    kind: "rename",
    title: "",
    description: "",
    confirmLabel: "",
    preview: null,
    loading: false,
  });

  const loadSystems = useCallback(async () => {
    try {
      const list = await api.getSystems();
      setSystems(list);
    } catch (e) {
      setError(String(e));
    } finally {
      setSystemsLoading(false);
    }
  }, []);

  const loadExtras = useCallback(async () => {
    setExtrasLoading(true);
    setExtrasError(null);
    try {
      const list = await api.getExtras();
      setExtras(list);
    } catch (e) {
      setExtrasError(String(e));
    } finally {
      setExtrasLoading(false);
    }
  }, []);

  useEffect(() => {
    const raf = requestAnimationFrame(() => {
      try {
        getCurrentWindow()
          .show()
          .catch(() => {});
      } catch {
        // Ignore when running outside Tauri
      }
    });
    return () => cancelAnimationFrame(raf);
  }, []);

  const scanAllRef = useRef<() => void>(() => {});
  const isScanningRef = useRef(false);
  isScanningRef.current = isScanning;

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setQuickJumpOpen((prev) => !prev);
      } else if (mod && e.key === ",") {
        e.preventDefault();
        setActiveTab({ kind: "settings" });
      } else if (e.key === "F5" || (mod && e.key.toLowerCase() === "r")) {
        e.preventDefault();
        if (!isScanningRef.current) {
          scanAllRef.current();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    loadSystems();
    api
      .getSettings()
      .then((s) => {
        setShowEmptyFolders(!s.hideEmptyConsoles);
        setOneG1rEnabled(s.oneG1rEnabled);
      })
      .catch(() => {});
    const unlistenProgress = listen<ScanProgress>("scan-progress", (event) => {
      setProgress(event.payload);
    });
    const unlistenIngest = listen<IngestProgress>("ingest-progress", (event) => {
      setIngestProgress(event.payload);
    });
    const unlistenStartupSync = listen<boolean>("startup-sync-complete", (event) => {
      if (event.payload) {
        loadSystems();
        setRefreshKey((k) => k + 1);
      }
    });
    let cancelled = false;
    let unlistenDrag: (() => void) | undefined;
    try {
      getCurrentWindow()
        .onDragDropEvent(async (event) => {
          if (cancelled) return;
          if (event.payload.type === "enter" || event.payload.type === "over") {
            setIsDraggingDrop(true);
          } else if (event.payload.type === "leave") {
            setIsDraggingDrop(false);
          } else if (event.payload.type === "drop") {
            setIsDraggingDrop(false);
            const droppedPaths = event.payload.paths;
            if (!droppedPaths || droppedPaths.length === 0) return;
            if (ingestingRef.current) return;
            ingestingRef.current = true;
            setIngesting(true);
            setIngestProgress(null);
            setIngestResult(null);
            setShowIngestDetails(false);
            setError(null);
            try {
              const res = await api.ingestDroppedPaths(droppedPaths);
              setIngestResult(res);
              await loadSystems();
              setRefreshKey((k) => k + 1);
            } catch (e) {
              setError(String(e));
            } finally {
              ingestingRef.current = false;
              setIngesting(false);
              setIngestProgress(null);
            }
          }
        })
        .then((fn) => {
          if (cancelled) {
            fn();
          } else {
            unlistenDrag = fn;
          }
        })
        .catch(() => {});
    } catch {
      // Ignore when running outside Tauri
    }
    return () => {
      cancelled = true;
      unlistenProgress.then((fn) => fn());
      unlistenIngest.then((fn) => fn());
      unlistenStartupSync.then((fn) => fn());
      if (unlistenDrag) unlistenDrag();
    };
  }, [loadSystems]);

  const handleToggleOneG1r = useCallback(
    async (nextEnabled?: boolean) => {
      const target = nextEnabled ?? !oneG1rEnabled;
      setOneG1rEnabled(target);
      try {
        const s = await api.getSettings();
        await api.saveSettings({ ...s, oneG1rEnabled: target });
        await loadSystems();
        setRefreshKey((k) => k + 1);
      } catch (e) {
        setError(String(e));
      }
    },
    [oneG1rEnabled, loadSystems]
  );

  const handleToggleShowEmpty = useCallback(async (nextShowEmpty?: boolean) => {
    setShowEmptyFolders((prev) => {
      const targetShow = nextShowEmpty ?? !prev;
      api
        .getSettings()
        .then((s) =>
          api.saveSettings({ ...s, hideEmptyConsoles: !targetShow })
        )
        .then(() => setRefreshKey((k) => k + 1))
        .catch((e) => setError(String(e)));
      return targetShow;
    });
  }, []);

  useEffect(() => {
    loadExtras();
  }, [loadExtras, refreshKey]);

  const extraCounts = useMemo(
    () =>
      extras.reduce<Record<string, number>>((acc, ex) => {
        acc[ex.classification] = (acc[ex.classification] ?? 0) + 1;
        return acc;
      }, {}),
    [extras]
  );

  const handleImportDats = async () => {
    try {
      const paths = await api.pickDatFiles();
      if (paths.length === 0) return;
      const imported = await api.importDatFiles(paths);
      await loadSystems();
      setRefreshKey((k) => k + 1);
      if (imported.length === 1) {
        setActiveTab({ kind: "system", systemId: imported[0].id });
      }
    } catch (e) {
      setError(String(e));
    }
  };

  const handleImportDatPackZip = async () => {
    try {
      const zipPath = await api.pickDatPackZip();
      if (!zipPath) return;
      setIsScanning(true);
      setError(null);
      setNotice(null);
      const imported = await api.importDatPack(zipPath);
      await loadSystems();
      setRefreshKey((k) => k + 1);
      setNotice(
        `Imported ${imported.length} DAT${imported.length === 1 ? "" : "s"} from pack.`
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setIsScanning(false);
      setProgress(null);
    }
  };

  const handleImportDatPackFolder = async () => {
    try {
      const folder = await api.pickFolder("Select Folder Containing .dat / .xml Files");
      if (!folder) return;
      setIsScanning(true);
      setError(null);
      setNotice(null);
      const imported = await api.importDatPack(folder);
      await loadSystems();
      setRefreshKey((k) => k + 1);
      setNotice(
        `Imported ${imported.length} DAT${imported.length === 1 ? "" : "s"} from folder.`
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setIsScanning(false);
      setProgress(null);
    }
  };

  const handlePreloadDats = async (catalogIds: string[]) => {
    setIsScanning(true);
    setError(null);
    try {
      const imported = await api.preloadDats(catalogIds);
      await loadSystems();
      setRefreshKey((k) => k + 1);
      setNotice(
        `Preloaded ${imported.length} DAT${imported.length === 1 ? "" : "s"} from libretro-database.`
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setIsScanning(false);
      setProgress(null);
    }
  };

  const handlePickMainFolder = async () => {
    try {
      const folder = await api.pickFolder(
        "Select Main ROMs Folder (containing system subfolders)"
      );
      if (!folder) return;
      setIsScanning(true);
      setError(null);
      setNotice(null);

      const res: DiscoverResult = await api.discoverMainRomFolder(folder, true);
      await loadSystems();
      await api.scanAllSystems();
      await loadSystems();
      setRefreshKey((k) => k + 1);

      const unmatchedText =
        res.unmatchedFolders.length > 0
          ? ` Unmatched subfolders: ${res.unmatchedFolders.join(", ")}.`
          : "";
      setNotice(
        `Matched ${res.matchedCount} system folder${res.matchedCount === 1 ? "" : "s"} (${res.downloadedCount} DAT${res.downloadedCount === 1 ? "" : "s"} downloaded).${unmatchedText}`
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setIsScanning(false);
      setProgress(null);
    }
  };

  const handleLoadSample = async () => {
    try {
      const sample = await api.loadSampleDat();
      await loadSystems();
      setActiveTab({ kind: "system", systemId: sample.id });
    } catch (e) {
      setError(String(e));
    }
  };

  const handleLinkFolder = async (systemId: number) => {
    try {
      const folder = await api.pickFolder("Select ROM Folder for System");
      if (!folder) return;
      await api.setSystemFolder(systemId, folder);
      await loadSystems();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleScanSystem = async (systemId: number) => {
    setIsScanning(true);
    setError(null);
    try {
      await api.scanSystem(systemId);
      await loadSystems();
      setRefreshKey((k) => k + 1);
    } catch (e) {
      setError(String(e));
    } finally {
      setIsScanning(false);
      setProgress(null);
    }
  };

  const handleScanAll = async () => {
    setIsScanning(true);
    setError(null);
    try {
      await api.scanAllSystems();
    } catch (e) {
      setError(String(e));
    } finally {
      await loadSystems();
      setRefreshKey((k) => k + 1);
      setIsScanning(false);
      setProgress(null);
    }
  };
  scanAllRef.current = handleScanAll;

  const handleRefreshSystemDat = async (systemId: number) => {
    setIsScanning(true);
    setError(null);
    setNotice(null);
    try {
      const updated = await api.refreshSystemDat(systemId);
      await loadSystems();
      setRefreshKey((k) => k + 1);
      setNotice(
        `Refreshed "${updated.name}" (${updated.totalRoms.toLocaleString()} ROMs in DAT).`
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setIsScanning(false);
      setProgress(null);
    }
  };

  const handleReplaceSystemDat = async (systemId: number) => {
    try {
      const filePath = await api.pickSingleDatFile();
      if (!filePath) return;
      setIsScanning(true);
      setError(null);
      setNotice(null);
      const updated = await api.refreshSystemDat(systemId, filePath);
      await loadSystems();
      setRefreshKey((k) => k + 1);
      setNotice(
        `Replaced DAT for "${updated.name}" (${updated.totalRoms.toLocaleString()} ROMs in DAT).`
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setIsScanning(false);
      setProgress(null);
    }
  };

  const handleRefreshAllDats = async () => {
    setIsScanning(true);
    setError(null);
    setNotice(null);
    try {
      const updated = await api.refreshAllDats();
      setSystems(updated);
      setRefreshKey((k) => k + 1);
      setNotice(
        `Refreshed DATs across ${updated.length} system${updated.length === 1 ? "" : "s"}.`
      );
    } catch (e) {
      setError(String(e));
      await loadSystems();
      setRefreshKey((k) => k + 1);
    } finally {
      setIsScanning(false);
      setProgress(null);
    }
  };

  const handleDeleteSystem = (systemId: number) => {
    const sys = systems.find((s) => s.id === systemId) ?? null;
    setDeleteTarget(sys);
  };

  const confirmDeleteSystem = async () => {
    if (!deleteTarget) return;
    const target = deleteTarget;
    setDeleteTarget(null);
    try {
      await api.deleteSystem(target.id);
      if (activeTab.kind === "system" && activeTab.systemId === target.id) {
        setActiveTab({ kind: "overview" });
      }
      await loadSystems();
      setRefreshKey((k) => k + 1);
      pushToast(`Removed "${target.name}" from library.`);
    } catch (e) {
      setError(String(e));
    }
  };

  const openRenameModal = async (systemId: number) => {
    const sys = systems.find((s) => s.id === systemId);
    setFileOpModal({
      open: true,
      kind: "rename",
      title: `Canonical Rename — ${sys?.name ?? "System"}`,
      description:
        "Renames matched ROM files (and single-file .zip archives) to match their canonical DAT names.",
      confirmLabel: "Rename Files",
      systemId,
      preview: null,
      loading: true,
    });
    try {
      const preview = await api.previewCanonicalRename(systemId);
      setFileOpModal((prev) => ({ ...prev, preview, loading: false }));
    } catch (e) {
      setError(String(e));
      setFileOpModal((prev) => ({ ...prev, open: false, loading: false }));
    }
  };

  const openMoveWrongSystemModal = async () => {
    setFileOpModal({
      open: true,
      kind: "move_wrong_system",
      title: "Move Wrong-System ROMs",
      description:
        "Moves files matched to another system's DAT into that system's linked ROM folder.",
      confirmLabel: "Move Files",
      preview: null,
      loading: true,
    });
    try {
      const preview = await api.previewMoveWrongSystem();
      setFileOpModal((prev) => ({ ...prev, preview, loading: false }));
    } catch (e) {
      setError(String(e));
      setFileOpModal((prev) => ({ ...prev, open: false, loading: false }));
    }
  };

  const openMoveDuplicatesModal = async () => {
    setFileOpModal({
      open: true,
      kind: "move_duplicates",
      title: "Move Duplicate Files",
      description:
        "Moves duplicate files into a _duplicates subfolder inside each system's ROM folder (ignored by future scans).",
      confirmLabel: "Move Duplicates",
      preview: null,
      loading: true,
    });
    try {
      const preview = await api.previewMoveDuplicates();
      setFileOpModal((prev) => ({ ...prev, preview, loading: false }));
    } catch (e) {
      setError(String(e));
      setFileOpModal((prev) => ({ ...prev, open: false, loading: false }));
    }
  };

  const openOrganizeModal = async (
    options: OrganizeOptions,
    title: string,
    description: string,
    alsoHideEmpty = false
  ) => {
    setFileOpModal({
      open: true,
      kind: "organize",
      title,
      description,
      confirmLabel: "Apply Changes",
      organizeOptions: options,
      alsoHideEmpty,
      preview: null,
      loading: true,
    });
    try {
      const preview = await api.previewOrganizeCollection(options);
      setFileOpModal((prev) => ({ ...prev, preview, loading: false }));
    } catch (e) {
      setError(String(e));
      setFileOpModal((prev) => ({ ...prev, open: false, loading: false }));
    }
  };

  const handleConfirmFileOp = async () => {
    setError(null);
    setNotice(null);
    let res: FileOpResult;
    if (fileOpModal.kind === "rename" && fileOpModal.systemId != null) {
      res = await api.applyCanonicalRename(fileOpModal.systemId);
      setNotice(
        `Renamed ${res.succeeded} file${res.succeeded === 1 ? "" : "s"}${res.skipped > 0 ? ` (${res.skipped} skipped)` : ""}.`
      );
    } else if (fileOpModal.kind === "move_wrong_system") {
      res = await api.applyMoveWrongSystem();
      setNotice(
        `Moved ${res.succeeded} wrong-system file${res.succeeded === 1 ? "" : "s"}${res.skipped > 0 ? ` (${res.skipped} skipped)` : ""}. Re-scan destination systems to verify them.`
      );
    } else if (fileOpModal.kind === "organize" && fileOpModal.organizeOptions) {
      res = await api.applyOrganizeCollection(fileOpModal.organizeOptions);
      if (fileOpModal.alsoHideEmpty) {
        const s = await api.getSettings();
        await api.saveSettings({ ...s, hideEmptyConsoles: true });
        setShowEmptyFolders(false);
      }
      setNotice(
        `Organized ${res.succeeded} system folder${res.succeeded === 1 ? "" : "s"}${res.skipped > 0 ? ` (${res.skipped} skipped)` : ""}.`
      );
    } else {
      res = await api.applyMoveDuplicates();
      setNotice(
        `Moved ${res.succeeded} duplicate file${res.succeeded === 1 ? "" : "s"} to _duplicates${res.skipped > 0 ? ` (${res.skipped} skipped)` : ""}.`
      );
    }
    if (res.errors.length > 0) {
      setError(`Some items failed: ${res.errors.slice(0, 3).join("; ")}`);
    }
    await loadSystems();
    setRefreshKey((k) => k + 1);
  };

  const handleCancelOperation = async () => {
    try {
      await api.cancelActiveOperation();
      pushToast("Cancelling operation...", "info");
    } catch {
      // Ignore
    }
  };

  const activeSystem =
    activeTab.kind === "system"
      ? systems.find((s) => s.id === activeTab.systemId)
      : undefined;

  return (
    <div className="h-screen w-screen overflow-hidden bg-zinc-950 text-zinc-100 flex flex-col">
      <Titlebar
        ingesting={ingesting}
        ingestProgress={ingestProgress}
        ingestResult={ingestResult}
        onCancelIngest={handleCancelOperation}
        onOpenIngestDetails={() => setShowIngestDetails(true)}
        onDismissIngestResult={() => {
          setIngestResult(null);
          setShowIngestDetails(false);
        }}
      />
      <div className="flex-1 min-h-0 flex overflow-hidden">
        <Sidebar
        systems={systems}
        extraCounts={extraCounts}
        activeTab={activeTab}
        showEmptyFolders={showEmptyFolders}
        oneG1rEnabled={oneG1rEnabled}
        onToggleShowEmpty={() => handleToggleShowEmpty()}
        onToggleOneG1r={() => handleToggleOneG1r()}
        onSelectTab={setActiveTab}
        onPickMainFolder={handlePickMainFolder}
        onScanAll={handleScanAll}
        onOpenActivity={() => setActivityOpen(true)}
        onOpenQuickJump={() => setQuickJumpOpen(true)}
        isScanning={isScanning}
      />

      <main className="flex-1 min-w-0 flex flex-col h-full overflow-hidden">
        {/* Error Banner */}
        {error && (
          <div className="px-6 py-2.5 bg-rose-950/80 border-b border-rose-800/60 text-rose-200 text-xs flex items-center justify-between gap-3">
            <span className="flex items-center gap-2">
              <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
              {error}
            </span>
            <button
              onClick={() => setError(null)}
              className="p-1 hover:bg-rose-900/60 rounded cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}

        {/* Live Scan Progress Bar */}
        {isScanning && progress && (
          <div className="px-6 py-2.5 bg-indigo-950/60 border-b border-indigo-800/50 text-xs flex items-center justify-between gap-4">
            <div className="flex items-center gap-2.5 min-w-0">
              <Loader2 className="w-3.5 h-3.5 text-indigo-400 animate-spin shrink-0" />
              <span className="font-medium text-indigo-200 shrink-0">
                {progress.systemName}
              </span>
              <span className="text-indigo-300/80 truncate">
                ({progress.phase}) · {progress.currentFile}
              </span>
            </div>
            <div className="flex items-center gap-3 shrink-0">
              {progress.total > 0 && (
                <span className="tabular-nums text-indigo-300 font-medium">
                  {progress.current} / {progress.total}
                </span>
              )}
              <button
                onClick={handleCancelOperation}
                className="px-2.5 py-1 rounded-md bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/30 text-rose-300 font-medium transition-colors cursor-pointer"
              >
                Cancel
              </button>
            </div>
          </div>
        )}

        {/* Content Area */}
        <div className="flex-1 overflow-y-auto">
          <ErrorBoundary onReset={() => setActiveTab({ kind: "overview" })}>
          {activeTab.kind === "overview" && (
            <Overview
              systems={systems}
              isLoading={systemsLoading}
              showEmptyFolders={showEmptyFolders}
              isScanning={isScanning}
              onPickMainFolder={handlePickMainFolder}
              onOpenSettings={() => setActiveTab({ kind: "settings" })}
              onLoadSample={handleLoadSample}
              onLinkFolder={handleLinkFolder}
              onScanSystem={handleScanSystem}
              onOpenSystem={(id) =>
                setActiveTab({ kind: "system", systemId: id })
              }
              onDeleteSystem={handleDeleteSystem}
            />
          )}

          {activeTab.kind === "system" && activeSystem && (
            <SystemDetail
              system={activeSystem}
              initialSubcategory={activeTab.subcategory}
              refreshKey={refreshKey}
              isScanning={isScanning}
              onLinkFolder={handleLinkFolder}
              onScanSystem={handleScanSystem}
              onRefreshDat={handleRefreshSystemDat}
              onReplaceDat={handleReplaceSystemDat}
              onRenameMatched={openRenameModal}
              onNotify={(msg) => pushToast(msg, "info")}
            />
          )}

          {activeTab.kind === "missing" && (
            <MissingTracker
              refreshKey={refreshKey}
              onOpenSystem={(id) =>
                setActiveTab({ kind: "system", systemId: id })
              }
              onNotify={(msg) => pushToast(msg, "info")}
            />
          )}

          {activeTab.kind === "extras" && (
            <ExtrasView
              extras={extras}
              loading={extrasLoading}
              error={extrasError}
              activeCategory={activeTab.category ?? "all"}
              isScanning={isScanning}
              onSelectCategory={(category) =>
                setActiveTab({ kind: "extras", category })
              }
              onMoveWrongSystem={openMoveWrongSystemModal}
              onMoveDuplicates={openMoveDuplicatesModal}
              onNotify={(msg) => pushToast(msg, "info")}
            />
          )}

          {activeTab.kind === "settings" && (
            <SettingsView
              showEmptyFolders={showEmptyFolders}
              oneG1rEnabled={oneG1rEnabled}
              isScanning={isScanning}
              onToggleShowEmpty={(next) => handleToggleShowEmpty(next)}
              onToggleOneG1r={(next) => handleToggleOneG1r(next)}
              onSettingsSaved={async () => {
                await loadSystems();
                setRefreshKey((k) => k + 1);
              }}
              onOrganize={openOrganizeModal}
              onOpenPreload={() => setPreloadOpen(true)}
              onImportDats={handleImportDats}
              onImportDatPackZip={handleImportDatPackZip}
              onImportDatPackFolder={handleImportDatPackFolder}
              onRefreshAllDats={handleRefreshAllDats}
            />
          )}
          </ErrorBoundary>
        </div>
      </main>
      </div>

      <PreloadModal
        open={preloadOpen}
        onClose={() => setPreloadOpen(false)}
        onPreload={handlePreloadDats}
      />

      <FileOpModal
        open={fileOpModal.open}
        title={fileOpModal.title}
        description={fileOpModal.description}
        confirmLabel={fileOpModal.confirmLabel}
        preview={fileOpModal.preview}
        loading={fileOpModal.loading}
        onClose={() =>
          setFileOpModal((prev) => ({ ...prev, open: false }))
        }
        onConfirm={handleConfirmFileOp}
      />

      <DropIngestOverlay
        isDragging={isDraggingDrop}
        ingesting={ingesting}
        result={showIngestDetails ? ingestResult : null}
        onCloseResult={() => setShowIngestDetails(false)}
      />

      <ConfirmModal
        open={deleteTarget !== null}
        title={`Remove ${deleteTarget?.name ?? "System"}?`}
        description="This removes the system's DAT and scan entries from WhenInRom's database. Your ROM files and folders on disk will not be deleted."
        confirmLabel="Remove System"
        danger
        onCancel={() => setDeleteTarget(null)}
        onConfirm={confirmDeleteSystem}
      />

      <ActivityModal
        open={activityOpen}
        onClose={() => setActivityOpen(false)}
      />

      <QuickJumpModal
        open={quickJumpOpen}
        systems={systems}
        onClose={() => setQuickJumpOpen(false)}
        onSelectTab={setActiveTab}
        onOpenActivity={() => setActivityOpen(true)}
      />

      <ToastContainer toasts={toasts} onDismiss={dismissToast} />
    </div>
  );
}

export default App;
