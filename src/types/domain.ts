export type RomStatus = "have" | "missing" | "bad_hash";

export type RomClassification = "retail" | "bios" | "prototype" | "hack" | "homebrew" | "revision";

export type ExtraClassification =
  | "wrong_system"
  | "duplicate"
  | "hack"
  | "disc_compressed"
  | "homebrew"
  | "bios"
  | "prototype"
  | "unidentified";

export type ActivityKind = "scan" | "ingest" | "file_op";

export interface SystemSubcategory {
  key: string;
  label: string;
  totalRoms: number;
  haveCount: number;
}

export interface SystemSummary {
  id: number;
  name: string;
  description: string;
  version: string;
  datPath: string;
  romFolder: string | null;
  lastScanned: string | null;
  totalRoms: number;
  haveCount: number;
  missingCount: number;
  badHashCount: number;
  extraCount: number;
  folderHasFiles: boolean;
  subcategories: SystemSubcategory[];
}

export interface RomEntryView {
  id: number;
  systemId: number;
  systemName: string;
  gameName: string;
  romName: string;
  region: string;
  size: number | null;
  crc: string | null;
  md5: string | null;
  sha1: string | null;
  serial?: string | null;
  status: RomStatus;
  classification: RomClassification;
  matchedFilePath: string | null;
  matchedFileSize: number | null;
  matchedCrc: string | null;
}

export interface ExtraFileView {
  id: number;
  systemId: number;
  systemName: string;
  filePath: string;
  fileName: string;
  archiveMember: string | null;
  fileSize: number;
  crc: string | null;
  sha1: string | null;
  reason: string;
  classification: ExtraClassification;
  matchedSystemName: string | null;
  matchedGameName: string | null;
}

export interface AppSettings {
  sevenZipPath: string;
  chdmanPath: string;
  raUsername: string;
  raApiKey: string;
  mainRomFolder: string;
  hideEmptyConsoles: boolean;
  oneG1rEnabled: boolean;
  oneG1rRegionOrder: string;
  oneG1rFilterImports: boolean;
}

export interface OrganizeOptions {
  createMissingFolders: boolean;
  renameFolders: boolean;
  nestByManufacturer: boolean;
}

export interface CatalogEntryView {
  id: string;
  systemName: string;
  category: string;
  alreadyImported: boolean;
}

export interface DiscoverResult {
  mainFolder: string;
  matchedCount: number;
  downloadedCount: number;
  unmatchedFolders: string[];
}

export interface FileOpItem {
  id: number;
  sourcePath: string;
  targetPath: string;
  label: string;
  status: "ready" | "skip";
  reason: string | null;
}

export interface FileOpPreview {
  action: string;
  readyCount: number;
  skipCount: number;
  items: FileOpItem[];
}

export interface FileOpResult {
  succeeded: number;
  skipped: number;
  failed: number;
  errors: string[];
}

export interface IngestResultItem {
  fileName: string;
  sourcePath: string;
  targetPath: string | null;
  systemName: string | null;
  gameName: string | null;
  status: "moved" | "already_placed" | "skipped" | "unmatched" | "error";
  reason: string | null;
}

export interface IngestResult {
  totalFiles: number;
  movedCount: number;
  skippedCount: number;
  unmatchedCount: number;
  errorCount: number;
  items: IngestResultItem[];
}

export interface ActivityEntry {
  id: number;
  timestamp: string;
  kind: ActivityKind;
  summary: string;
  details: string;
}

export interface OnboardingInfo {
  portableRomsPath: string;
  sevenZipFound: boolean;
  chdmanFound: boolean;
}

export interface FolderPreviewMatch {
  folderName: string;
  folderPath: string;
  catalogId: string | null;
  systemName: string | null;
  hasFiles: boolean;
}

export interface FolderDiscoveryPreview {
  mainFolder: string;
  matched: FolderPreviewMatch[];
  unmatched: FolderPreviewMatch[];
}

export interface FolderMappingInput {
  catalogId: string;
  folderPath: string;
}

export type OnboardingMode = "fresh" | "catalog_in_place" | "copy_verified";

export interface OnboardingSetupRequest {
  mode: OnboardingMode;
  sourceFolder: string | null;
  folderMappings: FolderMappingInput[];
  oneG1rEnabled: boolean;
  oneG1rRegionOrder: string;
  oneG1rFilterImports: boolean;
}
