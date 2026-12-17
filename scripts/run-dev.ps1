$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot "cargo-env.ps1")

Push-Location $repoRoot
try {
    npm run tauri dev
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
