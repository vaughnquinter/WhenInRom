$repoRoot = Split-Path -Parent $PSScriptRoot

$mingwCandidates = @()
$winGetPackages = Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Packages"
if (Test-Path $winGetPackages) {
    $winLibsDirs = Get-ChildItem -Path $winGetPackages -Directory -Filter "BrechtSanders.WinLibs*" -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending
    foreach ($dir in $winLibsDirs) {
        $candidate = Join-Path $dir.FullName "mingw64\bin"
        if (Test-Path $candidate) {
            $mingwCandidates += $candidate
        }
    }
}

$mingwCandidates += @(
    "C:\mingw64\bin",
    "C:\msys64\ucrt64\bin",
    "C:\msys64\mingw64\bin"
)

$resolvedMingw = $mingwCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $resolvedMingw) {
    $objdumpCmd = Get-Command objdump.exe -ErrorAction SilentlyContinue
    if ($objdumpCmd) {
        $resolvedMingw = Split-Path -Parent $objdumpCmd.Source
    }
}

$global:WhenInRomMingwBin = $resolvedMingw

$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
$pathParts = $env:PATH -split ";" | Where-Object { $_ -and $_.Trim() -ne "" }
$prepend = @()
if (Test-Path $cargoBin) {
    $prepend += $cargoBin
}
if ($resolvedMingw) {
    $prepend += $resolvedMingw
}
$resourcesDir = Join-Path $repoRoot "src-tauri\resources"
if (Test-Path $resourcesDir) {
    $prepend += $resourcesDir
}

$newParts = @()
foreach ($p in ($prepend + $pathParts)) {
    if ($newParts -notcontains $p) {
        $newParts += $p
    }
}
$env:PATH = $newParts -join ";"

if ($args.Count -gt 0) {
    if ($args[0] -eq "test") {
        $env:WHENINROM_LINK_RESOURCES_ALL = "1"
    }
    & cargo @args
    exit $LASTEXITCODE
}
