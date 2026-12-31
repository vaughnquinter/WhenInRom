import { useCallback } from "react";
import { pickDatFiles, pickDatPackZip, pickFolder, pickSingleDatFile } from "../api/dialogs";
import { parseAppError, tauriApi } from "../api/tauri";
import type {
  DiscoverResult,
  FolderMappingInput,
  IngestPreview,
  IngestResult,
  IngestTransferMode,
  LibraryMode,
  NavTab,
  OnboardingSetupRequest,
  ScanProgress,
  SystemSummary,
} from "../types";
import type { ToastTone } from "./useToasts";

interface UseCollectionActionsOptions {
  systems: SystemSummary[];
  showEmptyFolders: boolean;
  oneG1rEnabled: boolean;
  activeTab: NavTab;
  deleteTarget: SystemSummary | null;
  setSystems: (systems: SystemSummary[]) => void;
  setShowEmptyFolders: (show: boolean) => void;
  setOneG1rEnabled: (enabled: boolean) => void;
  setLibraryMode: (mode: LibraryMode) => void;
  setMainRomFolder: (folder: string) => void;
  setIsScanning: (scanning: boolean) => void;
  setScanProgress: (progress: ScanProgress | null) => void;
  setActiveTab: (tab: NavTab) => void;
  setDeleteTarget: (sys: SystemSummary | null) => void;
  openIngestPreview: (
    paths: string[],
    hooks?: {
      initialTransferMode?: IngestTransferMode;
      onApplied?: (res: IngestResult) => void;
    }
  ) => Promise<IngestPreview | null>;
  loadSystems: () => Promise<void>;
  bumpRefresh: () => void;
  pushToast: (message: string, tone?: ToastTone) => void;
  reportError: (err: unknown) => void;
  clearError: () => void;
}

export function useCollectionActions({
  systems,
  showEmptyFolders,
  oneG1rEnabled,
  activeTab,
  deleteTarget,
  setSystems,
  setShowEmptyFolders,
  setOneG1rEnabled,
  setLibraryMode,
  setMainRomFolder,
  setIsScanning,
  setScanProgress,
  setActiveTab,
  setDeleteTarget,
  openIngestPreview,
  loadSystems,
  bumpRefresh,
  pushToast,
  reportError,
  clearError,
}: UseCollectionActionsOptions) {
  const handleToggleOneG1r = useCallback(
    async (nextEnabled?: boolean) => {
      const target = nextEnabled ?? !oneG1rEnabled;
      setOneG1rEnabled(target);
      try {
        const s = await tauriApi.getSettings();
        await tauriApi.saveSettings({ ...s, oneG1rEnabled: target });
        await loadSystems();
        bumpRefresh();
      } catch (e) {
        reportError(e);
      }
    },
    [oneG1rEnabled, setOneG1rEnabled, loadSystems, bumpRefresh, reportError]
  );

  const handleToggleShowEmpty = useCallback(
    async (nextShowEmpty?: boolean) => {
      const targetShow = nextShowEmpty ?? !showEmptyFolders;
      setShowEmptyFolders(targetShow);
      try {
        const s = await tauriApi.getSettings();
        await tauriApi.saveSettings({ ...s, hideEmptyConsoles: !targetShow });
        bumpRefresh();
      } catch (e) {
        reportError(e);
      }
    },
    [showEmptyFolders, setShowEmptyFolders, bumpRefresh, reportError]
  );

  const handleImportDats = useCallback(async () => {
    try {
      const paths = await pickDatFiles();
      if (paths.length === 0) return;
      const imported = await tauriApi.importDatFiles(paths);
      await loadSystems();
      bumpRefresh();
      if (imported.length === 1 && imported[0]) {
        setActiveTab({ kind: "system", systemId: imported[0].id });
      }
    } catch (e) {
      reportError(e);
    }
  }, [loadSystems, bumpRefresh, setActiveTab, reportError]);

  const handleImportDatPackZip = useCallback(async () => {
    try {
      const zipPath = await pickDatPackZip();
      if (!zipPath) return;
      setIsScanning(true);
      clearError();
      const imported = await tauriApi.importDatPack(zipPath);
      await loadSystems();
      bumpRefresh();
      pushToast(`Imported ${imported.length} DAT${imported.length === 1 ? "" : "s"} from pack.`);
    } catch (e) {
      reportError(e);
    } finally {
      setIsScanning(false);
      setScanProgress(null);
    }
  }, [
    setIsScanning,
    clearError,
    loadSystems,
    bumpRefresh,
    pushToast,
    reportError,
    setScanProgress,
  ]);

  const handleImportDatPackFolder = useCallback(async () => {
    try {
      const folder = await pickFolder("Select Folder Containing .dat / .xml Files");
      if (!folder) return;
      setIsScanning(true);
      clearError();
      const imported = await tauriApi.importDatPack(folder);
      await loadSystems();
      bumpRefresh();
      pushToast(`Imported ${imported.length} DAT${imported.length === 1 ? "" : "s"} from folder.`);
    } catch (e) {
      reportError(e);
    } finally {
      setIsScanning(false);
      setScanProgress(null);
    }
  }, [
    setIsScanning,
    clearError,
    loadSystems,
    bumpRefresh,
    pushToast,
    reportError,
    setScanProgress,
  ]);

  const handlePreloadDats = useCallback(
    async (catalogIds: string[]) => {
      setIsScanning(true);
      clearError();
      try {
        const imported = await tauriApi.preloadDats(catalogIds);
        await loadSystems();
        bumpRefresh();
        pushToast(
          `Preloaded ${imported.length} DAT${imported.length === 1 ? "" : "s"} from libretro-database.`
        );
      } catch (e) {
        reportError(e);
      } finally {
        setIsScanning(false);
        setScanProgress(null);
      }
    },
    [setIsScanning, clearError, loadSystems, bumpRefresh, pushToast, reportError, setScanProgress]
  );

  const handlePickMainFolder = useCallback(async () => {
    try {
      const folder = await pickFolder("Select Main ROMs Folder (containing system subfolders)");
      if (!folder) return;
      setIsScanning(true);
      clearError();

      const res: DiscoverResult = await tauriApi.discoverMainRomFolder(folder, true);
      await loadSystems();
      await tauriApi.scanAllSystems();
      await loadSystems();
      bumpRefresh();

      const unmatchedText =
        res.unmatchedFolders.length > 0
          ? ` Unmatched subfolders: ${res.unmatchedFolders.join(", ")}.`
          : "";
      pushToast(
        `Matched ${res.matchedCount} system folder${res.matchedCount === 1 ? "" : "s"} (${res.downloadedCount} DAT${res.downloadedCount === 1 ? "" : "s"} downloaded).${unmatchedText}`
      );
    } catch (e) {
      reportError(e);
    } finally {
      setIsScanning(false);
      setScanProgress(null);
    }
  }, [
    setIsScanning,
    clearError,
    loadSystems,
    bumpRefresh,
    pushToast,
    reportError,
    setScanProgress,
  ]);

  const handleLoadSample = useCallback(async () => {
    try {
      const sample = await tauriApi.loadSampleDat();
      await loadSystems();
      setActiveTab({ kind: "system", systemId: sample.id });
    } catch (e) {
      reportError(e);
    }
  }, [loadSystems, setActiveTab, reportError]);

  const handleLinkFolder = useCallback(
    async (systemId: number) => {
      try {
        const folder = await pickFolder("Select ROM Folder for System");
        if (!folder) return;
        await tauriApi.setSystemFolder(systemId, folder);
        await loadSystems();
      } catch (e) {
        reportError(e);
      }
    },
    [loadSystems, reportError]
  );

  const handleScanSystem = useCallback(
    async (systemId: number) => {
      setIsScanning(true);
      clearError();
      try {
        await tauriApi.scanSystem(systemId);
        await loadSystems();
        bumpRefresh();
      } catch (e) {
        reportError(e);
      } finally {
        setIsScanning(false);
        setScanProgress(null);
      }
    },
    [setIsScanning, clearError, loadSystems, bumpRefresh, reportError, setScanProgress]
  );

  const handleScanAll = useCallback(async () => {
    setIsScanning(true);
    clearError();
    try {
      await tauriApi.scanAllSystems();
    } catch (e) {
      reportError(e);
    } finally {
      await loadSystems();
      bumpRefresh();
      setIsScanning(false);
      setScanProgress(null);
    }
  }, [setIsScanning, clearError, reportError, loadSystems, bumpRefresh, setScanProgress]);

  const handleRefreshSystemDat = useCallback(
    async (systemId: number) => {
      setIsScanning(true);
      clearError();
      try {
        const updated = await tauriApi.refreshSystemDat(systemId);
        await loadSystems();
        bumpRefresh();
        pushToast(
          `Refreshed "${updated.name}" (${updated.totalRoms.toLocaleString()} ROMs in DAT).`
        );
      } catch (e) {
        reportError(e);
      } finally {
        setIsScanning(false);
        setScanProgress(null);
      }
    },
    [setIsScanning, clearError, loadSystems, bumpRefresh, pushToast, reportError, setScanProgress]
  );

  const handleReplaceSystemDat = useCallback(
    async (systemId: number) => {
      try {
        const filePath = await pickSingleDatFile();
        if (!filePath) return;
        setIsScanning(true);
        clearError();
        const updated = await tauriApi.refreshSystemDat(systemId, filePath);
        await loadSystems();
        bumpRefresh();
        pushToast(
          `Replaced DAT for "${updated.name}" (${updated.totalRoms.toLocaleString()} ROMs in DAT).`
        );
      } catch (e) {
        reportError(e);
      } finally {
        setIsScanning(false);
        setScanProgress(null);
      }
    },
    [setIsScanning, clearError, loadSystems, bumpRefresh, pushToast, reportError, setScanProgress]
  );

  const handleRefreshAllDats = useCallback(async () => {
    setIsScanning(true);
    clearError();
    try {
      const updated = await tauriApi.refreshAllDats();
      setSystems(updated);
      bumpRefresh();
      pushToast(
        `Refreshed DATs across ${updated.length} system${updated.length === 1 ? "" : "s"}.`
      );
    } catch (e) {
      reportError(e);
      await loadSystems();
      bumpRefresh();
    } finally {
      setIsScanning(false);
      setScanProgress(null);
    }
  }, [
    setIsScanning,
    clearError,
    setSystems,
    bumpRefresh,
    pushToast,
    reportError,
    loadSystems,
    setScanProgress,
  ]);

  const handleDeleteSystem = useCallback(
    (systemId: number) => {
      const sys = systems.find((s) => s.id === systemId) ?? null;
      setDeleteTarget(sys);
    },
    [systems, setDeleteTarget]
  );

  const confirmDeleteSystem = useCallback(async () => {
    if (!deleteTarget) return;
    const target = deleteTarget;
    setDeleteTarget(null);
    try {
      await tauriApi.deleteSystem(target.id);
      if (activeTab.kind === "system" && activeTab.systemId === target.id) {
        setActiveTab({ kind: "overview" });
      }
      await loadSystems();
      bumpRefresh();
      pushToast(`Removed "${target.name}" from library.`);
    } catch (e) {
      reportError(e);
    }
  }, [
    deleteTarget,
    setDeleteTarget,
    activeTab,
    setActiveTab,
    loadSystems,
    bumpRefresh,
    pushToast,
    reportError,
  ]);

  const handleCancelOperation = useCallback(async () => {
    try {
      await tauriApi.cancelActiveOperation();
      pushToast("Cancelling operation...", "info");
    } catch {
      // Ignore cancellation errors
    }
  }, [pushToast]);

  const handleRevealInExplorer = useCallback(
    async (path: string) => {
      try {
        await tauriApi.revealInExplorer(path);
      } catch (e) {
        pushToast(parseAppError(e).message, "error");
      }
    },
    [pushToast]
  );

  const handleCopyText = useCallback(
    async (text: string, label?: string) => {
      try {
        await navigator.clipboard.writeText(text);
        if (label) {
          pushToast(`Copied ${label} to clipboard.`, "info");
        }
      } catch {
        pushToast("Failed to copy to clipboard.", "error");
      }
    },
    [pushToast]
  );

  const handleImportRomsFolder = useCallback(async () => {
    try {
      const folder = await pickFolder("Select ROM Folder to Import");
      if (!folder) return;
      await openIngestPreview([folder]);
    } catch (e) {
      reportError(e);
    }
  }, [openIngestPreview, reportError]);

  const handleApplyExternalFolderMappings = useCallback(
    async (mainFolder: string, mappings: FolderMappingInput[]): Promise<boolean> => {
      setIsScanning(true);
      clearError();
      try {
        const updated = await tauriApi.applyExternalFolderMappings(mainFolder, mappings);
        setSystems(updated);
        setLibraryMode("external");
        setMainRomFolder(mainFolder);
        bumpRefresh();
        pushToast(`Linked ${mappings.length} console folder${mappings.length === 1 ? "" : "s"}.`);
        return true;
      } catch (e) {
        reportError(e);
        return false;
      } finally {
        setIsScanning(false);
        setScanProgress(null);
      }
    },
    [
      setIsScanning,
      clearError,
      setSystems,
      setLibraryMode,
      setMainRomFolder,
      bumpRefresh,
      pushToast,
      reportError,
      setScanProgress,
    ]
  );

  const handleRunOnboardingSetup = useCallback(
    async (
      request: OnboardingSetupRequest,
      importFolderAfterSetup?: string | null
    ): Promise<boolean> => {
      try {
        setIsScanning(true);
        clearError();
        const updated = await tauriApi.runOnboardingSetup(request);
        setSystems(updated);
        setOneG1rEnabled(request.oneG1rEnabled);
        setShowEmptyFolders(true);
        setLibraryMode(request.mode);
        void tauriApi
          .getSettings()
          .then((s) => {
            setLibraryMode(s.libraryMode ?? request.mode);
            setMainRomFolder(s.mainRomFolder);
          })
          .catch(() => {});
        bumpRefresh();
        pushToast(
          `Collection ready — tracking ${updated.length} system${updated.length === 1 ? "" : "s"}.`
        );
        if (importFolderAfterSetup && importFolderAfterSetup.trim().length > 0) {
          window.setTimeout(() => {
            void openIngestPreview([importFolderAfterSetup], {
              initialTransferMode: "copy",
            });
          }, 100);
        }
        return true;
      } catch (e) {
        reportError(e);
        await loadSystems();
        return false;
      } finally {
        setIsScanning(false);
        setScanProgress(null);
      }
    },
    [
      setIsScanning,
      clearError,
      setSystems,
      setOneG1rEnabled,
      setShowEmptyFolders,
      setLibraryMode,
      setMainRomFolder,
      bumpRefresh,
      pushToast,
      openIngestPreview,
      reportError,
      loadSystems,
      setScanProgress,
    ]
  );

  return {
    handleToggleOneG1r,
    handleToggleShowEmpty,
    handleImportDats,
    handleImportDatPackZip,
    handleImportDatPackFolder,
    handlePreloadDats,
    handlePickMainFolder,
    handleImportRomsFolder,
    handleApplyExternalFolderMappings,
    handleLoadSample,
    handleLinkFolder,
    handleScanSystem,
    handleScanAll,
    handleRefreshSystemDat,
    handleReplaceSystemDat,
    handleRefreshAllDats,
    handleDeleteSystem,
    confirmDeleteSystem,
    handleCancelOperation,
    handleRevealInExplorer,
    handleCopyText,
    handleRunOnboardingSetup,
  };
}
