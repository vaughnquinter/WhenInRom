$ErrorActionPreference = "Stop"

. (Join-Path $PSScriptRoot "scripts\cargo-env.ps1")

npm run tauri dev
exit $LASTEXITCODE
