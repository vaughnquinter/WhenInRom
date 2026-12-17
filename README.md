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
