param(
    [string]$OutDir = (Join-Path $PSScriptRoot "release\WhenInRom")
)

$ErrorActionPreference = "Stop"
$mingwBin = "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$mingwBin;" + $env:PATH

npx tauri build --no-bundle

$releaseDir = Join-Path $PSScriptRoot "src-tauri\target\release"
$exeSrc = Join-Path $releaseDir "wheninrom.exe"
if (-not (Test-Path $exeSrc)) {
    throw "Expected release executable not found: $exeSrc"
}

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
Copy-Item $exeSrc (Join-Path $OutDir "wheninrom.exe") -Force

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
    Copy-Item $loaderSrc (Join-Path $OutDir "WebView2Loader.dll") -Force
}

$objdump = Join-Path $mingwBin "objdump.exe"
if (Test-Path $objdump) {
    $dllNames = & $objdump -p $exeSrc |
        Select-String "DLL Name:\s*(.+)$" |
        ForEach-Object { $_.Matches[0].Groups[1].Value.Trim() } |
        Select-Object -Unique
    foreach ($dll in $dllNames) {
        $dllPath = Join-Path $mingwBin $dll
        if (Test-Path $dllPath) {
            Copy-Item $dllPath (Join-Path $OutDir $dll) -Force
        }
    }
}

Write-Host "Portable build ready in $(Join-Path $OutDir 'wheninrom.exe')"
