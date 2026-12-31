import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { onScanProgress, onStartupSyncComplete, parseAppError, tauriApi } from "../api/tauri";
import { showWindow } from "../api/window";
import { countExtrasByClassification } from "../domain/extras";
import { useGlobalShortcuts } from "../hooks/useGlobalShortcuts";
import { useLocalStorageState } from "../hooks/useLocalStorageState";
import type { ExtraFileView, LibraryMode, NavTab, ScanProgress, SystemSummary } from "../types";
import { AppContext, type AppContextValue } from "./context";
import { useCollectionActions } from "./useCollectionActions";
import { useDropIngest } from "./useDropIngest";
import { useFileOpModal } from "./useFileOpModal";
import { useToasts } from "./useToasts";

const ACTIVE_TAB_STORAGE_KEY = "wheninrom.activeTab";

function isValidNavTab(value: unknown): value is NavTab {
  if (!value || typeof value !== "object" || !("kind" in value)) {
    return false;
  }
  const kind = (value as { kind: unknown }).kind;
  return (
    kind === "overview" ||
    kind === "missing" ||
    kind === "extras" ||
    kind === "collection" ||
    kind === "settings" ||
    kind === "system"
  );
}

export function AppProvider({ children }: { children: ReactNode }) {
  const [systems, setSystems] = useState<SystemSummary[]>([]);
  const [systemsLoading, setSystemsLoading] = useState(true);
  const [extras, setExtras] = useState<ExtraFileView[]>([]);
  const [extrasLoading, setExtrasLoading] = useState(false);
  const [extrasError, setExtrasError] = useState<string | null>(null);
  const [rawActiveTab, setActiveTab] = useLocalStorageState<NavTab>(
    ACTIVE_TAB_STORAGE_KEY,
    { kind: "overview" },
    isValidNavTab
  );
  const [showEmptyFolders, setShowEmptyFolders] = useState(true);
  const [oneG1rEnabled, setOneG1rEnabled] = useState(false);
  const [libraryMode, setLibraryMode] = useState<LibraryMode>("managed");
  const [mainRomFolder, setMainRomFolder] = useState("");
  const [refreshKey, setRefreshKey] = useState(0);
  const [preloadOpen, setPreloadOpen] = useState(false);
  const [activityOpen, setActivityOpen] = useState(false);
  const [quickJumpOpen, setQuickJumpOpen] = useState(false);
  const [externalFolderModalOpen, setExternalFolderModalOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<SystemSummary | null>(null);
  const [isScanning, setIsScanning] = useState(false);
  const [scanProgress, setScanProgress] = useState<ScanProgress | null>(null);
  const [error, setError] = useState<string | null>(null);

  const { toasts, pushToast, dismissToast } = useToasts();
  const extrasLoadedVersionRef = useRef(-1);
  const extrasInFlightRef = useRef(false);

  const clearError = useCallback(() => setError(null), []);
  const bumpRefresh = useCallback(() => setRefreshKey((k) => k + 1), []);

  const reportError = useCallback(
    (err: unknown) => {
      const parsed = parseAppError(err);
      if (parsed.code === "CANCELLED") {
        pushToast(parsed.message, "info");
      } else {
        setError(parsed.message);
      }
    },
    [pushToast]
  );

  const loadSystems = useCallback(async () => {
    try {
      const list = await tauriApi.getSystems();
      setSystems(list);
    } catch (e) {
      reportError(e);
    } finally {
      setSystemsLoading(false);
    }
  }, [reportError]);

  const loadLibrarySettings = useCallback(async () => {
    try {
      const s = await tauriApi.getSettings();
      setShowEmptyFolders(!s.hideEmptyConsoles);
      setOneG1rEnabled(s.oneG1rEnabled);
      setLibraryMode(s.libraryMode ?? "managed");
      setMainRomFolder(s.mainRomFolder ?? "");
    } catch {
      // Ignore settings read failures during background refresh
    }
  }, []);

  const refreshCollection = useCallback(async () => {
    await Promise.all([loadSystems(), loadLibrarySettings()]);
    bumpRefresh();
  }, [loadSystems, loadLibrarySettings, bumpRefresh]);

  const fetchExtrasForVersion = useCallback(async (version: number) => {
    if (extrasInFlightRef.current) return;
    extrasInFlightRef.current = true;
    setExtrasLoading(true);
    setExtrasError(null);
    try {
      const list = await tauriApi.getExtras();
      setExtras(list);
      extrasLoadedVersionRef.current = version;
    } catch (e) {
      setExtrasError(parseAppError(e).message);
    } finally {
      extrasInFlightRef.current = false;
      setExtrasLoading(false);
    }
  }, []);

  const ensureExtrasLoaded = useCallback(() => {
    if (extrasLoadedVersionRef.current !== refreshKey) {
      void fetchExtrasForVersion(refreshKey);
    }
  }, [fetchExtrasForVersion, refreshKey]);

  const activeTab: NavTab = useMemo(() => {
    if (
      !systemsLoading &&
      rawActiveTab.kind === "system" &&
      !systems.some((s) => s.id === rawActiveTab.systemId)
    ) {
      return { kind: "overview" };
    }
    return rawActiveTab;
  }, [systemsLoading, systems, rawActiveTab]);

  useEffect(() => {
    const raf = requestAnimationFrame(() => {
      void showWindow();
    });
    return () => cancelAnimationFrame(raf);
  }, []);

  useEffect(() => {
    let active = true;
    void tauriApi
      .getSystems()
      .then((list) => {
        if (!active) return;
        setSystems(list);
      })
      .catch((e) => {
        if (active) reportError(e);
      })
      .finally(() => {
        if (active) setSystemsLoading(false);
      });

    void tauriApi
      .getSettings()
      .then((s) => {
        if (!active) return;
        setShowEmptyFolders(!s.hideEmptyConsoles);
        setOneG1rEnabled(s.oneG1rEnabled);
        setLibraryMode(s.libraryMode ?? "managed");
        setMainRomFolder(s.mainRomFolder ?? "");
      })
      .catch(() => {});

    const unlistenProgress = onScanProgress((payload) => {
      setScanProgress(payload);
    });
    const unlistenStartupSync = onStartupSyncComplete((aliasChanged) => {
      if (aliasChanged) {
        void loadSystems();
        bumpRefresh();
      }
    });

    return () => {
      active = false;
      unlistenProgress();
      unlistenStartupSync();
    };
  }, [loadSystems, bumpRefresh, reportError]);

  useEffect(() => {
    if (activeTab.kind === "extras" && extrasLoadedVersionRef.current !== refreshKey) {
      const timer = window.setTimeout(() => {
        void fetchExtrasForVersion(refreshKey);
      }, 0);
      return () => window.clearTimeout(timer);
    }
    return undefined;
  }, [activeTab.kind, refreshKey, fetchExtrasForVersion]);

  const dropIngest = useDropIngest({
    onComplete: refreshCollection,
    onError: reportError,
    onClearError: clearError,
  });

  const actions = useCollectionActions({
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
    openIngestPreview: dropIngest.openIngestPreview,
    loadSystems,
    bumpRefresh,
    pushToast,
    reportError,
    clearError,
  });

  const handleNotice = useCallback(
    (message: string) => {
      pushToast(message, "success");
    },
    [pushToast]
  );

  const fileOp = useFileOpModal({
    systems,
    onRefreshCollection: refreshCollection,
    onHideEmptyFolders: () => setShowEmptyFolders(false),
    onNotice: handleNotice,
    onError: reportError,
    onSetRawError: setError,
  });

  useGlobalShortcuts({
    onToggleQuickJump: () => setQuickJumpOpen((prev) => !prev),
    onOpenSettings: () => setActiveTab({ kind: "settings" }),
    onScanAll: actions.handleScanAll,
    isScanning,
  });

  const extraCounts = useMemo(() => countExtrasByClassification(extras), [extras]);

  const value: AppContextValue = useMemo(
    () => ({
      systems,
      systemsLoading,
      extras,
      extrasLoading,
      extrasError,
      extraCounts,
      ensureExtrasLoaded,
      activeTab,
      setActiveTab,
      showEmptyFolders,
      oneG1rEnabled,
      libraryMode,
      mainRomFolder,
      refreshKey,
      refreshCollection,
      isScanning,
      scanProgress,
      error,
      clearError,
      toasts,
      pushToast,
      dismissToast,
      preloadOpen,
      setPreloadOpen,
      activityOpen,
      setActivityOpen,
      quickJumpOpen,
      setQuickJumpOpen,
      externalFolderModalOpen,
      setExternalFolderModalOpen,
      deleteTarget,
      setDeleteTarget,
      ...dropIngest,
      ...fileOp,
      ...actions,
    }),
    [
      systems,
      systemsLoading,
      extras,
      extrasLoading,
      extrasError,
      extraCounts,
      ensureExtrasLoaded,
      activeTab,
      setActiveTab,
      showEmptyFolders,
      oneG1rEnabled,
      libraryMode,
      mainRomFolder,
      refreshKey,
      refreshCollection,
      isScanning,
      scanProgress,
      error,
      clearError,
      toasts,
      pushToast,
      dismissToast,
      preloadOpen,
      activityOpen,
      quickJumpOpen,
      externalFolderModalOpen,
      deleteTarget,
      dropIngest,
      fileOp,
      actions,
    ]
  );

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}
