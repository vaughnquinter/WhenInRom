import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  ActivityEntry,
  AppSettings,
  CatalogEntryView,
  DiscoverResult,
  ExtraFileView,
  FileOpPreview,
  FileOpResult,
  IngestResult,
  OrganizeOptions,
  RomEntryView,
  SystemSummary,
} from "./types";

export const api = {
  getSystems: () => invoke<SystemSummary[]>("get_systems"),

  importDatFiles: (paths: string[]) =>
    invoke<SystemSummary[]>("import_dat_files", { paths }),

  importDatPack: (path: string) =>
    invoke<SystemSummary[]>("import_dat_pack", { path }),

  loadSampleDat: () => invoke<SystemSummary>("load_sample_dat"),

  setSystemFolder: (systemId: number, folderPath: string) =>
    invoke<SystemSummary>("set_system_folder", { systemId, folderPath }),

  deleteSystem: (systemId: number) =>
    invoke<void>("delete_system", { systemId }),

  scanSystem: (systemId: number) =>
    invoke<SystemSummary>("scan_system", { systemId }),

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

  revealInExplorer: (path: string) =>
    invoke<void>("reveal_in_explorer", { path }),

  getAllMissingRoms: (
    search?: string,
    region?: string,
    limit?: number | null
  ) =>
    invoke<RomEntryView[]>("get_all_missing_roms", {
      search: search || null,
      region: region || null,
      limit: limit === undefined ? null : limit,
    }),

  getExtras: (systemId?: number) =>
    invoke<ExtraFileView[]>("get_extras", { systemId: systemId ?? null }),

  getSettings: () => invoke<AppSettings>("get_settings"),

  saveSettings: (settings: AppSettings) =>
    invoke<void>("save_settings", { settings }),

  getDatCatalog: () => invoke<CatalogEntryView[]>("get_dat_catalog"),

  preloadDats: (catalogIds: string[]) =>
    invoke<SystemSummary[]>("preload_dats", { catalogIds }),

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

  getActivityLog: (limit = 100) =>
    invoke<ActivityEntry[]>("get_activity_log", { limit }),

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

  ingestDroppedPaths: (paths: string[]) =>
    invoke<IngestResult>("ingest_dropped_paths", { paths }),

  pickDatFiles: async (): Promise<string[]> => {
    const selected = await open({
      multiple: true,
      title: "Select DAT / XML Files (No-Intro, Redump, MAME)",
      filters: [
        {
          name: "DAT Files",
          extensions: ["dat", "xml"],
        },
      ],
    });
    if (!selected) return [];
    return Array.isArray(selected) ? selected : [selected];
  },

  pickDatPackZip: async (): Promise<string | null> => {
    const selected = await open({
      multiple: false,
      title: "Select No-Intro / Redump DAT Pack (.zip)",
      filters: [
        {
          name: "DAT Pack Archive",
          extensions: ["zip"],
        },
      ],
    });
    if (!selected || Array.isArray(selected)) return null;
    return selected;
  },

  pickSingleDatFile: async (): Promise<string | null> => {
    const selected = await open({
      multiple: false,
      title: "Select Replacement DAT / XML File",
      filters: [
        {
          name: "DAT Files",
          extensions: ["dat", "xml"],
        },
      ],
    });
    if (!selected || Array.isArray(selected)) return null;
    return selected;
  },

  pickFolder: async (title = "Select ROM Folder"): Promise<string | null> => {
    const selected = await open({
      directory: true,
      multiple: false,
      title,
    });
    if (!selected || Array.isArray(selected)) return null;
    return selected;
  },
};

export function formatBytes(bytes: number | null | undefined): string {
  if (bytes == null) return "—";
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.floor(Math.log(bytes) / Math.log(1024));
  return `${(bytes / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

export function formatPercent(have: number, total: number, decimals = 2): string {
  if (total <= 0) return (0).toFixed(decimals);
  return ((have / total) * 100).toFixed(decimals);
}

export function getPercentColorClass(have: number, total: number): string {
  if (total > 0 && have >= total) {
    return "text-amber-400 font-bold";
  }
  const pct = total > 0 ? (have / total) * 100 : 0;
  if (pct >= 90) {
    return "text-emerald-400";
  }
  if (pct >= 70) {
    return "text-sky-400";
  }
  return "text-zinc-100";
}
