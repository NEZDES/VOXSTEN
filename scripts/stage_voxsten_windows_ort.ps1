<#
.SYNOPSIS
Stages the locked ONNX Runtime provider DLLs before a clean Windows Tauri build.

.DESCRIPTION
`bundle > resources` in src-tauri/tauri.conf.json names the ORT DLLs as literal
`target/release/*.dll` paths (relative to src-tauri/), while a Cargo build with
`--target <triple>` writes to `target/<triple>/release`. On a clean checkout those
literal Tauri resource inputs therefore do not exist and tauri-build fails with
"target/release/onnxruntime_providers_shared.dll does not exist". This script
reads the resource list from the real tauri.conf.json, copies those DLLs out of
the locked ort-sys distribution cache into the literal resource directory (and
the Cargo target directory), then runs the locked Tauri shell build.

It never deletes prior artifacts. With -DryRun it only prints what it would do
and creates nothing; with -SkipBuild it skips the Cargo build and does not
require the executable to exist (useful when the native build is run manually).
#>
[CmdletBinding()]
param(
    [switch]$DryRun,
    [switch]$SkipBuild,
    [string]$OrtCacheDir = $env:ORT_CACHE_DIR,
    [string]$TargetTriple = 'x86_64-pc-windows-msvc',
    [string]$TargetDir,
    [string[]]$CargoArgs = @()
)
$ErrorActionPreference = 'Stop'
if ($CargoArgs -match '^--target-dir(?:=|$)') {
    throw 'Set -TargetDir instead of passing --target-dir in -CargoArgs.'
}

# These values come from the locked dependency table of ort-sys 2.0.0-rc.13
# (build/download/dist.tsv), see scripts/tests/test_stage_voxsten_windows_ort.py.
$DistHash = 'efb686cb49318e476cbb65d8ef40d4005f541a40bdee66afb7b60e3714e78293'
$DistFeatures = 'cuda13,tensorrt,nvrtx,directml'

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$SrcTauri = Join-Path $RepoRoot 'src-tauri'
$TauriConfigPath = Join-Path $SrcTauri 'tauri.conf.json'

# Use the ACTUAL tauri config: only its literal `target/release/*.dll` resources
# are ORT DLLs; docs/notices/license entries are left alone.
if (-not (Test-Path -LiteralPath $TauriConfigPath -PathType Leaf)) {
    throw "Missing Tauri config: $TauriConfigPath"
}
$config = Get-Content -LiteralPath $TauriConfigPath -Raw | ConvertFrom-Json
$resources = $config.bundle.resources
if ($null -eq $resources) {
    throw "No 'bundle > resources' section in $TauriConfigPath"
}
# tauri.conf.json uses the map form: { "target/release/X.dll": "X.dll", ... }.
# Enumerate property NAMES (the source paths); a plain list form is also accepted.
if ($resources -is [System.Array]) {
    $resourcePaths = @($resources | ForEach-Object { [string]$_ })
} else {
    $resourcePaths = @($resources.PSObject.Properties | ForEach-Object { [string]$_.Name })
}
$ortResources = @($resourcePaths | Where-Object {
    $_ -match '^target[/\\]release[/\\][^/\\]+\.dll$'
})
if ($ortResources.Count -eq 0) {
    throw "No literal 'target/release/*.dll' ORT resources found in $TauriConfigPath"
}
$resourceRelDirs = @($ortResources | ForEach-Object { Split-Path -Parent $_ } | Sort-Object -Unique)
if ($resourceRelDirs.Count -ne 1) {
    throw "Expected all ORT resources to share one literal directory in $TauriConfigPath; found: $($resourceRelDirs -join ', ')"
}
$OrtDllNames = @($ortResources | ForEach-Object { Split-Path -Leaf $_ })
$OrtResourceDir = Join-Path $SrcTauri ($resourceRelDirs[0] -replace '/', [IO.Path]::DirectorySeparatorChar)

# Cargo's default target directory for `--manifest-path src-tauri/Cargo.toml` is
# src-tauri/target, NOT the repository-root target. Honour CARGO_TARGET_DIR and
# an explicit -TargetDir, but resolve it without requiring it to exist yet.
if ([string]::IsNullOrWhiteSpace($TargetDir)) {
    if (-not [string]::IsNullOrWhiteSpace($env:CARGO_TARGET_DIR)) {
        $TargetDir = $env:CARGO_TARGET_DIR
    } else {
        $TargetDir = Join-Path $SrcTauri 'target'
    }
}
if (-not [IO.Path]::IsPathRooted($TargetDir)) {
    $TargetDir = Join-Path (Get-Location).Path $TargetDir
}
$TargetDir = [IO.Path]::GetFullPath($TargetDir)
$CargoReleaseDir = Join-Path (Join-Path (Join-Path $TargetDir $TargetTriple) 'release') ''
$ExePath = Join-Path $CargoReleaseDir 'gigaam-desktop.exe'

# Create the staging directories when missing. A dry run must not mutate disk.
$stageDirs = @($OrtResourceDir, $CargoReleaseDir.TrimEnd([IO.Path]::DirectorySeparatorChar))
foreach ($dir in ($stageDirs | Sort-Object -Unique)) {
    if (-not (Test-Path -LiteralPath $dir -PathType Container)) {
        if ($DryRun) {
            Write-Host "[dry-run] would create directory: $dir"
        } else {
            New-Item -ItemType Directory -Path $dir -Force | Out-Null
        }
    }
}

# ort-sys cache layout: <cache>/dfbin/<target>/<dist hash> (ORT_CACHE_DIR wins).
if ([string]::IsNullOrWhiteSpace($OrtCacheDir)) {
    if ([string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
        throw 'Cannot locate the ORT cache: pass -OrtCacheDir or set ORT_CACHE_DIR to the ort.pyke.io cache directory.'
    }
    $OrtCacheDir = Join-Path $env:LOCALAPPDATA 'ort.pyke.io'
}
$distDir = Join-Path (Join-Path (Join-Path (Join-Path $OrtCacheDir 'dfbin') $TargetTriple) $DistHash) ''
$distDir = $distDir.TrimEnd([IO.Path]::DirectorySeparatorChar)
if (-not (Test-Path -LiteralPath $distDir -PathType Container)) {
    throw (@(
        "The locked ORT distribution is not cached: $distDir",
        "Bootstrap the locked prebuilt once (prior artifacts are preserved), then rerun this script:",
        '  cargo build --locked --manifest-path src-tauri/Cargo.toml --release --lib --no-default-features   # break the circle: no tauri-build',
        '  pwsh -NoProfile -File scripts/stage_voxsten_windows_ort.ps1 -SkipBuild                          # stage DLLs into the literal resource dir',
        '  cargo build --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --release --no-default-features --features tauri-shell,record-shortcut  # now tauri-build can resolve resources',
        'The first build compiles the library without the Tauri shell (ort-sys provisions the locked prebuilt into the cache at build-script time). The -SkipBuild staging step puts the DLLs where tauri-build looks before the shell build starts. Do not delete existing artifacts.',
        'If your ORT cache lives elsewhere, pass -OrtCacheDir or set ORT_CACHE_DIR.'
    ) -join [Environment]::NewLine)
}
$missing = @($OrtDllNames | Where-Object { -not (Test-Path -LiteralPath (Join-Path $distDir $_) -PathType Leaf) })
if ($missing.Count -gt 0) {
    throw (@(
        "The cached ORT distribution ($DistFeatures / $DistHash) is incomplete; missing: $($missing -join ', ')",
        'Re-bootstrap the locked prebuilt (do not delete existing artifacts):',
        '  cargo build --locked --manifest-path src-tauri/Cargo.toml --release --lib --no-default-features'
    ) -join [Environment]::NewLine)
}

foreach ($dir in ($stageDirs | Sort-Object -Unique)) {
    foreach ($name in $OrtDllNames) {
        $source = Join-Path $distDir $name
        $destination = Join-Path $dir $name
        if ($DryRun) {
            Write-Host "[dry-run] would copy $source -> $destination"
            continue
        }
        if ((Test-Path -LiteralPath $destination -PathType Leaf) -and
            ((Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash -eq
             (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash)) {
            Write-Host "Already staged: $destination"
            continue
        }
        Copy-Item -LiteralPath $source -Destination $destination -Force
        Write-Host "Staged: $destination"
    }
}

$cargoInvoke = @(
    'build', '--locked',
    '--manifest-path', (Join-Path $SrcTauri 'Cargo.toml'),
    '--target', $TargetTriple,
    '--target-dir', $TargetDir,
    '--release', '--no-default-features',
    '--features', 'tauri-shell,record-shortcut'
) + $CargoArgs

if ($SkipBuild) {
    Write-Host '-SkipBuild: not running cargo; the native Tauri build must be run separately.'
    if (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) {
        Write-Host "No Cargo executable yet at $ExePath. For installer and portable packages, run the Tauri CLI build."
    }
} elseif ($DryRun) {
    Write-Host "[dry-run] would run: cargo $($cargoInvoke -join ' ')"
} else {
    # CARGO_NET_OFFLINE/ORT_SKIP_DOWNLOAD must be unset for ort-sys to provision
    # onnxruntime.lib; otherwise the release link fails with LNK1120. Assigning
    # $null removes these variables from the child cargo process environment.
    $env:CARGO_NET_OFFLINE = $null
    $env:ORT_SKIP_DOWNLOAD = $null
    $env:ORT_OFFLINE = $null
    $env:ORT_LIB_PATH = $null
    & cargo @cargoInvoke
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }
}

Write-Host "ORT DLLs staged from $distDir ($DistFeatures / $DistHash)."
