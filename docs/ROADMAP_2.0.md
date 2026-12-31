# WhenInRom 2.0 — Commercial Modernization & Architecture Plan

## 1. Executive Summary & Build vs. Evolve Verdict

**Verdict: Evolve in-place — do not start over from scratch.**

After auditing the codebase across `src/` and `src-tauri/`, WhenInRom already uses the ideal stack for a commercial-grade desktop ROM collection manager: **Tauri v2 + Rust + bundled SQLite (WAL) + React 19 + TypeScript + Tailwind CSS v4**. Starting over would throw away months of working, tested engineering.

### What Stays (Strong Foundation)
- **Strict IPC Boundary:** All `@tauri-apps/*` imports isolated to [src/api/tauri.ts](file:///e:/Projects/WhenInRom/src/api/tauri.ts), [dialogs.ts](file:///e:/Projects/WhenInRom/src/api/dialogs.ts), and [window.ts](file:///e:/Projects/WhenInRom/src/api/window.ts).
- **Zero-Panic Error Model:** Typed `AppError` / `AppResult` serializing as `{ code, message }` across Rust commands.
- **Parallel Hashing Core:** Rayon-parallel scanner with `mtime`/size `scan_cache` ([src-tauri/src/services/scanner/mod.rs](file:///e:/Projects/WhenInRom/src-tauri/src/services/scanner/mod.rs)).
- **Format-Aware Hashing:** Headerless cartridge hashing and N64 byte-swap normalization (`.z64`/`.v64`/`.n64`) in [src-tauri/src/services/scanner/hashing.rs](file:///e:/Projects/WhenInRom/src-tauri/src/services/scanner/hashing.rs).
- **Portable Layout:** Self-contained `data/` directory and portable `"dats/<filename>"` path resolution in [src-tauri/src/portable.rs](file:///e:/Projects/WhenInRom/src-tauri/src/portable.rs).
- **Dry-Run Safety Culture:** Existing preview-before-apply workflow for rename/move/organize operations and automated unit tests on both sides.

### What Gets Upgraded / Replaced
- Flat `dat_roms` table that treats multi-track disc games as separate items.
- On-the-fly 1G1R recalculation over the full database on every query/search.
- Unindexed `LIKE '%...%'` search instead of SQLite FTS5.
- Single `Arc<Mutex<Database>>` serializing reads behind writes.
- Sequential `curl.exe` DAT downloads instead of native async HTTP with `ETag` caching.
- Unused `chdman` configuration and stubbed RetroAchievements Settings UI.
- Irreversible file operations (no undo journal or Recycle Bin support).
- Generic dark-zinc UI with identical `<Gamepad2 />` card placeholders, overloaded 40px titlebar, and manual "Load 500 more" table pagination.

---

## 2. Locked Product & Design Decisions

| Area | Decision |
| :--- | :--- |
| **Product Identity** | **Phased Hybrid** — Rock-solid Modern ROM Vault in Phase 1 (with lightweight boxart, RetroAchievements badges, and Native PC Port discovery), built on an extensible `games` schema so full metadata, playlists, and unified Emulator + Native Port launching layer on cleanly in Phase 2. |
| **Preservation & Formats** | Official **Logiqx Parent-Clone DATs** (`cloneof`) + Retool-grade 1G1R; **multi-track BIN/CUE/GDI** grouped as 1 game; real `chdman` + native **RVZ** & **CSO/ZSO** inspection; built-in **CHD / RVZ / TorrentZip** conversion jobs. |
| **Companion Tools** | **Native Rust first** (`reqwest`, pure-Rust `.zip`/`.7z`/`.chd`/`.rvz`/`.cso` readers) + **1-click In-App Tool Manager** downloading checksum-verified `chdman` & `dolphin-tool` into `data/tools/` (with custom path override). |
| **Visual Direction** | **Blended Studio + Showcase** — Crisp Linear-style dark/light/high-contrast chrome, sortable multi-select audit table, slide-over Game Inspector, and dedicated Job Queue drawer paired with per-system vector silhouettes, subtle brand accents, and a flagship Cover Grid mode. |
| **Artwork & RetroAchievements** | **Phase 1:** Optional on-demand **Libretro-Thumbnails** boxart cache (`data/media/`) + real **RetroAchievements** hash matching & badges (completing the existing Settings stub). **Phase 2:** Rich ScreenScraper/IGDB metadata, screenshots, and play tracking. |
| **Decomp / Recomp Integration** | **Collection-First Integration with the Big Three** — Instead of building installers or updaters, integrate via a pluggable `NativePortProvider` trait with **RecompLauncher** (`recomplauncher.json`), **Quiver** (`QuiverLauncher/quiver-launcher`), and **DecompBuddy** (`TanookiStudios/decomp-buddy`), plus a lightweight refreshable fallback JSON catalog. |
| **File Safety & Automation** | SQLite **Transactional Undo / Rollback Journal**, **Safe Delete to OS Recycle Bin** (`trash` crate), and optional **Watched "Inbox" Folder** auto-sort (`notify-debouncer-mini`). |
| **Platform & Distribution** | **Portable Windows primary** (`.zip` + optional NSIS installer/updater-ready), with OS-abstracted `platform.rs` so Linux/Steam Deck & macOS builds can be enabled cleanly in Phase 2. |

---

## 3. Target System Architecture

```mermaid
flowchart LR
    UI["React 19 UI (Studio Chrome, Cover Grid, Inspector, Job Queue)"]
    IPC["Typed Tauri IPC and Event Bus (src/api/*)"]
    Jobs["Unified JobManager (Scans, Ingests, Converts, DATs, Media, Ports)"]
    DB["SQLite WAL Pool (1 Writer, N Readers, FTS5, Materialized 1G1R)"]
    Core["Headless Rust Services (Parser, Scanner, 1G1R, Converter, RA, Media, ToolMgr, Ports)"]
    OS["Platform Layer (Trash, Reveal, Notify Watcher, Process)"]

    UI <--> IPC
    IPC <--> Jobs
    Jobs --> Core
    Core <--> DB
    Core --> OS
```

### Design Invariants Preserved
- `commands/` remains thin (extract state, delegate to `spawn_blocking`, emit job events, return `AppResult<T>`).
- `services/` stays headless and unit-testable (never depends on `AppHandle`).
- `db/` owns SQLite transactions, prepared statements, and `PRAGMA user_version` migrations (no filesystem walks inside `db/`).
- No `.unwrap()` or `.expect()` in production Rust paths.
- Never hold write locks across filesystem walks, hashing, archive extraction, file moves, or network I/O.

---

## 4. Schema v3 Data Model Overview

Before migrating from v2 to v3, [src-tauri/src/db/mod.rs](file:///e:/Projects/WhenInRom/src-tauri/src/db/mod.rs) will automatically copy `data/wheninrom.db` to `data/wheninrom.db.v2.bak` and run the entire migration inside a single SQLite transaction.

### Core Collection Tables (Phase 1)
- **`systems`** *(extended)*: adds `dat_etag`, `dat_last_checked`, `media_slug`, `ra_console_id`.
- **`games`**: `id`, `system_id`, `name`, `description`, `clone_of`, `parent_game_id`, `region`, `languages`, `revision_score`, `disc_number`, `classification` (materialized, indexed), `is_1g1r` (materialized boolean, indexed), `status` (`have` | `partial` | `missing` | `bad_hash`), `total_size`, `matched_size`, `ra_game_id`, `ra_achievement_count`, `boxart_status` (`pending` | `cached` | `missing`).
- **`roms`** *(child of `games`)*: `id`, `game_id`, `system_id`, `rom_name`, `size`, `crc`, `md5`, `sha1`, `serial`, `status`, `matched_file_path`, `matched_file_size`, `matched_crc`, `matched_md5`, `verified_format` (`loose` | `zip` | `7z` | `chd` | `rvz` | `cso`).
- **`games_fts` (FTS5 Virtual Table)**: Trigger-synced index over `games.name`, `roms.rom_name`, `roms.crc`, and `roms.serial` for sub-10ms search across 200k+ ROMs.

### Safety & Undo Tables (Phase 1)
- **`file_op_batches`**: `id`, `timestamp`, `action` (`rename` | `move_wrong_system` | `move_duplicates` | `organize` | `ingest` | `convert` | `trash`), `summary`, `status` (`applied` | `undone` | `partial_undo`).
- **`file_op_entries`**: `id`, `batch_id`, `rom_id`, `op_type`, `source_path`, `target_path`, `status`, `error`.

### Native Port Integration Tables (Phase 1 — Big Three)
- **`native_port_sources`**: `id`, `provider` (`recomplauncher` | `quiver` | `decompbuddy` | `custom_json`), `enabled`, `local_path`, `catalog_url`, `etag`, `last_synced`.
- **`native_ports`**: `id`, `project_name`, `kind` (`recomp` | `decomp` | `source_port`), `system_catalog_id`, `normalized_title_key`, `homepage_url`, `source_providers_json`, `installed_via`, `local_launch_path`.
- **`native_port_hashes`**: `id`, `port_id`, `sha1`, `md5`, `crc`, `n64_id`, `disc_serial`, `requirement_label` (e.g., `"USA (Rev 0)"`).
- **`game_native_ports`**: Materialized match table linking `games.id` ↔ `native_ports.id` with status:
  1. `installed_ready` — Installed in RecompLauncher / Quiver / DecompBuddy.
  2. `rom_verified_ready` — Exact required ROM hash/revision verified on disk.
  3. `wrong_revision` — Game owned, port exists, shows exact required revision/hash.
  4. `rom_missing` — Port exists for a game on the Missing / What I Need list.

### Phase 2 Extension Tables (Created Lightweight / Empty in v3)
- **`game_metadata`**: `game_id`, `release_year`, `genre`, `developer`, `publisher`, `overview`, `players`, `rating`.
- **`collections` & `collection_games`**: Favorites, custom playlists, and saved smart views.
- **`emulator_profiles`**: Per-system emulator path, core, argument template, and play-time metadata.

---

## 5. Detailed Phase 1 Milestones (M1 – M7)

### Milestone 1 — Data Engine v3, WAL Concurrency & Instant Search
**Goal:** Eliminate database scalability bottlenecks and establish the `games -> roms` schema needed for both Phase 1 and Phase 2.
- Implement v2 → v3 migration with auto-backup (`wheninrom.db.v2.bak`) in [src-tauri/src/db/mod.rs](file:///e:/Projects/WhenInRom/src-tauri/src/db/mod.rs).
- Create `DbPool` (1 serialized writer `Mutex<Connection>` + N read-only WAL connections) replacing single `Mutex<Database>` in [src-tauri/src/app_state.rs](file:///e:/Projects/WhenInRom/src-tauri/src/app_state.rs) so browsing/searching never stalls during scans or conversions.
- Replace per-query 1G1R recalculations in [src-tauri/src/db/systems.rs](file:///e:/Projects/WhenInRom/src-tauri/src/db/systems.rs) and [src-tauri/src/db/roms.rs](file:///e:/Projects/WhenInRom/src-tauri/src/db/roms.rs) with materialized `games.is_1g1r` batch updates triggered only on DAT import, scan completion, or 1G1R setting change.
- Wire `games_fts` FTS5 search with dynamic `ORDER BY`, `OFFSET`/`LIMIT` or keyset pagination, and zero full-table scans.
- Extend [src-tauri/src/services/dat_parser.rs](file:///e:/Projects/WhenInRom/src-tauri/src/services/dat_parser.rs) to parse Logiqx XML `<game cloneof="..." romof="...">`, `<category>`, `<release>`, language tags, and group multiple `<rom>`/`<disk>` children into `ParsedGame`.
- Upgrade [src-tauri/src/services/one_g1r.rs](file:///e:/Projects/WhenInRom/src-tauri/src/services/one_g1r.rs) to use authoritative `cloneof` parent-clone graphs when present and fall back to title/language/region/revision ranking (Retool-style) otherwise.

### Milestone 2 — Native Networking, Unified Job Manager & In-App Tool Manager
**Goal:** Replace external `curl.exe` calls and rigid active flags with commercial-grade async job orchestration and frictionless companion tools.
- Replace `curl.exe` in [src-tauri/src/services/dat_downloader.rs](file:///e:/Projects/WhenInRom/src-tauri/src/services/dat_downloader.rs) with `reqwest` (`rustls`), adding bounded concurrency (4 parallel), `ETag`/`If-Modified-Since` caching, retries with backoff, and per-byte progress.
- Expand [src-tauri/src/services/catalog.rs](file:///e:/Projects/WhenInRom/src-tauri/src/services/catalog.rs) with multi-source DAT definitions (~55 curated systems, official packs + Libretro-DB fallback).
- Replace `OperationCoordinator` in [src-tauri/src/app_state.rs](file:///e:/Projects/WhenInRom/src-tauri/src/app_state.rs) with a unified `JobManager` (`src-tauri/src/services/jobs.rs`) supporting `Scan`, `DatRefresh`, `DropIngest`, `Convert`, `MediaFetch`, `RaSync`, and `PortSync` with structured `job-updated` events and per-job cancellation.
- Add `src-tauri/src/services/tool_manager.rs` for 1-click SHA-256-verified downloads of `chdman` and `dolphin-tool` into `data/tools/` (with custom path override and version detection).
- Add pure-Rust `.7z` header inspection (`sevenz-rust2`) so `.7z` scanning works with zero external binaries; keep `7z.exe` only as fallback for `.rar` / solid extraction.
- Add OS abstraction layer `src-tauri/src/services/platform.rs` (reveal in file manager, Recycle Bin via `trash`, executable naming) so Windows remains primary while keeping the core cross-platform ready.

### Milestone 3 — Deep Disc/Archive Verification & Built-In Conversion Engine
**Goal:** Make disc-based systems (PS1, PS2, Saturn, Dreamcast, Sega CD, GameCube, Wii, PSP) as accurate and effortless as cartridge systems.
- Extend [src-tauri/src/services/scanner/formats.rs](file:///e:/Projects/WhenInRom/src-tauri/src/services/scanner/formats.rs):
  - Group multi-track **BIN/CUE & GDI** tracks under their parent `game_id` (`Have`, `Partial 18/20`, `Bad Hash`, `Missing`).
  - Keep fast CHD v4/v5 header SHA1 parsing and add deep `chdman info` / `chdman verify` matching for Redump multi-track discs.
  - Add native **RVZ / WIA** header parsing (game ID, disc number, revision) + optional `dolphin-tool verify` cached in `scan_cache`.
  - Add pure-Rust streaming **CSO / ZSO** decompression (zlib/lz4) to compute exact Redump ISO hashes without extracting multi-GB temp files.
- Build `src-tauri/src/services/converter/`:
  - **BIN/CUE/GDI/ISO -> CHD** (`chdman createcd` / `createdvd`).
  - **ISO/WBFS/GCM -> RVZ** (`dolphin-tool convert`, Zstd default).
  - **TorrentZip / Clean ZIP Repack** (pure Rust deterministic ZIP repacking with canonical inner filename and zero junk entries).
  - All conversions require dry-run preview, pre-flight disk-space check, `.tmp` output staging, post-conversion hash verification, and optional safe-trash of sources only after verification succeeds.

### Milestone 4 — File Safety, Transactional Undo & Watched Inbox
**Goal:** Commercial-grade safety guarantees for all mutating file operations.
- Implement `src-tauri/src/services/file_ops/journal.rs` recording `file_op_batches` and `file_op_entries` for every `Rename`, `Move Wrong System`, `Move Duplicates`, `Organize`, and `Drop Ingest` batch.
- Expose **1-Click Undo** in the Job Queue / Activity drawer and toast banner: reverses operations in reverse order, checks destination conflicts before moving, restores paths, and updates SQLite atomically.
- Wire up the `trash` crate for **Safe Delete to OS Recycle Bin** on duplicates, bad dumps, and unmatched extras (single or multi-select; never permanent `fs::remove_file`).
- Add optional **Watched "Inbox" Folder** (`src-tauri/src/services/inbox_watcher.rs`) using `notify-debouncer-mini` (2s debounce) supporting **Notify & Review** (default) or **Auto-Sort Verified** (moves hash-verified ROMs + sidecars and logs an undoable batch).

### Milestone 5 — Commercial UI Overhaul (Blended Studio + Collector Showcase)
**Goal:** Elevate visual craft, hierarchy, and speed from prototype to flagship commercial software.
- **Design System & Themes** ([src/index.css](file:///e:/Projects/WhenInRom/src/index.css)): Semantic CSS tokens for **Dark (Obsidian Studio)**, **Light (Paper Studio)**, and **High-Contrast** themes, **Comfortable / Compact** density toggle, crisp `Inter` + `JetBrains Mono` / tabular numerals.
- **Per-System Visual Identity** (`src/domain/systemVisuals.ts`): Custom monochrome/duotone vector console silhouettes and restrained manufacturer/console accents replacing the identical `<Gamepad2 />` placeholder in [SystemCard.tsx](file:///e:/Projects/WhenInRom/src/components/overview/SystemCard.tsx).
- **De-cluttered Shell:**
  - Clean [Titlebar.tsx](file:///e:/Projects/WhenInRom/src/components/layout/Titlebar.tsx) — brand, centered `Ctrl+K` Command Palette trigger, window controls only.
  - Bottom **Status Bar + Job Queue Drawer** — compact status pill showing active job progress and collection summary; clicking opens the slide-over Job Queue & Activity drawer with cancel controls and **Undo** actions.
  - Refined 2-level [Sidebar.tsx](file:///e:/Projects/WhenInRom/src/components/layout/Sidebar.tsx) — Manufacturer -> System with mini console icons and completion indicator; move region subcategories into fast filter chips inside `SystemDetail`.
- **Redesigned Overview** ([Overview.tsx](file:///e:/Projects/WhenInRom/src/components/overview/Overview.tsx)): Clean 2-row hero with completion ring, segmented Verified / Bad Hash / Missing bar, total disk size, primary actions (`Scan All`, `Drop / Ingest`, `1G1R` pill), and upgraded `SystemCard` grid showing game counts and storage used.
- **Flagship `SystemDetail` Browser:**
  - **Audit Table Mode:** Sortable column headers (Name, Region, Status, Format, Size, RA, PC Port), multi-select checkboxes with floating batch action bar (*Rename*, *Convert*, *Move to Recycle Bin*, *Export*), and **seamless infinite virtualization** (removing manual "Load 500 more" buttons).
  - **Cover Grid Mode:** Responsive card grid showing cached Libretro-Thumbnails boxart (with clean console-styled typographic placeholders when uncached), status badge, format pill, RA badge, and `PC Port` badge.
  - **Slide-Over `GameInspector` Drawer** (`src/components/system-detail/GameInspector.tsx`): Shows boxart, full DAT title & parent/clone family switcher, every track/ROM with copyable CRC32/MD5/SHA1, matched file path & format, RetroAchievements badge/link, **Native PC Ports panel** (deduplicated across RecompLauncher/Quiver/DecompBuddy with hash check & handoff), and quick actions (*Reveal*, *Verify*, *Convert*, *Rename*, *Trash*).
- **Accessibility & Onboarding:** Shared accessible `Modal` / `Drawer` primitives (`Escape`, focus trap, `aria-modal`) and updated [OnboardingWizard.tsx](file:///e:/Projects/WhenInRom/src/components/onboarding/OnboardingWizard.tsx) with step indicators and optional 1-click tool setup.

### Milestone 6 — Media, RetroAchievements & Big Three Native Port Connectors
**Goal:** Bring Cover Grid, RetroAchievements, and collection-first decomp/recomp discovery to life.
- **Automatic & ETag-Cached DAT Updates:** Wire `download_dat_async` (`ETag` / `304 Not Modified`, 4-way bounded concurrency, persisting `dat_etag` & `dat_last_checked`) into `refresh_system_dat`, `refresh_all_dats`, and `preload_dats`, plus an opt-in **Check for DAT Updates** setting (`Manual only` / `Weekly` / `On startup`) that checks upstream DATs cheaply and notifies or refreshes changed systems.
- **Libretro-Thumbnails Boxart Cache** (`src-tauri/src/services/media.rs`):
  - Opt-in auto-fetch toggle + manual per-system "Fetch Missing Covers" job.
  - Sanitizes No-Intro/Redump names (`&*/:<>?\|`), caches thumbnails in `data/media/<system_slug>/<hash>.png` served via Tauri's `asset://` protocol (scoped CSP in [src-tauri/tauri.conf.json](file:///e:/Projects/WhenInRom/src-tauri/tauri.conf.json)), and tracks `boxart_status` to avoid retrying misses.
- **Real RetroAchievements Integration** (`src-tauri/src/services/retroachievements.rs`):
  - Completes [IntegrationsSection.tsx](file:///e:/Projects/WhenInRom/src/components/settings/IntegrationsSection.tsx) with connection test, `API_GetGameList` (`h=1`) hash sync, and RA-compatible MD5 matching.
  - Populates `games.ra_game_id` & `ra_achievement_count`, adds RA filter pills/badges, and highlights *"Has verified ROM, wrong revision for RetroAchievements"*.
- **Collection-First Big Three Native Port Connectors** (`src-tauri/src/services/ports/`):
  - Define pluggable `NativePortProvider` trait so each upstream launcher stays isolated and resilient to schema changes:
    - `providers/recomplauncher.rs` — reads local RecompLauncher install/manifests (`recomplauncher.json`, `check.ids`, `check.n64_id`, hashes) + optional catalog sync (`elripalda/RecompLauncher`).
    - `providers/quiver.rs` — reads Quiver JSON release feeds & local library directory (`QuiverLauncher/quiver-launcher`).
    - `providers/decompbuddy.rs` — reads DecompBuddy catalog/install plans (`plans.json`, `sources.json`) & local install directory (`TanookiStudios/decomp-buddy`).
    - `providers/fallback_catalog.rs` — lightweight refreshable JSON index so users with zero launchers installed still get discovery badges.
  - Deduplicates overlapping projects across providers and materializes 4-state badges (`installed_ready`, `rom_verified_ready`, `wrong_revision`, `rom_missing`) into `game_native_ports`.
  - Adds **Settings -> Integrations** UI to connect/auto-detect each launcher, plus **"Has PC Port"** filter pill, **"Copy Verified ROM Path"**, and **"Open in [Launcher]"** handoff inside `GameInspector`.

### Milestone 7 — Commercial Packaging, Diagnostics & Quality Engineering
**Goal:** Ship reliably like a commercial product with automated verification.
- Keep [scripts/build-portable.ps1](file:///e:/Projects/WhenInRom/scripts/build-portable.ps1) producing clean portable `release/WhenInRom/` builds (updating for any new resources/CSP rules).
- Add optional **Windows NSIS installer** config in [src-tauri/tauri.conf.json](file:///e:/Projects/WhenInRom/src-tauri/tauri.conf.json) + opt-in `tauri-plugin-updater` scaffolding (disabled in offline portable mode unless enabled).
- Replace scattered `eprintln!` calls with `tracing` + rolling log file in `data/logs/wheninrom.log` and a "Copy Diagnostics / Export Log" button in Settings.
- Expand test coverage:
  - Rust: v2 → v3 migration test with realistic fixture, Parent-Clone 1G1R, multi-track BIN/CUE grouping, CSO/RVZ parsing, undo journal rollback + conflict handling, and `NativePortProvider` matching tests.
  - React: `@testing-library/react` component tests for `SystemDetail`, `GameInspector`, `JobQueueDrawer`, and `OnboardingWizard`.
- Add `.github/workflows/ci.yml` running `npm run check` and release packaging.

---

## 6. Phase 2 Roadmap (Enabled Without Breaking Rewrites)

Because Milestone 1 introduces `games`, `game_metadata`, `collections`, `emulator_profiles`, and `native_ports`, Phase 2 layers cleanly on top:
1. **Rich Metadata Scraper:** ScreenScraper & IGDB providers populating `game_metadata` (release year, genre, developer, publisher, overview, players, rating) and screenshots.
2. **Collections, Favorites & Smart Filters:** Favorites, custom playlists, "Completed", "Play Next", and saved query views.
3. **Unified Launching (Emulators + Native PC Ports):** Configure RetroArch cores or standalone emulators (Dolphin, PCSX2, DuckStation, Ares) per system and launch **either Emulator or Native PC Port** from the same `GameInspector` / Cover Grid card with automatic play-time tracking.
4. **Cross-Platform Releases:** Enable Linux (AppImage / Steam Deck Desktop Mode) and macOS builds using Milestone 2's `platform.rs` layer.

---

## 7. Key Technical Risks, Invariants & Verification Workflow

### Risks & Mitigations
- **Schema v2 → v3 Migration Safety:** Always back up `data/wheninrom.db` to `data/wheninrom.db.v2.bak` before executing v3 DDL inside a transaction.
- **Tauri Asset CSP for Boxart:** Scope `asset:` / `https://asset.localhost` strictly to `data/media/**` in [src-tauri/tauri.conf.json](file:///e:/Projects/WhenInRom/src-tauri/tauri.conf.json) to preserve strict CSP without base64 bloat.
- **Conversion Power-Loss & Disk-Space Safety:** Pre-flight disk check, write to `.tmp`, verify hashes against the DAT, and move source files to the OS Recycle Bin only after verification succeeds.
- **Disc Hashing Performance:** Run Rayon hashing off the UI thread (capped concurrency for HDD I/O) and persist results in `scan_cache` keyed by `(file_path, file_size, mtime_secs)`.
- **Upstream Launcher Schema Drift:** Isolate each Big Three connector in its own adapter module with graceful fallback parsing so upstream JSON changes never break core functionality.

### Standard Verification Commands (per `AGENTS.md`)
```powershell
# Full frontend + Rust verification suite
npm run check

# Individual checks
npm run typecheck
npm run lint
npm run format:check
npm test
npm run build
powershell -ExecutionPolicy Bypass -File scripts/cargo-env.ps1 clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File scripts/cargo-env.ps1 test --manifest-path src-tauri/Cargo.toml --lib

# Portable Windows release check
powershell -ExecutionPolicy Bypass -File scripts/build-portable.ps1
```

---

## 8. Milestone Tracking Checklist

- [x] **M1** — Data Engine v3, WAL `DbPool`, materialized Parent-Clone 1G1R, FTS5 search, auto-backup migration
- [x] **M2** — Native Rust HTTP (`reqwest` + ETag), unified `JobManager`, In-App Tool Manager, pure-Rust `.7z`, `platform.rs`
- [x] **M3** — Multi-track BIN/CUE/GDI grouping, `chdman` / native RVZ & CSO/ZSO verification, CHD/RVZ/TorrentZip converter
- [x] **M4** — Transactional Undo/Rollback Journal, Safe Delete to OS Recycle Bin, Watched "Inbox" folder
- [x] **M5** — Commercial UI Overhaul (Themes, vector console art, clean Titlebar, Job Queue drawer, Audit Table + Cover Grid, `GameInspector`)
- [x] **M6** — Libretro-Thumbnails boxart cache, ETag/auto DAT updates, real RetroAchievements sync/badges, Big Three Native Port Connectors (RecompLauncher, Quiver, DecompBuddy)
- [x] **M7** — Commercial packaging (portable `.zip` + optional NSIS/updater targeting `vaughnquinter/WhenInRom` at `1.0.0`), `tracing` diagnostics, expanded tests & CI
- [x] **Phase 2** — ScreenScraper/IGDB metadata & screenshots, collections/playlists/smart views, unified Emulator + Native Port launching with play-time tracking, Linux/Steam Deck & macOS builds
