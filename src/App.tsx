import { AlertCircle, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { onDatUpdatesAvailable, onInboxEvent, onPlaySessionEnded, tauriApi } from "./api/tauri";
import { CollectionView } from "./components/collections/CollectionView";
import { formatDuration } from "./domain/formatters";
import { ConfirmModal } from "./components/common/ConfirmModal";
import { ErrorBoundary } from "./components/common/ErrorBoundary";
import { ToastContainer } from "./components/common/ToastContainer";
import { LibraryHealthView } from "./components/health/LibraryHealthView";
import { Sidebar } from "./components/layout/Sidebar";
import { StatusBar } from "./components/layout/StatusBar";
import { Titlebar } from "./components/layout/Titlebar";
import { DropIngestOverlay } from "./components/modals/DropIngestOverlay";
import { ExternalFolderModal } from "./components/modals/ExternalFolderModal";
import { FileOpModal } from "./components/modals/FileOpModal";
import { JobQueueDrawer } from "./components/modals/JobQueueDrawer";
import { PreloadModal } from "./components/modals/PreloadModal";
import { QuickJumpModal } from "./components/modals/QuickJumpModal";
import { Overview } from "./components/overview/Overview";
import { SettingsView } from "./components/settings/SettingsView";
import { SystemDetail } from "./components/system-detail/SystemDetail";
import { AppProvider } from "./state/AppContext";
import { useAppContext } from "./state/context";
import { useJobs } from "./state/useJobs";

function AppShell() {
  const {
    systems,
    activeTab,
    setActiveTab,
    error,
    clearError,
    toasts,
    pushToast,
    dismissToast,
    preloadOpen,
    setPreloadOpen,
    handlePreloadDats,
    fileOpModal,
    closeFileOpModal,
    handleConfirmFileOp,
    isDraggingDrop,
    previewLoading,
    applyingIngest,
    ingestProgress,
    ingestPreview,
    ingestInitialTransferMode,
    ingestError,
    ingestResult,
    showIngestDetails,
    setShowIngestDetails,
    openIngestPreview,
    confirmIngestPlan,
    cancelIngestPreview,
    handleCancelOperation,
    handleRefreshAllDats,
    handleImportRomsFolder,
    handleApplyExternalFolderMappings,
    mainRomFolder,
    externalFolderModalOpen,
    setExternalFolderModalOpen,
    deleteTarget,
    setDeleteTarget,
    confirmDeleteSystem,
    activityOpen,
    setActivityOpen,
    quickJumpOpen,
    setQuickJumpOpen,
    refreshCollection,
  } = useAppContext();

  const { jobs, activeJobs, cancelJob, clearCompletedJobs } = useJobs();
  const [inboxPendingPaths, setInboxPendingPaths] = useState<string[]>([]);

  const handleSortInboxPaths = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;
      const processed = new Set(paths);
      await openIngestPreview(paths, {
        onApplied: (res) => {
          setInboxPendingPaths((prev) => prev.filter((p) => !processed.has(p)));
          pushToast(
            res.movedCount > 0
              ? `Processed ${res.movedCount} ROM(s) into linked console folders`
              : "Inbox checked: no matching ROMs processed",
            res.movedCount > 0 ? "success" : "info"
          );
        },
      });
    },
    [openIngestPreview, pushToast]
  );

  useEffect(() => {
    void tauriApi
      .getSettings()
      .then((s) => {
        const theme = s.theme ?? "dark";
        const density = s.density ?? "comfortable";
        document.documentElement.dataset.theme = theme;
        document.documentElement.dataset.density = density;
      })
      .catch(() => {});

    const unlistenInbox = onInboxEvent((ev) => {
      if (ev.autoSorted) {
        pushToast(`Inbox auto-sorted ${ev.movedCount} verified ROM(s)`, "success");
        void refreshCollection();
      } else {
        setInboxPendingPaths((prev) => {
          const next = new Set(prev);
          for (const p of ev.paths) next.add(p);
          return Array.from(next);
        });
        pushToast(`Inbox detected ${ev.count} new file(s)`, "info", {
          label: "Sort Now",
          onClick: () => void handleSortInboxPaths(ev.paths),
        });
      }
    });
    const unlistenDatUpdates = onDatUpdatesAvailable((res) => {
      const count = res.outdatedSystems.length;
      if (count > 0) {
        pushToast(`${count} DAT update${count === 1 ? "" : "s"} available`, "info", {
          label: "Refresh",
          onClick: () => void handleRefreshAllDats(),
        });
      }
    });
    const unlistenPlayEnded = onPlaySessionEnded((ev) => {
      if (ev.durationSecs >= 5) {
        pushToast(
          `Play session logged: ${formatDuration(ev.durationSecs)} (${ev.launcherName})`,
          "info"
        );
      }
      void refreshCollection();
    });
    return () => {
      unlistenInbox();
      unlistenDatUpdates();
      unlistenPlayEnded();
    };
  }, [pushToast, refreshCollection, handleSortInboxPaths, handleRefreshAllDats]);

  const activeSystem =
    activeTab.kind === "system" ? systems.find((s) => s.id === activeTab.systemId) : undefined;

  return (
    <div className="h-screen w-screen overflow-hidden bg-surface-base text-ink-primary flex flex-col">
      <Titlebar
        inboxPendingCount={inboxPendingPaths.length}
        activeJobCount={activeJobs.length}
        onSortInbox={() => void handleSortInboxPaths(inboxPendingPaths)}
        onOpenJobs={() => setActivityOpen(true)}
      />
      <div className="flex-1 min-h-0 flex overflow-hidden">
        <Sidebar />

        <main className="flex-1 min-w-0 flex flex-col h-full overflow-hidden">
          {error && (
            <div className="px-6 py-2.5 bg-rose-500/15 border-b border-rose-500/35 text-rose-400 text-xs flex items-center justify-between gap-3">
              <span className="flex items-center gap-2">
                <AlertCircle className="w-4 h-4 shrink-0" />
                {error}
              </span>
              <button
                onClick={clearError}
                className="p-1 hover:bg-rose-500/20 rounded cursor-pointer"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          )}

          <div className="flex-1 overflow-y-auto">
            <ErrorBoundary onReset={() => setActiveTab({ kind: "overview" })}>
              {activeTab.kind === "overview" && <Overview />}

              {activeTab.kind === "collection" && (
                <CollectionView
                  key={`${activeTab.builtIn ?? ""}:${activeTab.collectionId ?? ""}`}
                  builtIn={activeTab.builtIn}
                  collectionId={activeTab.collectionId}
                  title={activeTab.title}
                />
              )}

              {activeTab.kind === "system" && activeSystem && (
                <SystemDetail
                  key={`${activeTab.systemId}:${activeTab.subcategory ?? "all"}:${activeTab.initialSearch ?? ""}`}
                  system={activeSystem}
                  initialSubcategory={activeTab.subcategory}
                  initialSearch={activeTab.initialSearch}
                />
              )}

              {activeTab.kind === "missing" && <LibraryHealthView activeSubtab="missing" />}

              {activeTab.kind === "extras" && (
                <LibraryHealthView activeSubtab="extras" extraCategory={activeTab.category} />
              )}

              {activeTab.kind === "settings" && <SettingsView />}
            </ErrorBoundary>
          </div>
        </main>
      </div>

      <StatusBar
        systems={systems}
        activeJobs={activeJobs}
        onCancelJob={(id) => void cancelJob(id)}
        onOpenDrawer={() => setActivityOpen(true)}
      />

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
        onClose={closeFileOpModal}
        onConfirm={handleConfirmFileOp}
      />

      <DropIngestOverlay
        isDragging={isDraggingDrop}
        previewLoading={previewLoading}
        applying={applyingIngest}
        progress={ingestProgress}
        preview={ingestPreview}
        initialTransferMode={ingestInitialTransferMode}
        error={ingestError}
        result={showIngestDetails ? ingestResult : null}
        onCancelScan={() => void handleCancelOperation()}
        onCancelPreview={cancelIngestPreview}
        onConfirmApply={(options, selectedIds) => void confirmIngestPlan(options, selectedIds)}
        onCloseResult={() => setShowIngestDetails(false)}
      />

      <ExternalFolderModal
        open={externalFolderModalOpen}
        initialFolder={mainRomFolder}
        onClose={() => setExternalFolderModalOpen(false)}
        onApply={handleApplyExternalFolderMappings}
        onSwitchToImport={() => void handleImportRomsFolder()}
      />

      <ConfirmModal
        open={deleteTarget !== null}
        title={`Remove ${deleteTarget?.name ?? "System"}?`}
        description="This removes the system's DAT and scan entries from WhenInRom's database. Your ROM files and folders on disk will not be deleted."
        confirmLabel="Remove System"
        danger
        onCancel={() => setDeleteTarget(null)}
        onConfirm={() => void confirmDeleteSystem()}
      />

      <JobQueueDrawer
        open={activityOpen}
        onClose={() => setActivityOpen(false)}
        jobs={jobs}
        onCancelJob={(id) => void cancelJob(id)}
        onClearCompletedJobs={() => void clearCompletedJobs()}
        onUndoSuccess={() => void refreshCollection()}
        onToast={pushToast}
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

export function App() {
  return (
    <AppProvider>
      <AppShell />
    </AppProvider>
  );
}

export default App;
