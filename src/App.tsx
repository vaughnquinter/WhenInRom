import { AlertCircle, X } from "lucide-react";
import { ConfirmModal } from "./components/common/ConfirmModal";
import { ErrorBoundary } from "./components/common/ErrorBoundary";
import { ToastContainer } from "./components/common/ToastContainer";
import { ExtrasView } from "./components/extras/ExtrasView";
import { Sidebar } from "./components/layout/Sidebar";
import { Titlebar } from "./components/layout/Titlebar";
import { MissingTracker } from "./components/missing/MissingTracker";
import { ActivityModal } from "./components/modals/ActivityModal";
import { DropIngestOverlay } from "./components/modals/DropIngestOverlay";
import { FileOpModal } from "./components/modals/FileOpModal";
import { PreloadModal } from "./components/modals/PreloadModal";
import { QuickJumpModal } from "./components/modals/QuickJumpModal";
import { Overview } from "./components/overview/Overview";
import { SettingsView } from "./components/settings/SettingsView";
import { SystemDetail } from "./components/system-detail/SystemDetail";
import { AppProvider } from "./state/AppContext";
import { useAppContext } from "./state/context";

function AppShell() {
  const {
    systems,
    activeTab,
    setActiveTab,
    error,
    clearError,
    toasts,
    dismissToast,
    preloadOpen,
    setPreloadOpen,
    handlePreloadDats,
    fileOpModal,
    closeFileOpModal,
    handleConfirmFileOp,
    isDraggingDrop,
    ingesting,
    ingestResult,
    showIngestDetails,
    setShowIngestDetails,
    deleteTarget,
    setDeleteTarget,
    confirmDeleteSystem,
    activityOpen,
    setActivityOpen,
    quickJumpOpen,
    setQuickJumpOpen,
  } = useAppContext();

  const activeSystem =
    activeTab.kind === "system" ? systems.find((s) => s.id === activeTab.systemId) : undefined;

  return (
    <div className="h-screen w-screen overflow-hidden bg-zinc-950 text-zinc-100 flex flex-col">
      <Titlebar />
      <div className="flex-1 min-h-0 flex overflow-hidden">
        <Sidebar />

        <main className="flex-1 min-w-0 flex flex-col h-full overflow-hidden">
          {error && (
            <div className="px-6 py-2.5 bg-rose-950/80 border-b border-rose-800/60 text-rose-200 text-xs flex items-center justify-between gap-3">
              <span className="flex items-center gap-2">
                <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
                {error}
              </span>
              <button
                onClick={clearError}
                className="p-1 hover:bg-rose-900/60 rounded cursor-pointer"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          )}

          <div className="flex-1 overflow-y-auto">
            <ErrorBoundary onReset={() => setActiveTab({ kind: "overview" })}>
              {activeTab.kind === "overview" && <Overview />}

              {activeTab.kind === "system" && activeSystem && (
                <SystemDetail
                  key={`${activeTab.systemId}:${activeTab.subcategory ?? "all"}:${activeTab.initialSearch ?? ""}`}
                  system={activeSystem}
                  initialSubcategory={activeTab.subcategory}
                  initialSearch={activeTab.initialSearch}
                />
              )}

              {activeTab.kind === "missing" && <MissingTracker />}

              {activeTab.kind === "extras" && (
                <ExtrasView activeCategory={activeTab.category ?? "all"} />
              )}

              {activeTab.kind === "settings" && <SettingsView />}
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
        onClose={closeFileOpModal}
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
        onConfirm={() => void confirmDeleteSystem()}
      />

      <ActivityModal open={activityOpen} onClose={() => setActivityOpen(false)} />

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
