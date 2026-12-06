# WhenInRom — Architecture Audit & Modernization Plan

> **Status:** In Progress — Phase 4 Complete (awaiting Phase 5 approval).  
> **Scope:** Full-stack audit of Frontend (`src/`, Vite, TypeScript), Backend (`src-tauri/`, Rust, SQLite), and Portable Windows Build Pipeline (`data/`, `build-portable.ps1`, `run-dev.ps1`, `WebView2Loader.dll`).

---

## 1. Executive Summary & Top 5 Architectural / Reliability Issues

After auditing every source file, configuration file, and build script in the workspace (excluding `node_modules/`, `dist/`, `release/`, and `src-tauri/target/`), the current codebase is feature-rich and functional (`tsc --noEmit` currently passes), but has accumulated significant structural debt across ~6,700 LOC of Rust and ~4,600 LOC of TypeScript.

### Top 5 Issues Found

1. **Severe SQLite Lock Contention, O(N²) Queries, & Main-Thread Blocking I/O (`src-tauri/src/lib.rs`, `src-tauri/src/db.rs`, `src-tauri/src/file_ops.rs`)**
   - A single `Arc<Mutex<Database>>` is held during slow filesystem traversals: `db.get_systems()` (`db.rs:391-395`) runs `WalkDir` (`folder_contains_files`, up to depth 3) for **every** system while holding the DB lock, and `scan_all_systems` (`lib.rs:687`) / `refresh_all_dats` (`lib.rs:1125`) call `reconcile_alias_folders(&db)` while holding the lock.
   - `db.get_system(system_id)` (`db.rs:630-636`) calls `self.get_systems()` and filters in Rust. Because `import_dat_pack` (`lib.rs:360`), `import_dat_files` (`lib.rs:220`), and `preload_dats` (`lib.rs:905-911`) call `get_system(id)` inside loops, batch-importing $N$ DATs triggers **$O(N^2)$ full-DB queries, $O(N^2)$ disk walks, and $O(N^2)$ 1G1R scans**.
   - With `data/wheninrom.db` already at ~115 MB (+ 44 MB WAL), enabling 1G1R loads **every row of `dat_roms`** into memory on every `get_systems()`, `get_system()`, `get_system_roms()`, and `get_all_missing_roms()` call—and `get_all_missing_roms` (`db.rs:968, 1005`) executes it **twice** in a single invocation.
   - Multiple `async` Tauri commands (`import_dat_files`, `import_dat_pack`, `discover_main_rom_folder`, `preload_dats`, `refresh_system_dat`, `refresh_all_dats`) acquire `state.db.lock()` directly on Tokio async worker threads (and `discover_main_rom_folder` runs disk walks on the async thread), while synchronous commands (`get_settings`, `save_settings`, `set_system_folder`, `delete_system`, `get_dat_catalog`) block the IPC thread directly.
   - `file_ops.rs` (`apply_canonical_rename`, `apply_move_wrong_system`, `apply_move_duplicates`, `apply_organize_collection`) holds the mutable `Database` lock for the entire duration of multi-file disk moves/renames.

2. **Monolithic God Files & Tight Cross-Layer Coupling (`src-tauri/src/{lib,db,scanner,file_ops}.rs`, `src/App.tsx`, `SystemDetail.tsx`, `Sidebar.tsx`, `SettingsView.tsx`)**
   - Four Rust files exceed 1,500 lines each (`lib.rs` 1,571, `db.rs` 1,658, `scanner.rs` 1,751, `file_ops.rs` 1,718). `scanner::run_scan` and `file_ops::ingest_dropped_paths` directly depend on `tauri::AppHandle` for progress emission, making the core scan/ingest engines untestable without a Tauri runtime. Circular module coupling exists (`db -> scanner::is_ignored_dir`, `one_g1r -> scanner::normalize_title_key`).
   - `src/App.tsx` (885 lines) owns 22+ state hooks, all Tauri event/window subscriptions, keyboard shortcuts, 15+ async workflows, and drills 10–15 props into views (`Overview` 15 props, `SettingsView` 13 props, `SystemDetail` 10 props, `Titlebar` 10 props).
   - Domain helpers are copy-pasted across components (`splitSystemName` in `Sidebar.tsx:24` & `Overview.tsx:20`; `visibleSystems` predicate in `Sidebar.tsx:168`, `Overview.tsx:80`, and `db.rs:970`; extra categories in `Sidebar.tsx:46` & `ExtrasView.tsx:9`), and `MissingTracker`/`ExtrasView` import UI primitives (`StatusBadge`, `ClassificationBadge`) out of `SystemDetail.tsx`.

3. **Untyped Error Handling, Unhandled Promise Rejections, & Shared Cancellation Races (`src-tauri/src/lib.rs`, `dat.rs`, `src/App.tsx`, `src/components/*.tsx`)**
   - All 33 Tauri commands erase error semantics into `Result<T, String>`. The frontend cannot distinguish user cancellation (`"Scan cancelled by user."`), missing paths, or I/O failures—so cancelling a scan flashes a red error banner.
   - Startup panics via `.expect("failed to initialize database")` (`lib.rs:1435`) instead of returning `Err` from Tauri's `setup` closure. `dat.rs:198-205` recompiles 8 `Regex::new(...).unwrap()` patterns on every ClrMamePro DAT parse.
   - A single global `cancel_flag: Arc<AtomicBool>` is shared across scans and drop-ingest without mutual exclusion; overlapping operations clobber each other's cancellation state, and `ingest_dropped_paths` never checks `cancel_flag` during ZIP extraction (`file_ops.rs:1131`) or sorting (`file_ops.rs:1051`).
   - Frontend components have widespread unhandled promise rejections and missing error UI: `SystemDetail.tsx:126,170,532,586`, `MissingTracker.tsx:52,71`, `SettingsView.tsx:68,71,91,558`, `PreloadModal.tsx:20`, `ActivityModal.tsx:39`, `ExtrasView.tsx:266,308`, `FileOpModal.tsx:41` (`handleConfirmFileOp`), unguarded `navigator.clipboard.writeText(...)` calls, and a React StrictMode bug in `App.tsx:291-301` that fires async IPC (`getSettings` -> `saveSettings`) **inside** a `setShowEmptyFolders` state updater.

4. **Frontend Rendering, Search, & Virtualization Bottlenecks (`SystemDetail.tsx`, `MissingTracker.tsx`, `useVirtualRows.ts`, `Sidebar.tsx`, `App.tsx`)**
   - Neither `SystemDetail` nor `MissingTracker` debounces search input: every keystroke fires a Tauri IPC call -> SQLite `LIKE '%...%'` scan -> full 1G1R calculation.
   - `useVirtualRows` (`src/hooks/useVirtualRows.ts`) never resets `scrollTop` when filters, search, or selected system change, leaving users stranded on blank rows below a shorter filtered list.
   - `App.tsx:304-306` eagerly invokes `api.getExtras()` (which performs chunked cross-system CRC/SHA1 joins in SQLite) on initial mount and on **every** `refreshKey` increment, even when the user is not viewing Extras.
   - `Sidebar.tsx` recomputes `manufacturerGroups`, `totalMissing`, and `totalExtras` on every render—including every mousemove pixel while dragging the sidebar resize handle—and `ExtrasView.tsx` recomputes `counts` and `filtered` without `useMemo`.

5. **Data Integrity, Encoding Corruption, Security, & Portable Build Fragility (`file_ops.rs`, `lib.rs`, `tauri.conf.json`, `build-portable.ps1`)**
   - **UTF-8 mojibake** corrupts 10 user-facing strings in `file_ops.rs` (`L158, 334, 349, 363, 378, 391, 466, 628, 630, 1414`, e.g., `ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ` instead of `—` and `ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢` instead of `→`), alongside leftover `"Romulation"` branding (`lib.rs:370`, `file_ops.rs:1685`).
   - **Portable path inconsistency:** `import_dat_files` (`lib.rs:195-224`) and local `refresh_system_dat` (`lib.rs:1061-1068`) store raw absolute host paths in SQLite instead of copying DATs into `data/dats/` and storing portable `"dats/<file>"` references (unlike `import_dat_pack` and `preload_dats`).
   - **`build-portable.ps1` silent stale-build hazard:** `npx tauri build --no-bundle` (`L9`) does not check `$LASTEXITCODE`; in PowerShell, `$ErrorActionPreference = "Stop"` does not halt on failed native commands, so a failed build can silently copy a stale `src-tauri\target\release\wheninrom.exe` into `release\WhenInRom\`. It also hardcodes a single WinGet package directory for WinLibs MinGW64 and does not verify `WebView2Loader.dll` landed in `$OutDir` (or fall back to root `WebView2Loader.dll`).
   - **Security & Windows process hygiene:** `tauri.conf.json:27` sets `"csp": null`; `reveal_in_explorer` (`lib.rs:746`) passes unvalidated paths to `explorer.exe`; `curl.exe` (`lib.rs:842`) and `7z.exe` (`scanner.rs:888`) spawn without `CREATE_NO_WINDOW` (`0x08000000`) or network timeouts, risking flashing console windows or hung downloads in release builds.

---

## 2. Detailed Stack-Specific Diagnosis

### A. Frontend (`src/`, `index.html`, `tsconfig.json`, `vite.config.ts`, `package.json`)
- **Tooling gaps:** No ESLint, Prettier, or frontend unit test runner (Vitest). `tsconfig.json` enables `strict: true` but omits `noUncheckedIndexedAccess`, `noImplicitReturns`, and `verbatimModuleSyntax`.
- **IPC leakage:** While `invoke()` calls live in `src/api.ts`, raw `@tauri-apps/api/event` (`listen`) and `@tauri-apps/api/window` (`getCurrentWindow`) are called directly inside `App.tsx` and `Titlebar.tsx`. Meanwhile, `src/api.ts` mixes IPC wrappers, dialog pickers, and Tailwind UI formatting helpers (`getPercentColorClass`).
- **Weak domain typing (`src/types.ts`):** `classification`, `phase`, `kind`, and `action` are typed as plain `string` rather than string literal unions; no typed error payload exists for rejected Tauri commands.
- **State & UX defects:**
  - `SettingsView.tsx:67-69` re-fetches settings whenever `oneG1rEnabled` or `showEmptyFolders` toggles, clobbering unsaved edits in text inputs (`sevenZipPath`, `chdmanPath`, `oneG1rRegionOrder`).
  - `QuickJumpModal.tsx:194` jumps to the system tab when selecting a ROM result without passing the ROM name/search query to locate it.
  - Toast timers in `App.tsx:76` are never cleared on unmount.
  - `PreloadModal.tsx` has no loading indicator or error banner if `getDatCatalog()` fails.

### B. Backend (`src-tauri/`)
- **Database (`db.rs`):**
  - Missing `PRAGMA busy_timeout = 5000;` (WAL mode alone still throws `SQLITE_BUSY` on concurrent readers/writers).
  - No `PRAGMA user_version` schema versioning (`ALTER TABLE` error is silently discarded at `db.rs:115`).
  - `save_settings` runs 8 autocommit statements instead of one transaction; `get_settings` executes 8 separate queries.
  - `scan_cache` grows unboundedly and is never pruned when ROMs are moved, renamed, or deleted.
  - `get_system_roms_filtered` computes `classification` in Rust on every row, forcing full-system scans whenever a classification filter is active (`db.rs:905`).
- **Scanner & File Ops (`scanner.rs`, `file_ops.rs`):**
  - `file_ops.rs` has CRLF line endings + corrupted UTF-8 strings; `apply_canonical_rename` and `apply_organize_collection` don't update or invalidate `scan_cache` entries for renamed/moved paths.
  - `unique_dest_path` (`file_ops.rs:107`) silently falls back to returning an existing colliding path after 999 attempts instead of returning an error.
  - `dat.rs:198-205` compiles 8 regexes per ClrMamePro file instead of using `OnceLock`.
- **Capabilities (`src-tauri/capabilities/default.json`):**
  - Permissions are already reasonably scoped to `main` window controls and dialogs, though `dialog:default` overlaps with explicit `dialog:allow-open`/`dialog:allow-save` (and `dialog:allow-save` is currently unused because exports use browser `Blob` downloads).

### C. Data & Build Pipeline (`data/`, `build-portable.ps1`, `run-dev.ps1`)
- **Portable root resolution (`lib.rs:55-73`):** Correctly distinguishes dev mode (`src-tauri/target/<profile>/wheninrom.exe` -> repo root `data/`) from portable release mode (`<exe_dir>/data/`), and configures `WEBVIEW2_USER_DATA_FOLDER` before WebView initialization. **This behavior MUST be preserved.**
- **MinGW GNU toolchain (`x86_64-pc-windows-gnu`):** `build-portable.ps1` and `run-dev.ps1` depend on WinLibs MinGW64 UCRT (`mingw64\bin`) for both building and copying runtime DLLs via `objdump.exe`, and `cargo test --lib` requires `mingw64\bin` on `PATH` to avoid `STATUS_ENTRYPOINT_NOT_FOUND` (`0xc0000139`). Adding a dedicated `scripts/dev-env.ps1` (or shared helper) + `test-backend.ps1` ensures repeatable local checks.
- **Root `WebView2Loader.dll`:** Currently sits in repo root (`160 KB`), not referenced by `build-portable.ps1` as a fallback if missing from `target\release\`.

---

## 3. Target Architecture (Before vs. After)

### Frontend (`src/`)

#### Before (21 files)
```text
src/
├── main.tsx
├── index.css
├── App.tsx                       # 885 LOC god component (state, listeners, IPC, modals, routing)
├── api.ts                        # 225 LOC (invoke + dialogs + Tailwind formatters)
├── types.ts                      # 160 LOC (loose string types)
├── hooks/
│   └── useVirtualRows.ts         # 71 LOC (stale scrollTop bug)
└── components/
    ├── ActivityModal.tsx         # 131 LOC
    ├── ConfirmModal.tsx          # 73 LOC
    ├── ContextMenu.tsx           # 92 LOC
    ├── DropIngestOverlay.tsx     # 160 LOC
    ├── ErrorBoundary.tsx         # 71 LOC
    ├── ExtrasView.tsx            # 347 LOC (unmemoized)
    ├── FileOpModal.tsx           # 174 LOC
    ├── MissingTracker.tsx        # 327 LOC (no debounce, no catch)
    ├── Overview.tsx              # 532 LOC (15 props, duplicated helpers)
    ├── PreloadModal.tsx          # 164 LOC
    ├── QuickJumpModal.tsx        # 370 LOC
    ├── SettingsView.tsx          # 586 LOC (4 sections, clobbered form state)
    ├── Sidebar.tsx               # 634 LOC (unmemoized, duplicated helpers)
    ├── SystemDetail.tsx          # 752 LOC (no debounce, exports shared badges)
    ├── Titlebar.tsx              # 321 LOC (direct @tauri-apps/api/window)
    └── ToastContainer.tsx        # 62 LOC
```

#### After (Modular, Strict Separation of Concerns)
```text
src/
├── main.tsx
├── index.css
├── App.tsx                       # ~120 LOC root shell (providers, layout, active view, modals)
├── types/
│   ├── index.ts                  # Barrel re-export
│   ├── domain.ts                 # SystemSummary, RomEntryView, ExtraFileView, literal unions
│   ├── ipc.ts                    # Progress, FileOp, Ingest, Settings, Activity, AppError
│   └── navigation.ts             # NavTab (decoupled from Sidebar)
├── api/
│   ├── tauri.ts                  # Typed invoke() client, structured AppError parser, event listeners
│   ├── dialogs.ts                # @tauri-apps/plugin-dialog wrappers
│   └── window.ts                 # Window show/min/max/close & drag-drop listener wrapper
├── domain/
│   ├── systems.ts                # splitSystemName, filterVisibleSystems, groupByManufacturer, collection stats
│   ├── extras.ts                 # EXTRA_CATEGORIES, countExtrasByClassification, filterExtras
│   ├── formatters.ts             # formatBytes, formatPercent, getPercentColorClass, formatTailPath, formatEpoch
│   └── exporters.ts              # Missing-list TSV/text formatters & file export helper
├── state/
│   ├── AppContext.tsx            # Collection state provider (systems, settings flags, refreshKey, error)
│   ├── useCollectionActions.ts   # Async IPC workflows with uniform loading/error/toast/cancel handling
│   ├── useFileOpModal.ts         # FileOp preview/confirm state machine
│   ├── useDropIngest.ts          # Window drag-drop & ingest lifecycle hook
│   └── useToasts.ts              # Toast queue with timer cleanup on unmount
├── hooks/
│   ├── useVirtualRows.ts         # Fixed virtualizer (resets scroll on resetKey change)
│   ├── useDebouncedValue.ts      # 200ms debounce hook for search inputs
│   ├── useLocalStorageState.ts   # Safe JSON localStorage hook
│   ├── useSidebarResize.ts       # Pointer drag-resize hook extracted from Sidebar
│   └── useGlobalShortcuts.ts     # Ctrl+K, Ctrl+,, F5/Ctrl+R shortcuts
└── components/
    ├── common/
    │   ├── Badges.tsx            # StatusBadge, ClassificationBadge, FilterPill
    │   ├── ConfirmModal.tsx
    │   ├── ContextMenu.tsx
    │   ├── ErrorBoundary.tsx
    │   └── ToastContainer.tsx
    ├── layout/
    │   ├── Titlebar.tsx
    │   └── Sidebar.tsx
    ├── overview/
    │   ├── Overview.tsx
    │   ├── OverviewHero.tsx
    │   └── SystemCard.tsx
    ├── system-detail/
    │   ├── SystemDetail.tsx
    │   ├── SystemHeader.tsx
    │   └── RomTable.tsx
    ├── missing/
    │   └── MissingTracker.tsx
    ├── extras/
    │   └── ExtrasView.tsx
    ├── settings/
    │   ├── SettingsView.tsx
    │   ├── DatManagementSection.tsx
    │   ├── OrganizerSection.tsx
    │   ├── GeneralPathsSection.tsx
    │   └── IntegrationsSection.tsx
    └── modals/
        ├── ActivityModal.tsx
        ├── DropIngestOverlay.tsx
        ├── FileOpModal.tsx
        ├── PreloadModal.tsx
        └── QuickJumpModal.tsx
```

---

### Backend (`src-tauri/src/`)

#### Before (10 files)
```text
src-tauri/src/
├── main.rs                       # 5 LOC
├── lib.rs                        # 1,571 LOC (bootstrap, window state, 33 commands, curl, discovery)
├── models.rs                     # 210 LOC
├── db.rs                         # 1,658 LOC (schema, all SQL, 1G1R, disk WalkDir)
├── scanner.rs                    # 1,751 LOC (discovery, hashing, formats, matcher, AppHandle emit)
├── file_ops.rs                   # 1,718 LOC (rename, moves, organize, ingest, sidecars, mojibake)
├── dat.rs                        # 286 LOC (XML + ClrMamePro parser, uncached regexes)
├── catalog.rs                    # 423 LOC (static catalog + alias matcher)
├── classify.rs                   # 140 LOC
└── one_g1r.rs                    # 214 LOC
```

#### After (Layered: Commands / Services / DB / Models)
```text
src-tauri/src/
├── main.rs                       # 5 LOC (unchanged)
├── lib.rs                        # ~120 LOC (Tauri Builder, setup wiring, invoke_handler)
├── app_state.rs                  # AppState, per-operation CancellationToken / OperationCoordinator
├── error.rs                      # AppError (thiserror + Serialize -> { code, message })
├── portable.rs                   # resolve_portable_root, PortablePaths, resolve_tool_path, legacy migration
├── window_state.rs               # WindowState persistence & on_window_event handler
├── models/
│   ├── mod.rs
│   ├── system.rs                 # SystemSummary, SystemSubcategory, CatalogEntryView, DiscoverResult
│   ├── rom.rs                    # RomEntryView, ParsedDat, ParsedRomEntry
│   ├── extra.rs                  # ExtraFileView
│   ├── file_ops.rs               # FileOpItem, FileOpPreview, FileOpResult, OrganizeOptions, Ingest*
│   └── settings.rs               # AppSettings, ActivityEntry, ScanProgress
├── commands/
│   ├── mod.rs
│   ├── systems.rs                # get_systems, import_dat_*, load_sample_dat, set_system_folder, delete_system, refresh_*
│   ├── scanning.rs               # scan_system, scan_all_systems, cancel_active_operation, discover_main_rom_folder
│   ├── roms.rs                   # get_system_roms, get_all_missing_roms, get_extras, search_all_roms
│   ├── file_ops.rs               # preview/apply rename, move_*, organize, ingest_dropped_paths
│   └── settings.rs               # get/save_settings, get_dat_catalog, preload_dats, activity_log, reveal_in_explorer, open_data_dir
├── db/
│   ├── mod.rs                    # Database::open, PRAGMA WAL/busy_timeout/user_version migrations
│   ├── systems.rs                # System CRUD, true single-row get_system(id), deduplicate, portable DAT path rewrite
│   ├── roms.rs                   # Filtered ROM queries, search, global hash index, backfill_serials, mark_roms_have
│   ├── extras.rs                 # Extras fetch + chunked cross-system hash lookup
│   ├── scan_cache.rs             # Load, upsert, and prune_stale_scan_cache
│   └── settings.rs               # Transactional settings + activity log
└── services/
    ├── mod.rs
    ├── catalog.rs                # DAT_CATALOG + folder/manufacturer matching
    ├── classify.rs               # Pure ROM & extra classification + effective_game_name
    ├── dat_parser.rs             # XML + ClrMamePro parsers (OnceLock static regexes)
    ├── dat_downloader.rs         # curl.exe wrapper (CREATE_NO_WINDOW, timeouts) + store_local_dat_copy
    ├── folder_discovery.rs       # folder_contains_files, collect_candidate_rom_dirs, alias reconciliation (unlocked)
    ├── one_g1r.rs                # Pure 1G1R selection + summary aggregation helper
    ├── process.rs                # Windows Command helper (CREATE_NO_WINDOW) + safe Explorer reveal
    ├── scanner/
    │   ├── mod.rs                # run_scan orchestrator (progress closure, no Tauri dependency)
    │   ├── filters.rs            # is_ignored_dir, is_candidate_rom_file
    │   ├── hashing.rs            # Loose file CRC/MD5/SHA1, header skip, N64 byte-swap
    │   ├── formats.rs            # ZIP, 7z CLI, CHD v4/v5, NKIT ISO, CISO, GC/Wii disc header
    │   └── matcher.rs            # normalize_title_key, region hints, multi-pass matcher
    └── file_ops/
        ├── mod.rs                # Shared path sanitization, safe cross-volume move, unique_dest_path (Result)
        ├── rename.rs             # Canonical rename preview & apply (disk I/O outside DB lock)
        ├── extras_ops.rs         # Move wrong-system & duplicates preview/apply
        ├── organize.rs           # Collection organizer preview/apply + non-destructive merge
        ├── ingest.rs             # Drop-and-sort ingest + ZIP pack extraction (cancellable, progress closure)
        └── sidecars.rs           # CUE, GDI, M3U sidecar parsers
```

---

## 4. Phased Execution Roadmap & Exact File Checklist

Each phase ends in a green, testable state with zero regressions to existing functionality.

### Phase 1: Tooling & Safety Net
**Goal:** Establish strict static analysis, formatting, and baseline automated tests on both TypeScript and Rust before moving any code.

- **Create:**
  - `eslint.config.js` — Flat ESLint v9 config with `@eslint/js`, `typescript-eslint`, `eslint-plugin-react-hooks`, `eslint-plugin-react-refresh`.
  - `.prettierrc` & `.prettierignore` — Consistent formatting across `src/`.
  - `vitest.config.ts` — Unit test runner for frontend domain logic & hooks.
  - `src/domain/__tests__/formatters.test.ts` — Baseline tests for `formatBytes`, `formatPercent`, `getPercentColorClass`.
  - `scripts/cargo-env.ps1` — Shared PowerShell helper that resolves Cargo + WinLibs MinGW64 (`mingw64\bin`) dynamically (with fallback to `PATH`) so `cargo test`, `cargo clippy`, `run-dev.ps1`, and `build-portable.ps1` work reliably without hardcoded WinGet hashes.
- **Modify:**
  - `package.json` — Add devDependencies (`eslint`, `typescript-eslint`, `eslint-plugin-react-hooks`, `eslint-plugin-react-refresh`, `prettier`, `vitest`, `@testing-library/react`, `jsdom`) and scripts: `lint`, `format:check`, `typecheck`, `test`, `test:rust`.
  - `tsconfig.json` — Add `"noUncheckedIndexedAccess": true`, `"noImplicitReturns": true`, `"verbatimModuleSyntax": true` (and fix any immediate type violations).
  - `src-tauri/Cargo.toml` — Add `thiserror = "2"` (and `tempfile = "3"` under `[dev-dependencies]` so Rust tests stop writing to shared `std::env::temp_dir().join("romulation_sidecar_test")`).
  - `src-tauri/src/dat.rs` — Add baseline unit tests covering XML DAT parsing, ClrMamePro DAT parsing, `nodump` filtering, `.chd` disk normalization, and `extract_region`.
  - `src-tauri/src/db.rs` — Add baseline in-memory SQLite (`Connection::open_in_memory`) unit tests covering schema init, `insert_system`, `replace_system_dat`, `apply_scan_results`, `get_system`, `get_extras` classification, and `get_all_missing_roms`.
- **Verification Gate:** `npm run typecheck`, `npm run lint`, `npm test`, and `scripts/cargo-env.ps1 cargo test --lib` + `cargo clippy --lib -- -D warnings` all pass.

---

### Phase 2: Backend (`src-tauri`) Modularization & Hardening
**Goal:** Decompose the 4 monolithic Rust files into clean `commands/`, `services/`, `db/`, and `models/` layers; fix O(N²) DB/disk lock bugs, mojibake, panics, and Windows process hygiene.

- **Create:**
  - [x] `src-tauri/src/error.rs` — `AppError` enum (`Database`, `Io`, `Zip`, `DatParse`, `NotFound`, `InvalidInput`, `Cancelled`, `ExternalTool`, `Internal`) implementing `thiserror::Error` and `serde::Serialize` as `{ code: string, message: string }`.
  - [x] `src-tauri/src/app_state.rs` — `AppState` with `OperationCoordinator` (distinct `scan_cancel` and `ingest_cancel` `Arc<AtomicBool>` flags + active operation guards so concurrent scan & drop-ingest cannot clobber each other).
  - [x] `src-tauri/src/portable.rs` — Extracted `resolve_portable_root()`, `PortablePaths` (`data_dir`, `dats_dir`, `db_path`, `webview_dir`, `window_state_path`), `resolve_tool_path()`, `format_stored_dat_path()`, `resolve_dat_path()`, `migrate_legacy_app_data()`.
  - [x] `src-tauri/src/window_state.rs` — `WindowState` + `restore_window_state()` + `handle_window_event()`.
  - [x] `src-tauri/src/models/{mod,system,rom,extra,file_ops,settings}.rs` — Split from `models.rs`.
  - [x] `src-tauri/src/db/{mod,systems,roms,extras,scan_cache,settings}.rs` — Split from `db.rs` with key fixes:
    - [x] Add `PRAGMA busy_timeout = 5000;` and `PRAGMA user_version` migration runner.
    - [x] Implement true single-system `get_system(id)` (eliminating O(N²) `get_systems()` calls).
    - [x] Move `folder_contains_files()` OUT of `db` (`db` returns raw DB summaries; `folder_discovery::populate_folder_status()` enriches `folder_has_files` **outside** the `Database` mutex!).
    - [x] Wrap `save_settings` in a transaction and load `get_settings` in a single `SELECT key, value FROM settings`.
    - [x] Add `prune_stale_scan_cache` / `invalidate_scan_cache_paths` for moved/renamed files.
    - [x] Deduplicate 1G1R lookup inside `get_all_missing_roms` (compute once, not twice).
  - [x] `src-tauri/src/services/{mod,catalog,classify,dat_parser,dat_downloader,folder_discovery,one_g1r,process}.rs`:
    - [x] `dat_parser.rs`: Move all 8 ClrMamePro regexes into `OnceLock<Regex>` (zero per-parse recompilation).
    - [x] `dat_downloader.rs`: Wrap `curl.exe` with `CREATE_NO_WINDOW`, `--connect-timeout 15 --max-time 120`, and add `store_local_dat_copy()` so `import_dat_files` and local `refresh_system_dat` copy DATs into `data/dats/` and store portable `"dats/<file>"` paths.
    - [x] `process.rs`: Cross-module `no_window_command()` helper + validated `reveal_in_explorer()` (verifies target path exists and rejects flag-like strings).
    - [x] `folder_discovery.rs`: Move `folder_contains_files`, `collect_candidate_rom_dirs`, and unlocked alias reconciliation here (breaking `db -> scanner` cycle).
  - [x] `src-tauri/src/services/scanner/{mod,filters,hashing,formats,matcher}.rs` — Split from `scanner.rs`; replace `&AppHandle` with generic `on_progress: impl Fn(ScanProgress) + Sync` callback; use `no_window_command()` for `7z.exe`.
  - [x] `src-tauri/src/services/file_ops/{mod,rename,extras_ops,organize,ingest,sidecars}.rs` — Split from `file_ops.rs`; **fix all 10 UTF-8 mojibake strings**, normalize line endings to LF, remove `"Romulation"` leftovers, perform disk moves/renames **outside** `Mutex<Database>`, check `cancel_flag` inside ingest extraction & sorting loops, make `unique_dest_path` return `Result<PathBuf, AppError>`, and accept progress closure instead of `&AppHandle`.
  - [x] `src-tauri/src/commands/{mod,systems,scanning,roms,file_ops,settings}.rs` — Thin async Tauri command handlers that delegate all DB & filesystem work to `spawn_blocking` and return `Result<T, AppError>` (plus `write_export_file`).
- **Modify:**
  - [x] `src-tauri/src/lib.rs` — Slim down to ~120 lines (bootstrap, portable `WEBVIEW2_USER_DATA_FOLDER`, `setup` returning `Result` without `.expect()` on DB open, `invoke_handler!`).
  - [x] `src-tauri/tauri.conf.json` — Configure strict CSP (`"default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; font-src 'self' data:"`) instead of `null`.
  - [x] `src-tauri/capabilities/default.json` — Clean up redundant/unused dialog permissions.
- **Delete (after moving & verifying tests):**
  - [x] `src-tauri/src/models.rs`
  - [x] `src-tauri/src/db.rs`
  - [x] `src-tauri/src/scanner.rs`
  - [x] `src-tauri/src/file_ops.rs`
  - [x] `src-tauri/src/dat.rs`
  - [x] `src-tauri/src/catalog.rs`
  - [x] `src-tauri/src/classify.rs`
  - [x] `src-tauri/src/one_g1r.rs`
- **Verification Gate:** All Rust unit tests (including new headless `scanner::run_scan`, `file_ops::rename/ingest`, `dat_parser`, `db` tests) pass; `cargo clippy --all-targets -- -D warnings` passes with 0 warnings; all 33 Tauri command names & camelCase payloads remain backward-compatible.

---

### Phase 3: Typed IPC Bridge & Frontend Data/Domain Layer
**Goal:** Centralize every Tauri API boundary (`invoke`, `listen`, `window`, `dialog`), add structured `AppError` handling, and extract all duplicated frontend domain logic into tested pure modules.

- **Create:**
  - [x] `src/types/{index,domain,ipc,navigation}.ts` — Split `src/types.ts`, add strict union types (`RomStatus`, `RomClassification`, `ExtraClassification`, `ScanPhase`, `ActivityKind`, `AppErrorCode`, `AppError`) and `NavTab`.
  - [x] `src/api/tauri.ts` — Typed `tauriApi` wrapper around all 34 commands (`write_export_file` + existing 33) + `parseAppError(err): AppError` helper + typed event subscribers (`onScanProgress`, `onIngestProgress`, `onStartupSyncComplete`) that safely no-op outside Tauri.
  - [x] `src/api/dialogs.ts` — Extracted `@tauri-apps/plugin-dialog` pickers (`pickDatFiles`, `pickDatPackZip`, `pickSingleDatFile`, `pickFolder`, `pickSaveExportPath`).
  - [x] `src/api/window.ts` — Extracted `@tauri-apps/api/window` helpers (`showWindow`, `minimizeWindow`, `toggleMaximizeWindow`, `closeWindow`, `isWindowMaximized`, `onWindowResized`, `onWindowDragDrop`).
  - [x] `src/domain/systems.ts` — Single source of truth for `splitSystemName`, `filterVisibleSystems`, `groupByManufacturer`, `sortSystems`, `computeCollectionStats`.
  - [x] `src/domain/extras.ts` — Single source of truth for `EXTRA_CATEGORIES`, `countExtrasByClassification`, `filterExtras`.
  - [x] `src/domain/formatters.ts` — `formatBytes`, `formatPercent`, `getPercentColorClass`, `formatTailPath`, `formatEpoch`.
  - [x] `src/domain/exporters.ts` — `buildSystemMissingExport`, `buildAllMissingExport`, `downloadTextFile`, `saveTextExport`.
  - [x] `src/domain/__tests__/{systems,extras,exporters}.test.ts` (plus `src/api/__tests__/tauri.test.ts` and `src/domain/__tests__/formatters.test.ts`) — Unit tests for all pure domain logic and IPC error parsing.
  - [x] `src/hooks/{useDebouncedValue,useLocalStorageState,useSidebarResize,useGlobalShortcuts}.ts`.
- **Modify:**
  - [x] `src/hooks/useVirtualRows.ts` — Accept optional `resetKey` parameter and reset `scrollTop` & `scrollRef.current.scrollTop = 0` whenever `resetKey` changes.
  - [x] `src/api.ts` — Temporarily re-export from `src/api/*` and `src/domain/formatters.ts` during Phase 3, then delete in Phase 4 once all component imports migrate.
  - [x] `src/types.ts` — Temporarily re-export from `src/types/index.ts`, then delete in Phase 4.
- **Verification Gate:** `npm run typecheck`, `npm run lint`, and `npm test` pass with full coverage on `src/domain/*` and `parseAppError`.

---

### Phase 4: Frontend (`src/`) Component & State Refactor
**Goal:** Break down `App.tsx`, `SystemDetail.tsx`, `Sidebar.tsx`, `SettingsView.tsx`, and `Overview.tsx` into focused modules; eliminate prop drilling, StrictMode bugs, un-debounced searches, and unhandled rejections.

- **Create:**
  - [x] `src/state/{context.ts,AppContext.tsx}` — Context provider for `systems`, `systemsLoading`, `showEmptyFolders`, `oneG1rEnabled`, `refreshKey`, `activeTab`, `error`, and toast dispatch.
  - [x] `src/state/useCollectionActions.ts` — Clean async handlers for import, scan, refresh, delete, discover, and settings toggles (fixing the StrictMode `setState`-updater IPC bug in `handleToggleShowEmpty`, and showing an info toast rather than a red error banner when `AppError.code === "CANCELLED"`).
  - [x] `src/state/useFileOpModal.ts` — Encapsulates `FileOpModal` state and `try/catch`-wrapped confirm execution.
  - [x] `src/state/useDropIngest.ts` — Encapsulates `onWindowDragDrop` + `onIngestProgress` + ingest result state.
  - [x] `src/state/useToasts.ts` — Toast queue with proper timeout cleanup on unmount.
  - [x] `src/components/common/Badges.tsx` — Shared `StatusBadge`, `ClassificationBadge`, `FilterPill`.
  - [x] `src/components/overview/{OverviewHero,SystemCard}.tsx` — Extracted from `Overview.tsx`.
  - [x] `src/components/system-detail/{SystemHeader,RomTable}.tsx` — Extracted from `SystemDetail.tsx`.
  - [x] `src/components/settings/{DatManagementSection,OrganizerSection,GeneralPathsSection,IntegrationsSection}.tsx` — Extracted from `SettingsView.tsx` (fixes clobbered form edits on toggle changes).
- **Modify / Move:**
  - [x] `src/App.tsx` — Reduce from 885 LOC to ~135 LOC shell; stop eagerly calling `getExtras()` on every `refreshKey` when Extras view isn't mounted (instead fetch on demand when opening/expanding Extras or when active).
  - [x] Move & refactor `Titlebar.tsx`, `Sidebar.tsx` -> `src/components/layout/` (`Titlebar` uses `src/api/window.ts`; `Sidebar` memoizes `manufacturerGroups` & uses `useSidebarResize`).
  - [x] Move & refactor `Overview.tsx` -> `src/components/overview/Overview.tsx`.
  - [x] Move & refactor `SystemDetail.tsx` -> `src/components/system-detail/SystemDetail.tsx` (add 200ms debounced search, `.catch()` + inline error banner, safe clipboard/reveal helpers, virtualizer `resetKey`, accept optional `initialSearch` from QuickJump).
  - [x] Move & refactor `MissingTracker.tsx` -> `src/components/missing/MissingTracker.tsx` (add 200ms debounced search, `.catch()` + error banner, virtualizer `resetKey`).
  - [x] Move & refactor `ExtrasView.tsx` -> `src/components/extras/ExtrasView.tsx` (memoized counts/filtering, safe reveal error handling).
  - [x] Move & refactor `SettingsView.tsx` -> `src/components/settings/SettingsView.tsx` (dirty-state-safe settings form, `.catch()` error handling).
  - [x] Move `ConfirmModal.tsx`, `ContextMenu.tsx`, `ErrorBoundary.tsx`, `ToastContainer.tsx` -> `src/components/common/`.
  - [x] Move & harden `ActivityModal.tsx`, `DropIngestOverlay.tsx`, `FileOpModal.tsx`, `PreloadModal.tsx`, `QuickJumpModal.tsx` -> `src/components/modals/` (add loading/error states and `try/catch`; QuickJump ROM selection passes `initialSearch` into `SystemDetail`).
  - [x] Re-enable `react-hooks/set-state-in-effect` and `react-hooks/refs` in `eslint.config.js`.
- **Delete:**
  - [x] `src/api.ts` (replaced by `src/api/*` + `src/domain/formatters.ts`)
  - [x] `src/types.ts` (replaced by `src/types/*`)
  - [x] Old flat component paths in `src/components/*.tsx` after moving to subfolders.
- **Verification Gate:** `npm run typecheck`, `npm run lint`, `npm run format:check`, `npm test`, and `npm run build` all pass; zero `@tauri-apps/*` imports exist outside `src/api/`.

---

### Phase 5: Verification & Portable Build Hardening
**Goal:** Harden the portable Windows build scripts and perform end-to-end verification of dev mode and portable release packaging.

- **Modify:**
  - `build-portable.ps1` — Source `scripts/cargo-env.ps1`, explicitly check `$LASTEXITCODE -ne 0` after `npx tauri build --no-bundle`, fall back to `$PSScriptRoot\WebView2Loader.dll` if not found in `target\release\`, **assert** `WebView2Loader.dll` and required MinGW runtime DLLs exist in `$OutDir`, and print a manifest of packaged files.
  - `run-dev.ps1` — Source `scripts/cargo-env.ps1` for consistent MinGW64 + Cargo PATH discovery.
- **Verification Checklist:**
  1. `npm run typecheck` — 0 TypeScript errors under strict flags.
  2. `npm run lint && npm run format:check` — 0 ESLint/Prettier violations.
  3. `npm test` — All Vitest domain & hook tests pass.
  4. `cargo clippy --all-targets -- -D warnings` (via `scripts/cargo-env.ps1`) — 0 Rust warnings.
  5. `cargo test --lib` (via `scripts/cargo-env.ps1`) — All Rust unit tests pass.
  6. `npm run build` — Vite production bundle succeeds cleanly.
  7. `.\build-portable.ps1` — Produces `release\WhenInRom\wheninrom.exe` alongside `WebView2Loader.dll` and MinGW runtime DLLs.
  8. Smoke-test portable launch from `release\WhenInRom\wheninrom.exe` (confirm `release\WhenInRom\data\wheninrom.db`, `data\dats\`, `data\webview\`, and `data\window-state.json` initialize cleanly, CSP causes zero console errors, and existing `e:\Projects\WhenInRom\data\wheninrom.db` opens cleanly in `run-dev.ps1`).

---

## 5. Breaking Changes, Trade-Offs & Decisions to Confirm Before Starting

Please confirm your preferences on the following items before we begin Phase 1:

1. **Structured IPC Errors (`AppError { code, message }` vs. `String`)**
   - *Proposal:* Change Tauri command `Err` payloads from plain `String` to `{ code: AppErrorCode, message: string }` so the frontend can gracefully handle `CANCELLED` (info toast instead of red error banner), `NOT_FOUND`, `IO_ERROR`, etc.
   - *Trade-off:* Internal IPC wire-format change between Rust and TypeScript (both updated together in Phases 2–3; no external API consumers affected).

2. **DAT Downloader (`curl.exe` vs. Rust HTTP Crate)**
   - *Proposal:* Keep Windows' built-in `curl.exe` wrapped in `services/dat_downloader.rs` with `CREATE_NO_WINDOW` and explicit `--connect-timeout 15 --max-time 120` flags, rather than adding `reqwest` or `ureq`.
   - *Trade-off:* Preserves fast compile times, small portable `.exe` size, and avoids TLS/MinGW linking issues on `x86_64-pc-windows-gnu`, at the cost of remaining Windows-centric for built-in downloads.

3. **Portable DAT Copying on Manual Import (`import_dat_files` & `replace_system_dat`)**
   - *Proposal:* Copy manually imported `.dat`/`.xml` files into `data/dats/` and store `"dats/<filename>"` in SQLite (matching `import_dat_pack` and `preload_dats`).
   - *Trade-off:* Slightly duplicates imported DAT files inside `data/dats/`, but guarantees portable builds never lose DAT references when moved to another drive or machine.

4. **Strict Content Security Policy (`tauri.conf.json`)**
   - *Proposal:* Replace `"csp": null` with `"default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; font-src 'self' data:"`.
   - *Trade-off:* Much stronger desktop security posture; requires smoke-testing in WebView2 (Phase 5) to confirm Tailwind v4 + inline dark background in `index.html` render without CSP warnings.

5. **Missing-List Exports (Browser Blob Download vs. Native Tauri Save Dialog)**
   - *Proposal:* Keep Blob download in Phase 4 (or optionally switch to `@tauri-apps/plugin-dialog` `save()` + a small Rust `write_export_file` command). Let me know if you prefer native "Save As..." dialogs instead of silent WebView2 downloads.

6. **Root `WebView2Loader.dll` File**
   - *Note:* `e:\Projects\WhenInRom\WebView2Loader.dll` is currently untracked/present at the repository root. In Phase 5, `build-portable.ps1` can keep it as a fallback source if `target\release\` doesn't emit one, or we can leave it untouched. Please confirm whether you want to keep it at the repo root.
