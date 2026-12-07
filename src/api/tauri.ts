import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  ActivityEntry,
  AppError,
  AppErrorCode,
  AppSettings,
  CatalogEntryView,
  DiscoverResult,
  ExtraFileView,
  FileOpPreview,
  FileOpResult,
  FolderDiscoveryPreview,
  IngestProgress,
  IngestResult,
  OnboardingInfo,
  OnboardingSetupRequest,
  OrganizeOptions,
  RomEntryView,
  ScanProgress,
  SystemSummary,
  UnlistenFn,
} from "../types";

const KNOWN_ERROR_CODES = new Set<AppErrorCode>([
  "DATABASE_ERROR",
  "IO_ERROR",
  "ZIP_ERROR",
  "DAT_PARSE_ERROR",
  "NOT_FOUND",
  "INVALID_INPUT",
  "CANCELLED",
  "EXTERNAL_TOOL_ERROR",
  "INTERNAL_ERROR",
  "UNKNOWN",
]);

function normalizeErrorCode(raw: unknown): AppErrorCode {
  if (typeof raw === "string" && KNOWN_ERROR_CODES.has(raw as AppErrorCode)) {
    return raw as AppErrorCode;
  }
  return "UNKNOWN";
}

function parseErrorObject(record: Record<string, unknown>): AppError | null {
  const rawMessage = record["message"];
  if (typeof rawMessage !== "string" || !rawMessage.trim()) {
    return null;
  }
  return {
    code: normalizeErrorCode(record["code"]),
    message: rawMessage,
  };
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function parseAppError(err: unknown): AppError {
  if (err && typeof err === "object") {
    const parsed = parseErrorObject(err as Record<string, unknown>);
    if (parsed) {
      return parsed;
    }
    if (err instanceof Error && err.message.trim()) {
      return {
        code: "UNKNOWN",
        message: err.message,
      };
    }
  }

  if (typeof err === "string") {
    const trimmed = err.trim();
    if (trimmed.startsWith("{")) {
      try {
        const decoded: unknown = JSON.parse(trimmed);
        if (decoded && typeof decoded === "object") {
          const parsed = parseErrorObject(decoded as Record<string, unknown>);
          if (parsed) {
            return parsed;
          }
        }
      } catch {
        // Fall through to plain string message
      }
    }
    if (trimmed) {
      return {
        code: "UNKNOWN",
        message: trimmed,
      };
    }
  }

  return {
    code: "UNKNOWN",
    message: "An unexpected error occurred.",
  };
}

export function formatAppError(err: unknown): string {
  return parseAppError(err).message;
}

export function isCancelledError(err: unknown): boolean {
  return parseAppError(err).code === "CANCELLED";
}

export const tauriApi = {
  getSystems: () => invoke<SystemSummary[]>("get_systems"),

  importDatFiles: (paths: string[]) => invoke<SystemSummary[]>("import_dat_files", { paths }),

  importDatPack: (path: string) => invoke<SystemSummary[]>("import_dat_pack", { path }),

  loadSampleDat: () => invoke<SystemSummary>("load_sample_dat"),

  setSystemFolder: (systemId: number, folderPath: string) =>
    invoke<SystemSummary>("set_system_folder", { systemId, folderPath }),

  deleteSystem: (systemId: number) => invoke<void>("delete_system", { systemId }),

  scanSystem: (systemId: number) => invoke<SystemSummary>("scan_system", { systemId }),

  scanAllSystems: () => invoke<SystemSummary[]>("scan_all_systems"),

  cancelActiveOperation: () => invoke<void>("cancel_active_operation"),

  getSystemRoms: (
    systemId: number,
    statusFilter?: string,
    search?: string,
    region?: string,
    classification?: string,
    limit?: number | null
  ) =>
    invoke<RomEntryView[]>("get_system_roms", {
      systemId,
      statusFilter: statusFilter || null,
      search: search || null,
      region: region || null,
      classification: classification || null,
      limit: limit === undefined ? null : limit,
    }),

  revealInExplorer: (path: string) => invoke<void>("reveal_in_explorer", { path }),

  getAllMissingRoms: (search?: string, region?: string, limit?: number | null) =>
    invoke<RomEntryView[]>("get_all_missing_roms", {
      search: search || null,
      region: region || null,
      limit: limit === undefined ? null : limit,
    }),

  getExtras: (systemId?: number) =>
    invoke<ExtraFileView[]>("get_extras", { systemId: systemId ?? null }),

  getSettings: () => invoke<AppSettings>("get_settings"),

  saveSettings: (settings: AppSettings) => invoke<void>("save_settings", { settings }),

  getDatCatalog: () => invoke<CatalogEntryView[]>("get_dat_catalog"),

  preloadDats: (catalogIds: string[]) => invoke<SystemSummary[]>("preload_dats", { catalogIds }),

  discoverMainRomFolder: (folderPath: string, autoDownloadDats = true) =>
    invoke<DiscoverResult>("discover_main_rom_folder", {
      folderPath,
      autoDownloadDats,
    }),

  refreshSystemDat: (systemId: number, localDatPath?: string) =>
    invoke<SystemSummary>("refresh_system_dat", {
      systemId,
      localDatPath: localDatPath ?? null,
    }),

  refreshAllDats: () => invoke<SystemSummary[]>("refresh_all_dats"),

  openDataDir: () => invoke<void>("open_data_dir"),

  getActivityLog: (limit = 100) => invoke<ActivityEntry[]>("get_activity_log", { limit }),

  clearActivityLog: () => invoke<void>("clear_activity_log"),

  searchAllRoms: (query: string, limit = 30) =>
    invoke<RomEntryView[]>("search_all_roms", { query, limit }),

  previewCanonicalRename: (systemId: number) =>
    invoke<FileOpPreview>("preview_canonical_rename", { systemId }),

  applyCanonicalRename: (systemId: number) =>
    invoke<FileOpResult>("apply_canonical_rename", { systemId }),

  previewMoveWrongSystem: (systemId?: number) =>
    invoke<FileOpPreview>("preview_move_wrong_system", {
      systemId: systemId ?? null,
    }),

  applyMoveWrongSystem: (systemId?: number) =>
    invoke<FileOpResult>("apply_move_wrong_system", {
      systemId: systemId ?? null,
    }),

  previewMoveDuplicates: (systemId?: number) =>
    invoke<FileOpPreview>("preview_move_duplicates", {
      systemId: systemId ?? null,
    }),

  applyMoveDuplicates: (systemId?: number) =>
    invoke<FileOpResult>("apply_move_duplicates", {
      systemId: systemId ?? null,
    }),

  previewOrganizeCollection: (options: OrganizeOptions) =>
    invoke<FileOpPreview>("preview_organize_collection", { options }),

  applyOrganizeCollection: (options: OrganizeOptions) =>
    invoke<FileOpResult>("apply_organize_collection", { options }),

  ingestDroppedPaths: (paths: string[]) => invoke<IngestResult>("ingest_dropped_paths", { paths }),

  writeExportFile: (path: string, content: string) =>
    invoke<void>("write_export_file", { path, content }),

  getOnboardingInfo: () => invoke<OnboardingInfo>("get_onboarding_info"),

  previewRomFolder: (folderPath: string) =>
    invoke<FolderDiscoveryPreview>("preview_rom_folder", { folderPath }),

  runOnboardingSetup: (request: OnboardingSetupRequest) =>
    invoke<SystemSummary[]>("run_onboarding_setup", { request }),
};

function subscribeTauriEvent<T>(eventName: string, handler: (payload: T) => void): UnlistenFn {
  if (!isTauriRuntime()) {
    return () => {};
  }

  let disposed = false;
  let unlisten: UnlistenFn | null = null;

  listen<T>(eventName, (event) => {
    if (!disposed) {
      handler(event.payload);
    }
  })
    .then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlisten = fn;
      }
    })
    .catch(() => {});

  return () => {
    disposed = true;
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
  };
}

export function onScanProgress(handler: (payload: ScanProgress) => void): UnlistenFn {
  return subscribeTauriEvent("scan-progress", handler);
}

export function onIngestProgress(handler: (payload: IngestProgress) => void): UnlistenFn {
  return subscribeTauriEvent("ingest-progress", handler);
}

export function onStartupSyncComplete(handler: (aliasChanged: boolean) => void): UnlistenFn {
  return subscribeTauriEvent("startup-sync-complete", handler);
}
