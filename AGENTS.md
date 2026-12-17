# AGENTS.md — WhenInRom Engineering Guidelines

This file defines the architecture, invariants, and verification workflow for **WhenInRom** (Tauri v2 + Rust + SQLite backend, React 19 + TypeScript + Vite 6 + Tailwind CSS v4 frontend, targeting portable Windows builds).

---

## 1. Repository Layout

```text
WhenInRom/
├── src/                        # Frontend (React + TypeScript)
│   ├── types/                  # Strict TS models, IPC error/progress unions, NavTab
│   ├── api/                    # ONLY place allowed to import @tauri-apps/*
│   │   ├── tauri.ts            # Typed tauriApi (34 commands), parseAppError, event listeners
│   │   ├── dialogs.ts          # Native open/save file & folder pickers
│   │   └── window.ts           # Window controls, resize & drag-drop listeners
│   ├── domain/                 # Pure, framework-free logic + Vitest unit tests
│   ├── hooks/                  # Reusable React hooks (debouncing, localStorage, virtual rows, shortcuts)
│   ├── state/                  # AppContext, AppProvider, toast/ingest/file-op/collection hooks
│   ├── components/             # UI components grouped by feature:
│   │   ├── common/             # Badges, ConfirmModal, ContextMenu, ErrorBoundary, ToastContainer
│   │   ├── layout/             # Titlebar, Sidebar
│   │   ├── overview/           # Overview, OverviewHero, SystemCard
│   │   ├── system-detail/      # SystemDetail, SystemHeader, RomTable
│   │   ├── missing/            # MissingTracker
│   │   ├── extras/             # ExtrasView
│   │   ├── settings/           # SettingsView + section panels
│   │   └── modals/             # ActivityModal, DropIngestOverlay, FileOpModal, PreloadModal, QuickJumpModal
│   └── App.tsx                 # Thin shell wrapping AppProvider + active view + modals
├── src-tauri/
│   ├── resources/
│   │   └── WebView2Loader.dll  # Fallback DLL used by scripts/build-portable.ps1
│   └── src/                    # Backend (Rust)
│   ├── commands/               # Thin #[tauri::command] async handlers (spawn_blocking + AppResult)
│   ├── services/               # Pure/headless domain services (dat_parser, dat_downloader, scanner/, file_ops/, etc.)
│   ├── db/                     # SQLite schema, PRAGMA user_version migrations, queries
│   ├── models/                 # Serde camelCase structs shared over IPC
│   ├── error.rs                # AppError / AppResult serializing as { code, message }
│   ├── app_state.rs            # AppState + OperationCoordinator (separate scan & ingest cancel flags)
│   ├── portable.rs             # PortablePaths, legacy migration, dats/<file> resolution
│   ├── window_state.rs         # Window geometry persistence & multi-monitor clamp
│   └── lib.rs                  # Bootstrap, setup, startup sync, invoke_handler!
├── scripts/
│   ├── cargo-env.ps1           # Resolves Cargo + WinLibs MinGW64 PATH dynamically
│   ├── build-portable.ps1      # Release build + WebView2Loader.dll & MinGW DLL packaging
│   └── run-dev.ps1             # Dev launcher using scripts/cargo-env.ps1
└── README.md                   # Project overview and quick-start commands
```

---

## 2. Architectural & Code-Quality Rules

### Frontend (`src/`)
1. **Strict IPC Boundary:** Never import from `@tauri-apps/*` outside `src/api/`. UI components and state hooks must call `tauriApi`, `pick*`, `showWindow`, `onScanProgress`, etc. from `src/api/`.
2. **Structured Error Handling:** Backend rejections arrive as `{ code: AppErrorCode, message: string }`. Always parse unknown errors with `parseAppError(err)` from `src/api/tauri.ts`. Treat `code === "CANCELLED"` as an informational state/toast, not a fatal error.
3. **Strict TypeScript:** `tsconfig.json` enforces `strict`, `noUncheckedIndexedAccess`, `noImplicitReturns`, `noUnusedLocals`, `noUnusedParameters`, and `verbatimModuleSyntax`. Use `import type` for type-only imports and handle `undefined` on indexed access.
4. **Strict React Hooks & Fast Refresh:** `eslint.config.js` enforces `react-hooks/set-state-in-effect`, `react-hooks/refs`, and `react-refresh/only-export-components`.
   - Never call `setState` synchronously inside `useEffect` / `useLayoutEffect`. Derive loading/reset states from keys or mount inner `*Content` components conditionally when modals open.
   - Never read or write `ref.current` during render; update refs inside `useEffect` or event handlers.
   - Keep non-component exports (`AppContext`, `useAppContext`) in `.ts` files rather than `.tsx` component files.
5. **Performance & Responsiveness:**
   - Debounce text search inputs (`useDebouncedValue`) before issuing IPC queries.
   - Pass `resetKey` to `useVirtualRows` when filters/search change so virtualized tables scroll back to the top.
   - Load heavy views like `extras` lazily (`ensureExtrasLoaded`) instead of fetching them on every collection refresh.
   - Clean up all timers and event listeners on unmount.

### Backend (`src-tauri/src/`)
1. **Layer Separation:**
   - `commands/` only extracts Tauri `State`/`AppHandle`, delegates blocking work to `tauri::async_runtime::spawn_blocking`, emits progress events, and returns `AppResult<T>`.
   - `services/` must not depend on `AppHandle` (accept progress callbacks like `impl Fn(ScanProgress) + Sync` instead) so services stay unit-testable headlessly.
   - `db/` owns SQLite transactions, prepared statements, and `PRAGMA user_version` migrations. Never perform filesystem walks (`folder_contains_files`) inside `db/`.
2. **No Panics in Production Paths:** Never use `.unwrap()` or `.expect()` outside `#[cfg(test)]`. Propagate `AppError` via `?` and `lock_mutex(&db)?`.
3. **Lock & Process Hygiene:**
   - Never hold `Mutex<Database>` across filesystem walks, file moves/renames, archive extraction, or network calls.
   - Spawn all external Windows tools (`curl.exe`, `7z.exe`, `chdman.exe`, `explorer.exe`) via `services::process::no_window_command()` (`CREATE_NO_WINDOW = 0x0800_0000`).
   - Keep `curl.exe` DAT downloads bounded with explicit `--connect-timeout` and `--max-time` flags.
   - Check `cancel_flag` inside long-running loops (scanner, archive extraction, drop-ingest).
4. **Tauri IPC & Security:**
   - Keep all command JSON fields `#[serde(rename_all = "camelCase")]`.
   - Preserve the strict CSP in `src-tauri/tauri.conf.json` and minimal permissions in `src-tauri/capabilities/default.json`.

---

## 3. Portable Windows Build Invariants

- **Portable Data Directory:** `PortablePaths::detect()` resolves `data/` relative to the project root in dev mode and relative to `wheninrom.exe` in release mode (`wheninrom.db`, `dats/`, `webview/`, `window-state.json`).
- **Portable DAT Paths:** Imported or downloaded DATs are copied into `data/dats/` and stored in SQLite as `"dats/<filename>"`. Always resolve stored DAT paths via `portable::resolve_dat_path()`.
- **Packaging (`scripts/build-portable.ps1`):**
  - Must work under Windows PowerShell 5.1 (avoid PowerShell 7+ syntax like `?.`).
  - Must source `scripts/cargo-env.ps1`, verify `npx tauri build --no-bundle` exit code, package `WebView2Loader.dll` (falling back to `src-tauri/resources/WebView2Loader.dll`), and verify required MinGW runtime DLLs via `objdump.exe`.
  - Keep `WebView2Loader.dll` at `src-tauri/resources/WebView2Loader.dll`.

---

## 4. Verification Workflow

Run these checks before considering any change complete:

### Frontend
```powershell
npm run typecheck
npm run lint
npm run format:check
npm test
npm run build
```

### Backend
Always run Cargo through `scripts/cargo-env.ps1` so Cargo and WinLibs MinGW64 are on `PATH` (with `WHENINROM_LINK_RESOURCES_ALL=1` set automatically for `test`):

```powershell
powershell -ExecutionPolicy Bypass -File scripts/cargo-env.ps1 clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File scripts/cargo-env.ps1 test --manifest-path src-tauri/Cargo.toml --lib
```

> **Tip:** If `scripts/run-dev.ps1` is currently running and locking `src-tauri\target\debug\wheninrom.exe`, append `--target-dir "$env:TEMP\wheninrom-cargo-verify"` to Cargo commands instead of killing the dev process.

### Portable Release Check
```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-portable.ps1
```
Verify `release\WhenInRom\wheninrom.exe` and `release\WhenInRom\WebView2Loader.dll` are produced cleanly.

---

## 5. Conventions for New Changes

- **Pure logic belongs in `src/domain/` or `src-tauri/src/services/`** with accompanying unit tests (`src/domain/__tests__/*.test.ts` or Rust `#[cfg(test)]` using `Database::open_in_memory()` and `tempfile::tempdir()`).
- **Bugfixes should include a regression test** covering the failure mode.
- **Keep `src/` formatted** with `npm run format` (`prettier --write "src/**/*.{ts,tsx,css}"`) before committing.
- **Preserve Windows compatibility** across PowerShell scripts, paths (`\` vs `/`), and WinLibs MinGW64 linking.
- **Stay scoped:** Do not refactor or reformat unrelated files outside the requested task. For changes touching 3+ files or adding new Tauri commands, briefly outline the plan before editing.
