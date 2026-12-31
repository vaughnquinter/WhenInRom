param(
    [string]$OutDir = (Join-Path (Split-Path -Parent $PSScriptRoot) "release\WhenInRom"),
    [switch]$SkipZip = $false
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot "cargo-env.ps1")
$mingwBin = $global:WhenInRomMingwBin

Push-Location $repoRoot
try {
    npx tauri build --no-bundle
    if ($LASTEXITCODE -ne 0) {
        throw "npx tauri build --no-bundle failed with exit code $LASTEXITCODE"
    }
} finally {
    Pop-Location
}

$releaseDir = Join-Path $repoRoot "src-tauri\target\release"
$exeSrc = Join-Path $releaseDir "wheninrom.exe"
if (-not (Test-Path $exeSrc)) {
    throw "Expected release executable not found: $exeSrc"
}

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
$exeDst = Join-Path $OutDir "wheninrom.exe"
Copy-Item $exeSrc $exeDst -Force
if (-not (Test-Path $exeDst)) {
    throw "Failed to copy executable to portable directory: $exeDst"
}

$loaderCandidates = [System.Collections.Generic.List[string]]::new()
$loaderCandidates.Add((Join-Path $releaseDir "WebView2Loader.dll"))

$buildDir = Join-Path $releaseDir "build"
if (Test-Path $buildDir) {
    $foundLoader = Get-ChildItem $buildDir -Filter "WebView2Loader.dll" -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match "\\x64\\" } |
        Select-Object -First 1
    if ($foundLoader) {
        $loaderCandidates.Add($foundLoader.FullName)
    }
}

$loaderCandidates.Add((Join-Path $repoRoot "src-tauri\resources\WebView2Loader.dll"))

$loaderSrc = $loaderCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $loaderSrc) {
    throw "WebView2Loader.dll not found in release output, build artifacts, or src-tauri\resources."
}

$loaderDst = Join-Path $OutDir "WebView2Loader.dll"
Copy-Item $loaderSrc $loaderDst -Force
if (-not (Test-Path $loaderDst)) {
    throw "Failed to copy WebView2Loader.dll to portable directory: $loaderDst"
}

$rustcVersion = (& rustc -vV 2>$null) -join "`n"
$isGnuTarget = $rustcVersion -match "host:\s*\S*-gnu"

$objdump = if ($mingwBin -and (Test-Path (Join-Path $mingwBin "objdump.exe"))) {
    Join-Path $mingwBin "objdump.exe"
} else {
    $objdumpCmd = Get-Command objdump.exe -ErrorAction SilentlyContinue
    if ($objdumpCmd) { $objdumpCmd.Source } else { $null }
}

$copiedRuntimeDlls = [System.Collections.Generic.List[string]]::new()
if (-not $objdump -or -not (Test-Path $objdump)) {
    if ($isGnuTarget) {
        throw "objdump.exe could not be located; unable to verify required MinGW runtime DLLs."
    }
    Write-Host "MSVC toolchain detected without objdump.exe; skipping MinGW runtime DLL bundling."
} else {
    $dllNames = & $objdump -p $exeSrc |
        Select-String "DLL Name:\s*(.+)$" |
        ForEach-Object { $_.Matches[0].Groups[1].Value.Trim() } |
        Select-Object -Unique

    if ($LASTEXITCODE -ne 0) {
        throw "objdump.exe failed while inspecting $exeSrc"
    }

    foreach ($dll in $dllNames) {
        $dllPath = $null
        if ($mingwBin) {
            $candidate = Join-Path $mingwBin $dll
            if (Test-Path $candidate) {
                $dllPath = $candidate
            }
        }
        if (-not $dllPath) {
            $resolvedCmd = Get-Command $dll -ErrorAction SilentlyContinue
            if ($resolvedCmd -and $resolvedCmd.Source -and ($dll -match "^(libgcc|libstdc\+\+|libwinpthread)")) {
                $dllPath = $resolvedCmd.Source
            }
        }
        if ($dllPath) {
            $dllDst = Join-Path $OutDir $dll
            Copy-Item $dllPath $dllDst -Force
            if (-not (Test-Path $dllDst)) {
                throw "Failed to copy MinGW runtime DLL: $dllDst"
            }
            $copiedRuntimeDlls.Add($dll)
        }
    }

    $requiredMinGwDlls = $dllNames | Where-Object { $_ -match "^(libgcc|libstdc\+\+|libwinpthread)" }
    foreach ($reqDll in $requiredMinGwDlls) {
        $reqDst = Join-Path $OutDir $reqDll
        if (-not (Test-Path $reqDst)) {
            throw "Required MinGW runtime DLL missing from portable package: $reqDst"
        }
    }
}

$datsSrcDir = Join-Path $repoRoot "data\dats"
if (Test-Path $datsSrcDir) {
    $datFiles = Get-ChildItem -Path $datsSrcDir -Filter "*.dat" -File -ErrorAction SilentlyContinue
    if ($datFiles -and $datFiles.Count -gt 0) {
        $datsDstDir = Join-Path $OutDir "data\dats"
        New-Item -ItemType Directory -Path $datsDstDir -Force | Out-Null
        foreach ($datFile in $datFiles) {
            Copy-Item $datFile.FullName (Join-Path $datsDstDir $datFile.Name) -Force
        }
        Write-Host "Bundled $($datFiles.Count) DAT file(s) into $datsDstDir"
    }
}

$tauriConfPath = Join-Path $repoRoot "src-tauri\tauri.conf.json"
$tauriConf = Get-Content -Path $tauriConfPath -Raw | ConvertFrom-Json
$appVersion = if ($tauriConf.version) { $tauriConf.version } else { "1.0.0" }

$portableMarker = Join-Path $OutDir "portable.mode"
Set-Content -Path $portableMarker -Value "WhenInRom Portable Mode" -Encoding ASCII

Write-Host ""
Write-Host "Packaged portable files in ${OutDir}:"
Get-ChildItem -Path $OutDir -File |
    Sort-Object Name |
    Select-Object Name, @{ Name = "SizeKB"; Expression = { [math]::Round($_.Length / 1KB, 1) } } |
    Format-Table -AutoSize |
    Out-String |
    Write-Host

Write-Host "Portable build ready: $exeDst"

if (-not $SkipZip) {
    $releaseParent = Split-Path -Parent $OutDir
    $zipPath = Join-Path $releaseParent "WhenInRom-$appVersion-win64-portable.zip"
    if (Test-Path $zipPath) {
        Remove-Item $zipPath -Force
    }
    $prevProgress = $ProgressPreference
    $ProgressPreference = "SilentlyContinue"
    try {
        Compress-Archive -Path (Join-Path $OutDir "*") -DestinationPath $zipPath -Force
    } finally {
        $ProgressPreference = $prevProgress
    }
    $zipSizeMb = [math]::Round((Get-Item $zipPath).Length / 1MB, 2)
    Write-Host "Portable archive ready: $zipPath ($zipSizeMb MB)"
}
