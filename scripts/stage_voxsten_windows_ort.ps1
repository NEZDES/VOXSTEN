# Prepares a clean Windows x64 release build of VØXSTEN for NSIS/portable packaging.
#
# `ort-sys` links ONNX Runtime statically but stages the provider DLLs into
# `target/release` as symlinks (or copies when Developer Mode is off). Tauri's
# build script resolves `bundle > resources` at build-script time, so on a
# truly clean target these symlinks do not exist yet and the build fails with
# "target/release/onnxruntime_providers_shared.dll does not exist".
#
# This script copies the DLLs from the exact ORT prebuilt that `ort-sys`
# 2.0.0-rc.13 pins in Cargo.lock (cuda13,tensorrt,nvrtx,directml, 1.28.0) into
# the release directory *before* cargo runs, and builds with the normal
# locked, online provisioning. It never uses a debug target or another app's
# build artifacts; models and user profiles are never touched.
#
# Usage:
#   pwsh -NoProfile -File scripts/stage_voxsten_windows_ort.ps1
#   pwsh -NoProfile -File scripts/stage_voxsten_windows_ort.ps1 -DryRun
#   .\scripts\stage_voxsten_windows_ort.ps1 -CargoCommand 'D:\rust\bin\cargo.exe' -CargoArgs '-vv'
#
# After it succeeds, run the existing packager on the host that built the
# artifacts (no offline flag):
#   python scripts/package-voxsten-windows.py
[CmdletBinding()]
param(
    [string]$RepoRoot = (Split-Path -Parent $PSScriptRoot),
    [string]$Cargo = 'cargo',
    [string]$CargoTargetDir = $env:CARGO_TARGET_DIR,
    [string]$OrtCacheDir = $env:ORT_CACHE_DIR,
    [string[]]$CargoArgs = @(),
    [switch]$DryRun,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'

# Keep in sync with `ort-sys`'s build/download/dist.tsv for the version pinned
# in Cargo.lock (ort-sys 2.0.0-rc.13) and the ort features in Cargo.toml.
$OrtSysVersion = '2.0.0-rc.13'
$OrtTarget = 'x86_64-pc-windows-msvc'
$OrtDistHash = 'efb686cb49318e476cbb65d8ef40d4005f541a40bdee66afb7b60e3714e78293'
$OrtFeatures = 'cuda13,tensorrt,nvrtx,directml'
$OrtDistUrl = 'https://cdn.pyke.io/0/pyke:ort-rs/ms@1.28.0/x86_64-pc-windows-msvc+cuda13,tensorrt,nvrtx,directml.tar.lzma2'
# The five runtime DLLs that `ort-sys` symlinks into the build output and that
# gpu_runtime.rs / tauri.conf.json expect next to the executable.
$RuntimeDlls = @(
    'DirectML.dll',
    'onnxruntime_providers_cuda.dll',
    'onnxruntime_providers_nv_tensorrt_rtx.dll',
    'onnxruntime_providers_shared.dll',
    'onnxruntime_providers_tensorrt.dll'
)

function Resolve-Directory {
    param([string]$Path, [string]$Label)
    if (-not $Path) { throw "$Label was not provided." }
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) { throw "$Label not found: $Path" }
    return (Resolve-Path -LiteralPath $Path).Path
}

function Resolve-CargoTargetDir {
    param([string]$Repo, [string]$Override)
    if ($Override) { return (Resolve-Path -LiteralPath $Override).Path }
    return (Resolve-Directory (Join-Path $Repo 'src-tauri/target') 'Cargo target directory')
}

function Resolve-OrtCacheDir {
    param([string]$Override)
    if ($Override) { return (Resolve-Directory $Override 'ORT cache directory') }
    $local = [Environment]::GetEnvironmentVariable('LOCALAPPDATA', 'Process')
    if (-not $local) { throw 'LOCALAPPDATA is not set; pass -OrtCacheDir.' }
    return Join-Path $local 'ort.pyke.io'
}

function Resolve-OrtSource {
    param([string]$Cache, [string]$TargetTriple, [string]$Hash, [string[]]$Names)
    $dist = Join-Path (Join-Path (Join-Path $Cache 'dfbin') $TargetTriple) $Hash
    if (-not (Test-Path -LiteralPath $dist -PathType Container)) {
        throw @(
            "Locked ORT distribution not provisioned: $dist",
            'Run one successful `cargo build --locked --target x86_64-pc-windows-msvc --release` with network access and CARGO_NET_OFFLINE unset;',
            'ort-sys will download and verify the dist pinned in its dependency tree, then copy the DLLs into target/release.',
            'If your cache lives elsewhere, pass -OrtCacheDir (or set ORT_CACHE_DIR).'
        ) -join [Environment]::NewLine
    }
    foreach ($name in $Names) {
        $path = Join-Path $dist $name
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Locked ORT DLL missing: $path" }
    }
    return $dist
}

$Repo = Resolve-Directory $RepoRoot 'Repository root'
$SrcTauri = Join-Path $Repo 'src-tauri'
if (-not (Test-Path -LiteralPath (Join-Path $SrcTauri 'Cargo.toml') -PathType Leaf)) {
    throw "src-tauri/Cargo.toml not found under $Repo"
}
$ConfigPath = Join-Path $SrcTauri 'tauri.conf.json'
$Config = Get-Content -Raw -LiteralPath $ConfigPath | ConvertFrom-Json
$ExpectedVersion = $Config.version
if ($ExpectedVersion -notmatch '^\d+\.\d+\.\d+$') { throw "Unexpected app version: $ExpectedVersion" }
if ($Config.identifier -ne 'software.nzds.voxsten') { throw "Unexpected identifier: $($Config.identifier)" }
if ($Config.mainBinaryName -ne 'voxsten') { throw "Unexpected main binary: $($Config.mainBinaryName)" }
$Lock = Get-Content -Raw -LiteralPath (Join-Path $SrcTauri 'Cargo.lock')
if ($Lock -notmatch "(?ms)^name = `"ort`"\r?\nversion = `"2\.0\.0-rc\.13`") {
    throw 'Cargo.lock does not pin ort 2.0.0-rc.13; update this script with the new locked dist.'
}
if ($Lock -notmatch "(?ms)^name = `"ort-sys`"\r?\nversion = `"$([regex]::Escape($OrtSysVersion))`") {
    throw "Cargo.lock does not pin ort-sys $OrtSysVersion."
}
$CargoExe = Get-Command $Cargo -CommandType Application -ErrorAction SilentlyContinue
if (-not $CargoExe) { throw "cargo not found: $Cargo" }

$TargetDir = Resolve-CargoTargetDir -Repo $Repo -Override $CargoTargetDir
$ReleaseDir = Join-Path (Join-Path $TargetDir $OrtTarget) 'release'
$CacheDir = Resolve-OrtCacheDir -Override $OrtCacheDir
$OrtSource = Resolve-OrtSource -Cache $CacheDir -TargetTriple $OrtTarget -Hash $OrtDistHash -Names $RuntimeDlls

$Plan = [ordered]@{
    target = $OrtTarget
    appVersion = $ExpectedVersion
    ortSysVersion = $OrtSysVersion
    ortDistFeatures = $OrtFeatures
    ortDistHash = $OrtDistHash
    ortDistUrl = $OrtDistUrl
    ortSource = $OrtSource
    releaseDirectory = $ReleaseDir
    runtimeDlls = $RuntimeDlls
    cargo = $CargoExe.Source
    cargoWorkingDirectory = $SrcTauri
    cargoArgs = @('build', '--locked', '--target', $OrtTarget, '--release', '--no-default-features', '--features', 'tauri-shell,record-shortcut') + $CargoArgs
    cargoEnv = [ordered]@{
        # CARGO_NET_OFFLINE must stay unset: ort-sys needs to provision its
        # locked prebuilt (with onnxruntime.lib) for static linking.
        'CARGO_NET_OFFLINE' = $null
        'ORT_SKIP_DOWNLOAD' = $null
        'ORT_OFFLINE' = $null
        'ORT_LIB_PATH' = $null
    }
    offlineForbidden = $true
    modelOrProfilePathsTouched = $false
}

if ($DryRun) {
    $Plan | ConvertTo-Json -Depth 8
    return
}

foreach ($name in $RuntimeDlls) {
    New-Item -ItemType Directory -Force $ReleaseDir | Out-Null
    $destination = Join-Path $ReleaseDir $name
    if (Test-Path -LiteralPath $destination) { Remove-Item -LiteralPath $destination -Force }
    Copy-Item -LiteralPath (Join-Path $OrtSource $name) -Destination $destination
    # ort-sys later tries to symlink these; a regular file is left alone.
    Write-Host "Staged $name -> $destination"
}

$artifact = Join-Path $ReleaseDir 'voxsten.exe'
$existingBackup = $null
if (-not $SkipBuild -and (Test-Path -LiteralPath $artifact)) {
    # A previous build may have left an ort-sys symlink; keep it recoverable.
    while (Test-Path -LiteralPath (Join-Path $ReleaseDir 'voxsten.exe.pre-stage-backup')) {
        Remove-Item -LiteralPath (Join-Path $ReleaseDir 'voxsten.exe.pre-stage-backup') -Force
    }
    $existingBackup = Join-Path $ReleaseDir 'voxsten.exe.pre-stage-backup'
    Copy-Item -LiteralPath $artifact -Destination $existingBackup -Force
}
try {
    if (-not $SkipBuild) {
        foreach ($name in @('CARGO_NET_OFFLINE', 'ORT_SKIP_DOWNLOAD', 'ORT_OFFLINE', 'ORT_LIB_PATH')) {
            Remove-Item "Env:$name" -ErrorAction SilentlyContinue
        }
        $env:CARGO_NET_OFFLINE = $null
        Push-Location $SrcTauri
        try {
            & $CargoExe.Source @($Plan.cargoArgs)
        } finally {
            Pop-Location
        }
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
    }
    if (-not (Test-Path -LiteralPath $artifact -PathType Leaf)) { throw "Release executable missing: $artifact" }
    foreach ($name in @('onnxruntime_providers_shared.dll', 'DirectML.dll')) {
        $path = Join-Path $ReleaseDir $name
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Runtime DLL missing after build: $path" }
    }
    Write-Host "Release build ready: $ReleaseDir"
    Write-Host 'Next: python scripts/package-voxsten-windows.py  (keep CARGO_NET_OFFLINE unset)'
} finally {
    if ($existingBackup) {
        if (Test-Path -LiteralPath (Join-Path $ReleaseDir 'voxsten.exe') -PathType Leaf) {
            Remove-Item -LiteralPath $existingBackup -Force
        } else {
            Move-Item -LiteralPath $existingBackup -Destination (Join-Path $ReleaseDir 'voxsten.exe') -Force
        }
    }
}
