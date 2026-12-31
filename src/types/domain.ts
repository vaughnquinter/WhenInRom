export type RomStatus = "have" | "missing" | "bad_hash";

export type GameStatus = "have" | "partial" | "missing" | "bad_hash";

export type MatchMethod =
  | "exact_sha1"
  | "exact_md5"
  | "exact_crc"
  | "exact_headerless"
  | "exact_hash"
  | "disc_header"
  | "rom_name"
  | "stem"
  | "title_fuzzy";

export type MismatchReason =
  | "unhashed_format"
  | "chd_container"
  | "hash_skipped_large"
  | "header_mismatch"
  | "content_mismatch"
  | "size_and_hash_mismatch"
  | "duplicate_hash_fallback"
  | "hash_mismatch";

export interface VerifyGameResult {
  status: "verified" | "mismatch" | "container_ok";
  summary: string;
  updatedDb: boolean;
}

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
  datLastChecked?: string | null;
  mediaSlug?: string | null;
  raConsoleId?: number | null;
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
  catalogId?: string | null;
  datLastChecked?: string | null;
  mediaSlug?: string | null;
  raConsoleId?: number | null;
  totalRoms: number;
  haveCount: number;
  partialCount?: number;
  missingCount: number;
  badHashCount: number;
  extraCount: number;
  totalSize?: number;
  matchedSize?: number;
  folderHasFiles: boolean;
  subcategories: SystemSubcategory[];
}

export interface RomEntryView {
  id: number;
  gameId?: number;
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
  matchedMd5?: string | null;
  matchedSha1?: string | null;
  verifiedFormat?: string | null;
  matchMethod?: string | null;
  mismatchReason?: string | null;
}

export interface GameEntryView {
  id: number;
  systemId: number;
  systemName: string;
  name: string;
  description: string;
  cloneOf: string | null;
  parentGameId: number | null;
  category: string;
  region: string;
  languages: string;
  revisionScore: number;
  discNumber: number | null;
  classification: RomClassification;
  is1g1r: boolean;
  status: GameStatus;
  totalSize: number;
  matchedSize: number;
  romCount: number;
  matchedRomCount: number;
  primaryFormat: string | null;
  primaryCrc: string | null;
  primaryMatchedPath: string | null;
  raGameId: number | null;
  raAchievementCount: number | null;
  raStatus?: "supported" | "wrong_revision" | null;
  boxartStatus: string;
  boxartPath?: string | null;
  pcPortStatus: string | null;
  primaryMismatchReason?: string | null;
  primaryMatchMethod?: string | null;
  isFavorite?: boolean;
  playStatus?: PlayStatus | null;
  playTimeSecs?: number;
  playCount?: number;
  lastPlayedAt?: string | null;
  releaseYear?: number | null;
  genre?: string | null;
  rating?: number | null;
}

export type PlayStatus = "playing" | "play_next" | "completed" | "backlog";

export interface CollectionView {
  id: number;
  name: string;
  kind: "custom" | "smart";
  queryJson: string | null;
  gameCount: number;
  createdAt: string;
}

export interface SmartFilterQuery {
  systemId?: number | null;
  status?: string | null;
  region?: string | null;
  classification?: string | null;
  raFilter?: string | null;
  portFilter?: string | null;
  favoriteOnly?: boolean | null;
  playStatus?: string | null;
  genre?: string | null;
  search?: string | null;
  sortBy?: string | null;
  sortDir?: "asc" | "desc" | null;
}

export interface LibraryCountsView {
  favorites: number;
  playNext: number;
  playing: number;
  completed: number;
  recentlyPlayed: number;
}

export interface GameMetadataView {
  gameId: number;
  releaseYear: number | null;
  genre: string | null;
  developer: string | null;
  publisher: string | null;
  overview: string | null;
  players: string | null;
  rating: number | null;
  provider: string | null;
  providerGameId: string | null;
  screenshots: string[];
  fetchedAt: string | null;
}

export interface MetadataFetchResult {
  fetched: number;
  skipped: number;
  missing: number;
  failed: number;
  screenshotsCached: number;
  cancelled: boolean;
}

export interface MetadataConnectionTestResult {
  ok: boolean;
  provider: string;
  message: string;
}

export interface EmulatorPresetView {
  id: string;
  name: string;
  argsTemplate: string;
  needsCore: boolean;
  extractArchives: boolean;
  catalogIds: string[];
}

export interface EmulatorProfileView {
  id: number;
  systemId: number;
  name: string;
  exePath: string;
  corePath: string | null;
  argsTemplate: string;
  extractArchives: boolean;
  isDefault: boolean;
  lastUsedAt: string | null;
}

export interface EmulatorProfileInput {
  id?: number | null;
  systemId: number;
  name: string;
  exePath: string;
  corePath?: string | null;
  argsTemplate: string;
  extractArchives: boolean;
  isDefault: boolean;
}

export interface DetectedEmulatorView {
  presetId: string;
  name: string;
  exePath: string;
  argsTemplate: string;
  needsCore: boolean;
  extractArchives: boolean;
  catalogIds: string[];
}

export interface PlaySessionView {
  id: number;
  gameId: number;
  launchKind: string;
  launcherName: string;
  startedAt: string;
  endedAt: string | null;
  durationSecs: number;
}

export interface LaunchResult {
  gameId: number;
  sessionId: number | null;
  launcherName: string;
  launchKind: string;
  trackingPlayTime: boolean;
}

export interface PlaySessionEndedPayload {
  gameId: number;
  sessionId: number;
  launcherName: string;
  durationSecs: number;
  totalPlayTimeSecs: number;
  playCount: number;
}

export interface GamePageResult {
  items: GameEntryView[];
  totalCount: number;
  hasMore: boolean;
}

export interface GameDetailView {
  game: GameEntryView;
  roms: RomEntryView[];
  clones: GameEntryView[];
  nativePorts?: GameNativePortView[];
  metadata?: GameMetadataView | null;
  collectionIds?: number[];
  emulatorProfiles?: EmulatorProfileView[];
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

export type AppTheme = "dark" | "light" | "high-contrast";

export type AppDensity = "comfortable" | "compact";

export type InboxMode = "off" | "notify" | "auto_sort";

export type LibraryMode = "managed" | "external";

export interface AppSettings {
  sevenZipPath: string;
  chdmanPath: string;
  dolphinToolPath?: string;
  raUsername: string;
  raApiKey: string;
  screenscraperUsername?: string;
  screenscraperPassword?: string;
  screenscraperDevId?: string;
  screenscraperDevPassword?: string;
  igdbClientId?: string;
  igdbClientSecret?: string;
  mainRomFolder: string;
  libraryMode?: LibraryMode;
  hideEmptyConsoles: boolean;
  oneG1rEnabled: boolean;
  oneG1rRegionOrder: string;
  oneG1rFilterImports: boolean;
  inboxFolder?: string;
  inboxMode?: InboxMode;
  theme?: AppTheme;
  density?: AppDensity;
  datUpdateFrequency?: "manual" | "weekly" | "startup";
  autoFetchBoxart?: boolean;
  autoCheckAppUpdates?: boolean;
}

export interface OutdatedDatSystem {
  systemId: number;
  systemName: string;
  catalogId: string;
  remoteEtag: string | null;
}

export interface DatUpdateCheckResult {
  checkedCount: number;
  upToDateCount: number;
  skippedCount: number;
  outdatedSystems: OutdatedDatSystem[];
  checkedAt: string;
}

export interface BoxartFetchResult {
  fetched: number;
  alreadyCached: number;
  missing: number;
  failed: number;
  cancelled: boolean;
}

export interface MediaCacheStats {
  cachedCount: number;
  missingCount: number;
  pendingCount: number;
  diskBytes: number;
}

export interface RaConnectionTestResult {
  ok: boolean;
  username: string;
  totalPoints: number;
  totalSoftcorePoints: number;
  message: string;
}

export interface RaSyncResult {
  systemsSynced: number;
  gamesMatched: number;
  wrongRevisionCount: number;
  errors: string[];
}

export interface PortHashRequirementView {
  sha1: string | null;
  md5: string | null;
  crc: string | null;
  n64Id: string | null;
  discSerial: string | null;
  requirementLabel: string | null;
}

export interface GameNativePortView {
  portId: number;
  portKey?: string;
  projectName: string;
  kind: string;
  status: "installed_ready" | "rom_verified_ready" | "wrong_revision" | "rom_missing";
  homepageUrl: string | null;
  sourceProviders: string[];
  installedVia: string | null;
  localLaunchPath: string | null;
  customExePath?: string | null;
  customArgs?: string | null;
  hashes: PortHashRequirementView[];
}

export interface NativePortSourceView {
  id: number;
  provider: string;
  displayName: string;
  enabled: boolean;
  localPath: string | null;
  catalogUrl: string | null;
  lastSynced: string | null;
  detectedPath: string | null;
}

export interface NativePortSourceInput {
  provider: string;
  enabled: boolean;
  localPath: string | null;
  catalogUrl: string | null;
}

export interface PortSyncSummary {
  sourcesChecked: number;
  portsTotal: number;
  matchedGames: number;
  installedReady: number;
  romVerifiedReady: number;
  warnings: string[];
}

export interface DiagnosticsReport {
  appVersion: string;
  os: string;
  arch: string;
  portableMode: boolean;
  schemaVersion: number;
  systemCount: number;
  gameCount: number;
  romCount: number;
  dataDir: string;
  logFilePath: string | null;
  recentLogs: string;
  formattedText: string;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseUrl: string | null;
  releaseNotes: string | null;
  isPortable: boolean;
  checkedAt: string;
}

export type JobKind =
  | "scan"
  | "dat_refresh"
  | "drop_ingest"
  | "convert"
  | "media_fetch"
  | "metadata_fetch"
  | "ra_sync"
  | "port_sync"
  | "tool_install";

export type JobStatus = "queued" | "running" | "completed" | "cancelled" | "failed";

export interface JobSnapshot {
  id: string;
  kind: JobKind;
  title: string;
  phase: string;
  status: JobStatus;
  current: number;
  total: number;
  bytesCurrent: number;
  bytesTotal: number;
  currentItem: string;
  error: string | null;
  createdAt: string;
  updatedAt: string;
  undoBatchId: number | null;
  cancellable: boolean;
}

export interface ToolStatusView {
  id: string;
  name: string;
  installed: boolean;
  source: "managed" | "custom" | "system" | "missing";
  resolvedPath: string | null;
  version: string | null;
  canAutoInstall: boolean;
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
  tier: "core" | "extended";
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
  batchId?: number | null;
}

export interface FileOpBatchView {
  id: number;
  timestamp: string;
  action: string;
  summary: string;
  status: "applied" | "undone" | "partial_undo";
  entryCount: number;
  canUndo: boolean;
}

export interface UndoBatchResult {
  batchId: number;
  reverted: number;
  skipped: number;
  failed: number;
  status: "undone" | "partial_undo";
  errors: string[];
}

export interface ConvertRequest {
  gameIds: number[];
  target: "chd_cd" | "chd_dvd" | "rvz" | "torrentzip";
  trashSources: boolean;
}

export interface ConvertPreviewItem {
  gameId: number;
  gameName: string;
  sourcePath: string;
  targetPath: string;
  sourceSize: number;
  status: "ready" | "skip";
  reason: string | null;
}

export interface ConvertPreview {
  target: string;
  readyCount: number;
  skipCount: number;
  requiredBytes: number;
  availableBytes: number;
  missingTool: string | null;
  items: ConvertPreviewItem[];
}

export interface ConvertResult {
  succeeded: number;
  skipped: number;
  failed: number;
  bytesSaved: number;
  batchId: number | null;
  errors: string[];
}

export interface TrashRequest {
  romIds?: number[];
  gameIds?: number[];
  extraIds?: number[];
}

export interface InboxEventPayload {
  folder: string;
  paths: string[];
  count: number;
  autoSorted: boolean;
  movedCount: number;
  batchId: number | null;
}

export interface InboxStatus {
  folder: string | null;
  mode: InboxMode;
}

export type IngestTransferMode = "move" | "copy";

export type IngestConflictPolicy = "skip" | "overwrite" | "keep_both";

export type IngestArchiveKind =
  "none" | "single_zip" | "multi_zip" | "nested_zip" | "single_7z" | "other_archive";

export interface IngestOptions {
  transferMode: IngestTransferMode;
  extractArchives: boolean;
  renameToCanonical: boolean;
  verifiedOnly: boolean;
  conflictPolicy: IngestConflictPolicy;
  includeSidecars: boolean;
  apply1g1rFilter: boolean;
}

export interface IngestPreviewItem {
  id: number;
  fileName: string;
  sourcePath: string;
  archiveKind: IngestArchiveKind;
  archiveMemberName: string | null;
  isSidecar: boolean;
  pairedParentId: number | null;
  fileSize: number;
  crc: string | null;
  md5: string | null;
  sha1: string | null;
  romId: number | null;
  systemId: number | null;
  systemName: string | null;
  gameName: string | null;
  canonicalRomName: string | null;
  targetFolder: string | null;
  matchStatus: "have" | "bad_hash" | "unmatched" | "sidecar";
  matchMethod: string | null;
  mismatchReason: string | null;
  alreadyInTargetFolder: boolean;
  willCreateTargetFolder: boolean;
  filteredBy1g1r: boolean;
  existingConflict: boolean;
  existingCanonicalConflict: boolean;
  existingUnzippedConflict: boolean;
  existingUnzippedCanonicalConflict: boolean;
  skipReason: string | null;
}

export interface IngestPreview {
  planId: string;
  totalFiles: number;
  defaultApply1g1r: boolean;
  items: IngestPreviewItem[];
}

export interface IngestApplyRequest {
  planId: string;
  options: IngestOptions;
  selectedItemIds: number[];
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
  batchId?: number | null;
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
  isPortableMode: boolean;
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

export type OnboardingMode = "managed" | "external";

export interface OnboardingSetupRequest {
  mode: OnboardingMode;
  libraryFolder: string | null;
  folderMappings: FolderMappingInput[];
  oneG1rEnabled: boolean;
  oneG1rRegionOrder: string;
  oneG1rFilterImports: boolean;
}
