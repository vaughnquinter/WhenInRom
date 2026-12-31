# WhenInRom

Desktop ROM collection manager built with Tauri v2, Rust, SQLite, React 19, TypeScript, and Tailwind CSS v4, targeting portable Windows builds.

## Repository Layout

- `src/` — React + TypeScript frontend
- `src-tauri/` — Tauri v2 + Rust + SQLite backend (and `resources/WebView2Loader.dll`)
- `scripts/` — Dev, portable build, Cargo/MinGW environment, and maintenance scripts

## Common Commands

```powershell
# Start the Tauri dev app
npm run app:dev

# Build the portable Windows release (outputs to release\WhenInRom\)
npm run app:build

# Run frontend and Rust tests
npm test
npm run test:rust

# Run all typecheck, lint, format, and test checks
npm run check
```

## Releases

Version numbers across `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`, `package.json`, and `package-lock.json` are kept in sync with `scripts/bump-version.mjs`.

```powershell
# Verify all manifest and lockfile versions match
npm run version:check
```

- **From GitHub Actions (recommended):** Go to **Actions → Release WhenInRom → Run workflow** on `main` and choose `patch`, `minor`, or `major`. After Windows, Linux, and macOS builds pass, the workflow commits the version bump, pushes the `vX.Y.Z` tag, generates `SHA256SUMS.txt`, and publishes the GitHub Release.
- **From a local tag:** Run `npm run bump patch` (or `minor`, `major`, or an explicit `X.Y.Z`), then push with:

```powershell
git push origin main --follow-tags
```
