import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  ActivityEntry,
  AppError,
  AppErrorCode,
  AppSettings,
  BoxartFetchResult,
  BuiltInCollectionKey,
  CatalogEntryView,
  CollectionView,
  ConvertPreview,
  ConvertRequest,
  ConvertResult,
  DatUpdateCheckResult,
  DetectedEmulatorView,
  DiagnosticsReport,
  DiscoverResult,
  EmulatorPresetView,
  EmulatorProfileInput,
  EmulatorProfileView,
  ExtraFileView,
  FileOpBatchView,
  FileOpPreview,
  FileOpResult,
  FolderDiscoveryPreview,
  FolderMappingInput,
  GameDetailView,
  GameMetadataView,
  GamePageResult,
  InboxEventPayload,
  InboxStatus,
  IngestApplyRequest,
  IngestPreview,
  IngestProgress,
  IngestResult,
  JobSnapshot,
  LaunchResult,
  LibraryCountsView,
  MediaCacheStats,
  MetadataConnectionTestResult,
  MetadataFetchResult,
  NativePortSourceInput,
  NativePortSourceView,
  OnboardingInfo,
  OnboardingSetupRequest,
  OrganizeOptions,
  PlaySessionEndedPayload,
  PlaySessionView,
  PortSyncSummary,
  RaConnectionTestResult,
  RaSyncResult,
  RomEntryView,
  ScanProgress,
  SystemSummary,
  ToolStatusView,
  TrashRequest,
  UndoBatchResult,
  UnlistenFn,
  UpdateCheckResult,
  VerifyGameResult,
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

export function toAssetUrl(filePath: string): string {
  if (!isTauriRuntime()) {
    return filePath;
  }
  return convertFileSrc(filePath);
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

  getSystemGames: (
    systemId: number,
    options?: {
      statusFilter?: string;
      search?: string;
      region?: string;
      classification?: string;
      raFilter?: string;
      portFilter?: string;
      favoriteOnly?: boolean;
      playStatus?: string;
      sortBy?: string;
      sortDir?: "asc" | "desc";
      offset?: number;
      limit?: number;
    }
  ) =>
    invoke<GamePageResult>("get_system_games", {
      systemId,
      statusFilter: options?.statusFilter || null,
      search: options?.search || null,
      region: options?.region || null,
      classification: options?.classification || null,
      raFilter: options?.raFilter || null,
      portFilter: options?.portFilter || null,
      favoriteOnly: options?.favoriteOnly ? true : null,
      playStatus: options?.playStatus && options.playStatus !== "all" ? options.playStatus : null,
      sortBy: options?.sortBy || null,
      sortDir: options?.sortDir || null,
      offset: options?.offset ?? 0,
      limit: options?.limit ?? 200,
    }),

  getGameDetail: (gameId: number) => invoke<GameDetailView>("get_game_detail", { gameId }),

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

  applyExternalFolderMappings: (mainFolder: string, folderMappings: FolderMappingInput[]) =>
    invoke<SystemSummary[]>("apply_external_folder_mappings", {
      mainFolder,
      folderMappings,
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

  previewIngestDroppedPaths: (paths: string[]) =>
    invoke<IngestPreview>("preview_ingest_dropped_paths", { paths }),

  applyIngestPlan: (request: IngestApplyRequest) =>
    invoke<IngestResult>("apply_ingest_plan", { request }),

  cancelIngestPreview: (planId?: string | null) =>
    invoke<void>("cancel_ingest_preview", { planId: planId ?? null }),

  writeExportFile: (path: string, content: string) =>
    invoke<void>("write_export_file", { path, content }),

  getOnboardingInfo: () => invoke<OnboardingInfo>("get_onboarding_info"),

  previewRomFolder: (folderPath: string) =>
    invoke<FolderDiscoveryPreview>("preview_rom_folder", { folderPath }),

  runOnboardingSetup: (request: OnboardingSetupRequest) =>
    invoke<SystemSummary[]>("run_onboarding_setup", { request }),

  getJobs: () => invoke<JobSnapshot[]>("get_jobs"),

  cancelJob: (jobId: string) => invoke<boolean>("cancel_job", { jobId }),

  clearCompletedJobs: () => invoke<number>("clear_completed_jobs"),

  getToolStatuses: () => invoke<ToolStatusView[]>("get_tool_statuses"),

  installTool: (toolId: string) => invoke<ToolStatusView[]>("install_tool", { toolId }),

  verifyTool: (toolId: string) => invoke<ToolStatusView>("verify_tool", { toolId }),

  previewConvertGames: (request: ConvertRequest) =>
    invoke<ConvertPreview>("preview_convert_games", { request }),

  applyConvertGames: (request: ConvertRequest) =>
    invoke<ConvertResult>("apply_convert_games", { request }),

  verifyGameFiles: (gameId: number) => invoke<VerifyGameResult>("verify_game_files", { gameId }),

  getFileOpBatches: (limit = 50) => invoke<FileOpBatchView[]>("get_file_op_batches", { limit }),

  undoFileOpBatch: (batchId: number) => invoke<UndoBatchResult>("undo_file_op_batch", { batchId }),

  previewTrashFiles: (request: TrashRequest) =>
    invoke<FileOpPreview>("preview_trash_files", { request }),

  applyTrashFiles: (request: TrashRequest) =>
    invoke<FileOpResult>("apply_trash_files", { request }),

  getInboxStatus: () => invoke<InboxStatus>("get_inbox_status"),

  checkDatUpdates: (force = false) => invoke<DatUpdateCheckResult>("check_dat_updates", { force }),

  fetchSystemBoxart: (systemId: number, retryMissing = false, ownedOnly = true) =>
    invoke<BoxartFetchResult>("fetch_system_boxart", {
      systemId,
      retryMissing,
      ownedOnly,
    }),

  fetchGameBoxart: (gameId: number) => invoke<string | null>("fetch_game_boxart", { gameId }),

  clearMediaCache: (systemId?: number) =>
    invoke<number>("clear_media_cache", { systemId: systemId ?? null }),

  getMediaCacheStats: () => invoke<MediaCacheStats>("get_media_cache_stats"),

  testRaConnection: (username: string, apiKey: string) =>
    invoke<RaConnectionTestResult>("test_ra_connection", { username, apiKey }),

  syncRetroachievements: (systemId?: number) =>
    invoke<RaSyncResult>("sync_retroachievements", { systemId: systemId ?? null }),

  getNativePortSources: () => invoke<NativePortSourceView[]>("get_native_port_sources"),

  saveNativePortSource: (source: NativePortSourceInput) =>
    invoke<NativePortSourceView[]>("save_native_port_source", { source }),

  autodetectNativePortSources: () =>
    invoke<NativePortSourceView[]>("autodetect_native_port_sources"),

  syncNativePorts: () => invoke<PortSyncSummary>("sync_native_ports"),

  launchNativePortHandoff: (portId: number) =>
    invoke<void>("launch_native_port_handoff", { portId }),

  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),

  getDiagnosticsReport: () => invoke<DiagnosticsReport>("get_diagnostics_report"),

  exportDiagnosticsLog: (path: string) => invoke<void>("export_diagnostics_log", { path }),

  openLogsDir: () => invoke<void>("open_logs_dir"),

  checkAppUpdates: () => invoke<UpdateCheckResult>("check_app_updates"),

  listCollections: () => invoke<CollectionView[]>("list_collections"),

  getLibraryCounts: () => invoke<LibraryCountsView>("get_library_counts"),

  createCollection: (name: string, kind: "custom" | "smart" = "custom", queryJson?: string) =>
    invoke<CollectionView>("create_collection", {
      name,
      kind,
      queryJson: queryJson ?? null,
    }),

  renameCollection: (collectionId: number, name: string) =>
    invoke<void>("rename_collection", { collectionId, name }),

  deleteCollection: (collectionId: number) => invoke<void>("delete_collection", { collectionId }),

  setGameFavorite: (gameId: number, isFavorite: boolean) =>
    invoke<boolean>("set_game_favorite", { gameId, isFavorite }),

  setGamePlayStatus: (gameId: number, playStatus: string | null) =>
    invoke<string | null>("set_game_play_status", { gameId, playStatus }),

  addGamesToCollection: (collectionId: number, gameIds: number[]) =>
    invoke<number>("add_games_to_collection", { collectionId, gameIds }),

  removeGamesFromCollection: (collectionId: number, gameIds: number[]) =>
    invoke<number>("remove_games_from_collection", { collectionId, gameIds }),

  getCollectionGames: (options: {
    builtIn?: BuiltInCollectionKey;
    collectionId?: number;
    search?: string;
    sortBy?: string;
    sortDir?: "asc" | "desc";
    offset?: number;
    limit?: number;
  }) =>
    invoke<GamePageResult>("get_collection_games", {
      builtIn: options.builtIn ?? null,
      collectionId: options.collectionId ?? null,
      search: options.search || null,
      sortBy: options.sortBy || null,
      sortDir: options.sortDir || null,
      offset: options.offset ?? 0,
      limit: options.limit ?? 200,
    }),

  testMetadataProvider: (params: {
    provider: "screenscraper" | "igdb";
    username?: string;
    password?: string;
    devId?: string;
    devPassword?: string;
    clientId?: string;
    clientSecret?: string;
  }) =>
    invoke<MetadataConnectionTestResult>("test_metadata_provider", {
      provider: params.provider,
      username: params.username ?? null,
      password: params.password ?? null,
      devId: params.devId ?? null,
      devPassword: params.devPassword ?? null,
      clientId: params.clientId ?? null,
      clientSecret: params.clientSecret ?? null,
    }),

  fetchGameMetadata: (gameId: number, provider?: string) =>
    invoke<GameMetadataView | null>("fetch_game_metadata", {
      gameId,
      provider: provider ?? null,
    }),

  fetchSystemMetadata: (
    systemId: number,
    options?: { provider?: string; ownedOnly?: boolean; overwrite?: boolean }
  ) =>
    invoke<MetadataFetchResult>("fetch_system_metadata", {
      systemId,
      provider: options?.provider ?? null,
      ownedOnly: options?.ownedOnly ?? true,
      overwrite: options?.overwrite ?? false,
    }),

  getEmulatorPresets: () => invoke<EmulatorPresetView[]>("get_emulator_presets"),

  autodetectEmulators: () => invoke<DetectedEmulatorView[]>("autodetect_emulators"),

  listEmulatorProfiles: (systemId?: number) =>
    invoke<EmulatorProfileView[]>("list_emulator_profiles", { systemId: systemId ?? null }),

  saveEmulatorProfile: (profile: EmulatorProfileInput) =>
    invoke<EmulatorProfileView>("save_emulator_profile", { profile }),

  deleteEmulatorProfile: (profileId: number) =>
    invoke<void>("delete_emulator_profile", { profileId }),

  setDefaultEmulatorProfile: (systemId: number, profileId: number) =>
    invoke<void>("set_default_emulator_profile", { systemId, profileId }),

  setNativePortLaunchOverride: (
    portKey: string,
    customExePath: string | null,
    customArgs?: string | null
  ) =>
    invoke<void>("set_native_port_launch_override", {
      portKey,
      customExePath,
      customArgs: customArgs ?? null,
    }),

  getGamePlaySessions: (gameId: number, limit = 20) =>
    invoke<PlaySessionView[]>("get_game_play_sessions", { gameId, limit }),

  launchGameEmulator: (gameId: number, profileId?: number | null) =>
    invoke<LaunchResult>("launch_game_emulator", {
      gameId,
      profileId: profileId ?? null,
    }),

  launchGameNativePort: (gameId: number, portId: number) =>
    invoke<LaunchResult>("launch_game_native_port", { gameId, portId }),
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

export function onJobUpdated(handler: (payload: JobSnapshot) => void): UnlistenFn {
  return subscribeTauriEvent("job-updated", handler);
}

export function onInboxEvent(handler: (payload: InboxEventPayload) => void): UnlistenFn {
  return subscribeTauriEvent("inbox-event", handler);
}

export function onDatUpdatesAvailable(
  handler: (payload: DatUpdateCheckResult) => void
): UnlistenFn {
  return subscribeTauriEvent("dat-updates-available", handler);
}

export function onPlaySessionEnded(
  handler: (payload: PlaySessionEndedPayload) => void
): UnlistenFn {
  return subscribeTauriEvent("play-session-ended", handler);
}
