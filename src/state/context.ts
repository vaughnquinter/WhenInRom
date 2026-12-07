import { createContext, useContext } from "react";
import type {
  ExtraFileView,
  IngestProgress,
  IngestResult,
  NavTab,
  OnboardingSetupRequest,
  OrganizeOptions,
  ScanProgress,
  SystemSummary,
} from "../types";
import type { FileOpModalState } from "./useFileOpModal";
import type { ToastItem, ToastTone } from "./useToasts";

export interface AppContextValue {
  systems: SystemSummary[];
  systemsLoading: boolean;
  extras: ExtraFileView[];
  extrasLoading: boolean;
  extrasError: string | null;
  extraCounts: Record<string, number>;
  ensureExtrasLoaded: () => void;

  activeTab: NavTab;
  setActiveTab: (tab: NavTab) => void;
  showEmptyFolders: boolean;
  oneG1rEnabled: boolean;
  refreshKey: number;
  refreshCollection: () => Promise<void>;

  isScanning: boolean;
  scanProgress: ScanProgress | null;
  error: string | null;
  clearError: () => void;

  toasts: ToastItem[];
  pushToast: (message: string, tone?: ToastTone) => void;
  dismissToast: (id: number) => void;

  preloadOpen: boolean;
  setPreloadOpen: (open: boolean) => void;
  activityOpen: boolean;
  setActivityOpen: (open: boolean) => void;
  quickJumpOpen: boolean;
  setQuickJumpOpen: (open: boolean) => void;
  deleteTarget: SystemSummary | null;
  setDeleteTarget: (sys: SystemSummary | null) => void;

  isDraggingDrop: boolean;
  ingesting: boolean;
  ingestProgress: IngestProgress | null;
  ingestResult: IngestResult | null;
  showIngestDetails: boolean;
  setShowIngestDetails: (show: boolean) => void;
  dismissIngestResult: () => void;

  fileOpModal: FileOpModalState;
  closeFileOpModal: () => void;
  openRenameModal: (systemId: number) => Promise<void>;
  openMoveWrongSystemModal: () => Promise<void>;
  openMoveDuplicatesModal: () => Promise<void>;
  openOrganizeModal: (
    options: OrganizeOptions,
    title: string,
    description: string,
    alsoHideEmpty?: boolean
  ) => Promise<void>;
  handleConfirmFileOp: () => Promise<void>;

  handleToggleOneG1r: (nextEnabled?: boolean) => Promise<void>;
  handleToggleShowEmpty: (nextShowEmpty?: boolean) => Promise<void>;
  handleImportDats: () => Promise<void>;
  handleImportDatPackZip: () => Promise<void>;
  handleImportDatPackFolder: () => Promise<void>;
  handlePreloadDats: (catalogIds: string[]) => Promise<void>;
  handlePickMainFolder: () => Promise<void>;
  handleLoadSample: () => Promise<void>;
  handleLinkFolder: (systemId: number) => Promise<void>;
  handleScanSystem: (systemId: number) => Promise<void>;
  handleScanAll: () => Promise<void>;
  handleRefreshSystemDat: (systemId: number) => Promise<void>;
  handleReplaceSystemDat: (systemId: number) => Promise<void>;
  handleRefreshAllDats: () => Promise<void>;
  handleDeleteSystem: (systemId: number) => void;
  confirmDeleteSystem: () => Promise<void>;
  handleCancelOperation: () => Promise<void>;
  handleRevealInExplorer: (path: string) => Promise<void>;
  handleCopyText: (text: string, label?: string) => Promise<void>;
  handleRunOnboardingSetup: (request: OnboardingSetupRequest) => Promise<boolean>;
}

export const AppContext = createContext<AppContextValue | null>(null);

export function useAppContext(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) {
    throw new Error("useAppContext must be used inside <AppProvider>.");
  }
  return ctx;
}
