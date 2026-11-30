$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:LOCALAPPDATA\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin;" + $env:PATH

npx tauri build --no-bundle

$releaseDir = Join-Path $PSScriptRoot "src-tauri\target\release"
$exeSrc = Join-Path $releaseDir "romulation.exe"
if (-not (Test-Path $exeSrc)) {
    throw "Expected release executable not found: $exeSrc"
}

Copy-Item $exeSrc (Join-Path $PSScriptRoot "Romulation.exe") -Force

$loaderSrc = Join-Path $releaseDir "WebView2Loader.dll"
if (-not (Test-Path $loaderSrc)) {
    $foundLoader = Get-ChildItem (Join-Path $releaseDir "build") -Filter "WebView2Loader.dll" -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match "\\x64\\" } |
        Select-Object -First 1
    if ($foundLoader) {
        $loaderSrc = $foundLoader.FullName
    }
}

if (Test-Path $loaderSrc) {
    Copy-Item $loaderSrc (Join-Path $PSScriptRoot "WebView2Loader.dll") -Force
}

Write-Host "Portable build ready in $PSScriptRoot\Romulation.exe"
