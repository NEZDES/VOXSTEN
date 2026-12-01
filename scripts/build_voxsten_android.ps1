# Builds the VØXSTEN Rust bridge for Android ARM64 and stages the verified
# libraries into Flutter's jniLibs. Windows-only and standalone: this script
# downloads only the pinned ONNX Runtime AAR; it never signs, installs tools
# or packages, builds the APK, touches a device, or writes model weights.
#
# Usage:
#   pwsh -NoProfile -File scripts/build_voxsten_android.ps1
#   pwsh -NoProfile -File scripts/build_voxsten_android.ps1 -CargoTargetDir D:\cargo-target
#   pwsh -NoProfile -File scripts/build_voxsten_android.ps1 -PlanOnly
#
# Requirements supplied by the caller:
#   * Android SDK with NDK r28c (28.2.13676358) under ndk/
#   * rustup target aarch64-linux-android already installed
#
# The cargo target directory defaults to src-tauri/target but honours the
# caller's CARGO_TARGET_DIR (for example, a low-space F: disk).
[CmdletBinding()]
param(
    [string]$RepoRoot = (Split-Path -Parent $PSScriptRoot),
    [string]$SdkRoot,
    [string]$NdkRoot,
    [string]$NdkVersion = '28.2.13676358',
    [int]$ApiLevel = 24,
    [string]$Cargo = 'cargo',
    [string]$Rustup = 'rustup',
    [string]$Clang,
    [string]$LlvmAr,
    [string]$LlvmRanlib,
    [string]$LlvmReadelf,
    [string]$LlvmNm,
    [string]$CMake,
    [string]$CargoTargetDir = $env:CARGO_TARGET_DIR,
    [switch]$PlanOnly,
    [switch]$SkipTargetCheck
)

$ErrorActionPreference = 'Stop'

$TargetTriple = 'aarch64-linux-android'
$LibraryFileName = 'libgigaam_desktop_lib.so'
$CxxSharedFileName = 'libc++_shared.so'
$OrtFileName = 'libonnxruntime.so'
# Keep this in sync with the Android ort feature api-27.
$OrtVersion = '1.27.0'
$OrtAarSha256 = '077dec5e2d821234c7dc0aba584bec8f999854b546c754cab93a90741c56fbeb'
$NoticeFileNames = @('NOTICE', 'NOTICE.toolchain')
$RequiredSymbol = 'voxsten_service_create_android'
$PageAlign = 0x4000

function Resolve-Directory {
    param([string]$Path, [string]$Label)
    if (-not $Path) { throw "$Label was not provided." }
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) { throw "$Label not found: $Path" }
    return (Resolve-Path -LiteralPath $Path).Path
}

function Resolve-SdkRoot {
    param([string]$Override)
    if ($Override) { return (Resolve-Directory $Override 'Android SDK') }
    foreach ($name in @('ANDROID_HOME', 'ANDROID_SDK_ROOT')) {
        $value = [Environment]::GetEnvironmentVariable($name, 'Process')
        if ($value -and (Test-Path -LiteralPath $value -PathType Container)) {
            return (Resolve-Path -LiteralPath $value).Path
        }
    }
    throw 'Android SDK not found: set ANDROID_HOME or ANDROID_SDK_ROOT, or pass -SdkRoot.'
}

function Resolve-NdkRoot {
    param([string]$Sdk, [string]$Override, [string]$Version)
    if ($Override) {
        $ndk = Resolve-Directory $Override 'Android NDK'
    } else {
        $candidate = Join-Path (Join-Path $Sdk 'ndk') $Version
        if (-not (Test-Path -LiteralPath (Join-Path $candidate 'source.properties'))) {
            throw "Android NDK r28c not found at $candidate. Install NDK $Version or pass -NdkRoot."
        }
        $ndk = (Resolve-Path -LiteralPath $candidate).Path
    }
    $propertiesPath = Join-Path $ndk 'source.properties'
    if (-not (Test-Path -LiteralPath $propertiesPath)) { throw "Not an Android NDK (missing source.properties): $ndk" }
    $properties = Get-Content -LiteralPath $propertiesPath -Raw
    if ($properties -notmatch 'Pkg\.Revision\s*=\s*28\.') {
        throw "Expected NDK r28.x at $ndk; found: $($properties.Trim())"
    }
    return $ndk
}

function Resolve-Toolchain {
    param([string]$Ndk)
    $prebuilt = Join-Path (Join-Path (Join-Path $Ndk 'toolchains') 'llvm') 'prebuilt'
    if (-not (Test-Path -LiteralPath $prebuilt)) { throw "NDK LLVM toolchain missing: $prebuilt" }
    $hostDir = Get-ChildItem -LiteralPath $prebuilt -Directory |
        Where-Object { $_.Name -like 'windows*' } |
        Sort-Object Name | Select-Object -First 1
    if (-not $hostDir) { throw "NDK Windows toolchain missing under $prebuilt" }
    $bin = Join-Path $hostDir.FullName 'bin'
    if (-not (Test-Path -LiteralPath $bin)) { throw "NDK toolchain bin missing: $bin" }
    return @{ Bin = $bin; Sysroot = (Join-Path $hostDir.FullName 'sysroot') }
}

function Resolve-ToolPath {
    param([string]$Override, [string]$DefaultPath, [string]$Label)
    $candidate = if ($Override) { $Override } else { $DefaultPath }
    if (-not (Test-Path -LiteralPath $candidate -PathType Leaf)) { throw "$Label not found: $candidate" }
    return (Resolve-Path -LiteralPath $candidate).Path
}

function Resolve-CommandPath {
    param([string]$Override, [string]$Name)
    if (-not $Override) { throw "$Name was not provided." }
    if (Test-Path -LiteralPath $Override -PathType Leaf) {
        return (Resolve-Path -LiteralPath $Override).Path
    }
    $command = Get-Command -Name $Override -ErrorAction SilentlyContinue
    if ($command) {
        if ($command.Path) { return $command.Path }
        if ($command.Source) { return $command.Source }
    }
    throw "$Name not found: $Override"
}

function Resolve-OptionalCMakeBin {
    param([string]$Sdk, [string]$Override)
    if ($Override) {
        if (-not (Test-Path -LiteralPath $Override -PathType Leaf)) { throw "cmake.exe not found: $Override" }
        return (Split-Path -Parent (Resolve-Path -LiteralPath $Override).Path)
    }
    $root = Join-Path $Sdk 'cmake'
    if (-not (Test-Path -LiteralPath $root)) { return $null }
    $candidates = Get-ChildItem -LiteralPath $root -Directory | Where-Object {
        Test-Path -LiteralPath (Join-Path (Join-Path $_.FullName 'bin') 'cmake.exe')
    }
    if (-not $candidates) { return $null }
    $chosen = $candidates |
        Sort-Object -Property @{ Expression = { $parsed = $null; if ([version]::TryParse($_.Name, [ref]$parsed)) { $parsed } else { [version]'0.0' } } } -Descending |
        Select-Object -First 1
    return (Join-Path $chosen.FullName 'bin')
}

function Resolve-CargoTargetDir {
    param([string]$Repo, [string]$Override)
    $srcTauri = Join-Path $Repo 'src-tauri'
    $raw = $Override
    if (-not $raw) { $raw = [Environment]::GetEnvironmentVariable('CARGO_TARGET_DIR', 'Process') }
    if (-not $raw) { return (Join-Path $srcTauri 'target') }
    if ([System.IO.Path]::IsPathRooted($raw)) { return [System.IO.Path]::GetFullPath($raw) }
    return [System.IO.Path]::GetFullPath((Join-Path $srcTauri $raw))
}

function Get-EnvSnapshot {
    param([string[]]$Names)
    $snapshot = @{}
    foreach ($name in $Names) {
        $snapshot[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
    }
    return $snapshot
}

function Restore-EnvSnapshot {
    param([hashtable]$Snapshot)
    foreach ($name in $Snapshot.Keys) {
        $saved = $Snapshot[$name]
        if ($null -eq $saved) {
            Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
        } else {
            [Environment]::SetEnvironmentVariable($name, $saved, 'Process')
        }
    }
}

function Invoke-Readelf {
    param([string]$Tool, [string[]]$Arguments, [string]$Path)
    $output = & $Tool @Arguments $Path 2>&1
    $code = $LASTEXITCODE
    if ($code -ne 0) {
        throw "llvm-readelf $($Arguments -join ' ') failed with exit code $code for $Path`n$($output -join "`n")"
    }
    return ($output -join "`n")
}

function Assert-Arm64Elf {
    param([string]$Readelf, [string]$Path, [string]$Label)
    $header = Invoke-Readelf -Tool $Readelf -Arguments @('-h') -Path $Path
    if ($header -notmatch 'Class:\s+ELF64') { throw "$Label is not an ELF64 file: $Path" }
    if ($header -notmatch 'Machine:\s+AArch64') { throw "$Label is not AArch64: $Path" }
}

function Assert-16KPageAlignment {
    param([string]$Readelf, [string]$Path)
    $loads = Invoke-Readelf -Tool $Readelf -Arguments @('-l', '-W') -Path $Path
    $loadSegments = @($loads -split "`r?`n" | Where-Object { $_ -match '^\s*LOAD\s' })
    if ($loadSegments.Count -eq 0) { throw "No LOAD segments reported for $Path" }
    foreach ($line in $loadSegments) {
        $tokens = @($line.Trim() -split '\s+')
        $rawAlign = $tokens[$tokens.Count - 1]
        if ($rawAlign -notmatch '^0x[0-9a-fA-F]+$') {
            throw "Unreadable LOAD alignment '$rawAlign' for $Path (line: $line)"
        }
        $align = [Convert]::ToInt64($rawAlign.Substring(2), 16)
        if ($align -lt $PageAlign -or (($align -band ($align - 1)) -ne 0)) {
            throw "LOAD alignment $rawAlign in $Path is not 16 KiB compatible (need >= 0x4000, power of two)"
        }
    }
}

function Assert-AndroidSymbol {
    param([string]$Nm, [string]$Path)
    $output = & $Nm '--defined-only' '--dynamic' $Path 2>&1
    $code = $LASTEXITCODE
    if ($code -ne 0) {
        throw "llvm-nm failed with exit code $code for $Path`n$($output -join "`n")"
    }
    $symbols = $output -join "`n"
    if ($symbols -notmatch "(?m)\b$([regex]::Escape($RequiredSymbol))\b") {
        throw "Android FFI symbol $RequiredSymbol is missing from $Path"
    }
}

function Stage-Library {
    param([string]$Source, [string]$Destination, [string]$FileName)
    if (-not (Test-Path -LiteralPath $Destination -PathType Container)) {
        New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    }
    $target = Join-Path $Destination $FileName
    $temporary = Join-Path $Destination (".$FileName.staging")
    Copy-Item -LiteralPath $Source -Destination $temporary -Force
    Move-Item -LiteralPath $temporary -Destination $target -Force
    $sourceHash = (Get-FileHash -LiteralPath $Source -Algorithm SHA256).Hash
    $targetHash = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash
    if ($sourceHash -ne $targetHash) { throw "Staged copy failed verification: $target" }
    return $target
}

function Expand-OrtRuntime {
    param([string]$Directory)
    New-Item -ItemType Directory -Path $Directory -Force | Out-Null
    $aar = Join-Path $Directory "onnxruntime-android-$OrtVersion.aar"
    if (-not (Test-Path -LiteralPath $aar -PathType Leaf)) {
        $url = "https://repo.maven.apache.org/maven2/com/microsoft/onnxruntime/onnxruntime-android/$OrtVersion/onnxruntime-android-$OrtVersion.aar"
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile "$aar.download"
        if ((Get-FileHash -LiteralPath "$aar.download" -Algorithm SHA256).Hash -ne $OrtAarSha256) {
            throw 'Downloaded ONNX Runtime AAR failed SHA-256 verification.'
        }
        Move-Item -LiteralPath "$aar.download" -Destination $aar -Force
    }
    if ((Get-FileHash -LiteralPath $aar -Algorithm SHA256).Hash -ne $OrtAarSha256) {
        throw "Cached ONNX Runtime AAR failed SHA-256 verification: $aar"
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($aar)
    try {
        $entry = $archive.GetEntry("jni/arm64-v8a/$OrtFileName")
        if (-not $entry) { throw "ARM64 $OrtFileName is missing from $aar" }
        $so = Join-Path $Directory $OrtFileName
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $so, $true)
        return $so
    } finally {
        $archive.Dispose()
    }
}

function Assert-NdkNotice {
    param([string]$NdkRoot, [string]$Name)
    $path = Join-Path $NdkRoot $Name
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "Android NDK '$Name' not found in the resolved NDK root: $path. Refusing to bundle an incomplete license set for libc++_shared.so."
    }
    $size = (Get-Item -LiteralPath $path).Length
    if ($size -le 0) {
        throw "Android NDK '$Name' is empty: $path. Refusing to bundle an empty license file."
    }
    return $path
}

if ($env:OS -ne 'Windows_NT') { throw 'build_voxsten_android.ps1 must run on Windows.' }

$RepoRoot = Resolve-Directory $RepoRoot 'Repository root'
$SrcTauri = Join-Path $RepoRoot 'src-tauri'
if (-not (Test-Path -LiteralPath (Join-Path $SrcTauri 'Cargo.toml') -PathType Leaf)) {
    throw "src-tauri/Cargo.toml not found under $RepoRoot"
}
$AndroidApp = Join-Path (Join-Path $RepoRoot 'flutter_app') 'android/app'
if (-not (Test-Path -LiteralPath $AndroidApp -PathType Container)) {
    throw "flutter_app/android/app not found under $RepoRoot"
}
$StageDir = Join-Path $AndroidApp 'src/main/jniLibs/arm64-v8a'
$NoticeAssetDir = Join-Path $AndroidApp 'src/main/assets/ndk-notices'

$Sdk = Resolve-SdkRoot $SdkRoot
$Ndk = Resolve-NdkRoot -Sdk $Sdk -Override $NdkRoot -Version $NdkVersion
$toolchain = Resolve-Toolchain $Ndk
$ClangPath = Resolve-ToolPath $Clang (Join-Path $toolchain.Bin 'clang.exe') 'clang.exe'
$LlvmArPath = Resolve-ToolPath $LlvmAr (Join-Path $toolchain.Bin 'llvm-ar.exe') 'llvm-ar.exe'
$LlvmRanlibPath = Resolve-ToolPath $LlvmRanlib (Join-Path $toolchain.Bin 'llvm-ranlib.exe') 'llvm-ranlib.exe'
$LlvmReadelfPath = Resolve-ToolPath $LlvmReadelf (Join-Path $toolchain.Bin 'llvm-readelf.exe') 'llvm-readelf.exe'
$LlvmNmPath = Resolve-ToolPath $LlvmNm (Join-Path $toolchain.Bin 'llvm-nm.exe') 'llvm-nm.exe'
$CargoExe = Resolve-CommandPath $Cargo 'cargo'
$RustupExe = Resolve-CommandPath $Rustup 'rustup'
$CMakeBin = Resolve-OptionalCMakeBin -Sdk $Sdk -Override $CMake
$TargetDir = Resolve-CargoTargetDir -Repo $RepoRoot -Override $CargoTargetDir
$OrtDir = Join-Path $TargetDir "onnxruntime-android-$OrtVersion-arm64"
$Artifact = Join-Path (Join-Path (Join-Path $TargetDir 'aarch64-linux-android') 'release') $LibraryFileName
$CxxShared = Join-Path (Join-Path (Join-Path (Join-Path $toolchain.Sysroot 'usr') 'lib') 'aarch64-linux-android') $CxxSharedFileName
# Ship the NDK's own license text from the very same resolved NDK root that
# provides libc++_shared.so above; never borrow notices from another SDK/NDK.
$NoticeSources = @($NoticeFileNames | ForEach-Object { Join-Path $Ndk $_ })

$targetRustflagsName = 'CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS'
$baseRustflags = [Environment]::GetEnvironmentVariable($targetRustflagsName, 'Process')
if (-not $baseRustflags) { $baseRustflags = [Environment]::GetEnvironmentVariable('RUSTFLAGS', 'Process') }
$RustFlags = (@(
    $baseRustflags,
    "-Clink-arg=--target=aarch64-linux-android$ApiLevel",
    '-Clink-arg=-Wl,-z,max-page-size=16384',
    '-Clink-arg=-Wl,-z,common-page-size=16384',
    '-Clink-arg=-Wl,--no-undefined'
) | Where-Object { $_ }) -join ' '

$EnvPlan = [ordered]@{
    'CC_aarch64-linux-android' = $ClangPath
    'CXX_aarch64-linux-android' = $ClangPath
    'CFLAGS_aarch64-linux-android' = "--target=aarch64-linux-android$ApiLevel"
    'CXXFLAGS_aarch64-linux-android' = "--target=aarch64-linux-android$ApiLevel"
    'AR_aarch64-linux-android' = $LlvmArPath
    'RANLIB_aarch64-linux-android' = $LlvmRanlibPath
    'CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER' = $ClangPath
    'CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS' = $RustFlags
    'ANDROID_NDK_HOME' = $Ndk
    'ANDROID_NDK_ROOT' = $Ndk
    'CARGO_TARGET_DIR' = $TargetDir
    'ORT_LIB_PATH' = $OrtDir
    'ORT_PREFER_DYNAMIC_LINK' = '1'
}
if ($CMakeBin) { $EnvPlan['PATH'] = "$CMakeBin;$env:PATH" }

$cargoArgs = @(
    'build',
    '--locked',
    '--target',
    'aarch64-linux-android',
    '--release',
    '--no-default-features',
    '--features',
    'flutter-bridge',
    '--lib'
)

$Plan = [ordered]@{
    target = 'aarch64-linux-android'
    apiLevel = $ApiLevel
    cargo = $CargoExe
    rustup = $RustupExe
    command = $cargoArgs
    workingDirectory = $SrcTauri
    env = $EnvPlan
    cargoTargetDir = $TargetDir
    artifact = $Artifact
    libcxxShared = $CxxShared
    stageDirectory = $StageDir
    noticeDirectory = $NoticeAssetDir
    notices = $NoticeSources
    cmakeBin = $CMakeBin
    pageAlignment = '0x4000'
    symbol = $RequiredSymbol
}

if ($PlanOnly) {
    $Plan | ConvertTo-Json -Depth 8
    return
}

# Fail closed before the expensive cargo build: the same NDK that supplies
# libc++_shared.so must also ship non-empty NOTICE and NOTICE.toolchain files.
$Notices = @()
foreach ($name in $NoticeFileNames) {
    $Notices += Assert-NdkNotice -NdkRoot $Ndk -Name $name
}

if (-not $SkipTargetCheck) {
    Push-Location -LiteralPath $SrcTauri
    try {
        $installed = & $RustupExe target list --installed 2>&1
        $rustupCode = $LASTEXITCODE
    } finally {
        Pop-Location
    }
    if ($rustupCode -ne 0) {
        throw "rustup target list --installed failed with exit code $rustupCode`n$($installed -join "`n")"
    }
    if (($installed -join "`n") -notmatch '(?m)^aarch64-linux-android\s*$') {
        throw 'Rust target aarch64-linux-android is not installed. Run `rustup target add aarch64-linux-android` yourself; this script never downloads toolchains.'
    }
}

$OrtRuntime = Expand-OrtRuntime -Directory $OrtDir
Assert-Arm64Elf -Readelf $LlvmReadelfPath -Path $OrtRuntime -Label 'ONNX Runtime'
Assert-16KPageAlignment -Readelf $LlvmReadelfPath -Path $OrtRuntime
$savedEnvironment = Get-EnvSnapshot -Names @($EnvPlan.Keys)
try {
    foreach ($name in $EnvPlan.Keys) {
        [Environment]::SetEnvironmentVariable($name, [string]$EnvPlan[$name], 'Process')
    }
    Push-Location -LiteralPath $SrcTauri
    try {
        & $CargoExe @cargoArgs
        $cargoCode = $LASTEXITCODE
        if ($cargoCode -ne 0) { throw "cargo build failed with exit code $cargoCode" }
    } finally {
        Pop-Location
    }
} finally {
    Restore-EnvSnapshot -Snapshot $savedEnvironment
}

if (-not (Test-Path -LiteralPath $Artifact -PathType Leaf)) {
    throw "cargo reported success but $Artifact is missing. Check CARGO_TARGET_DIR ($TargetDir)."
}
$artifactSize = (Get-Item -LiteralPath $Artifact).Length
if ($artifactSize -le 0) { throw "Built library is empty: $Artifact" }
if (-not (Test-Path -LiteralPath $CxxShared -PathType Leaf)) {
    throw "NDK libc++_shared.so not found: $CxxShared"
}

Assert-Arm64Elf -Readelf $LlvmReadelfPath -Path $Artifact -Label 'Rust JNI library'
Assert-16KPageAlignment -Readelf $LlvmReadelfPath -Path $Artifact
Assert-AndroidSymbol -Nm $LlvmNmPath -Path $Artifact
if ((Invoke-Readelf -Tool $LlvmReadelfPath -Arguments @('-d') -Path $Artifact) -notmatch '\(NEEDED\)[^\r\n]+\[libonnxruntime\.so\]') {
    throw "$Artifact does not declare a runtime dependency on $OrtFileName"
}
Assert-Arm64Elf -Readelf $LlvmReadelfPath -Path $CxxShared -Label 'NDK libc++_shared.so'

$stagedLibrary = Stage-Library -Source $Artifact -Destination $StageDir -FileName $LibraryFileName
$stagedOrt = Stage-Library -Source $OrtRuntime -Destination $StageDir -FileName $OrtFileName
$stagedCxxShared = Stage-Library -Source $CxxShared -Destination $StageDir -FileName $CxxSharedFileName
$stagedNotices = @()
foreach ($notice in $Notices) {
    $stagedNotices += Stage-Library -Source $notice -Destination $NoticeAssetDir -FileName (Split-Path -Leaf $notice)
}

Write-Host "Target: $TargetTriple"
Write-Host "Artifact: $Artifact ($artifactSize bytes)"
Write-Host "Verified: ELF64 AArch64, LOAD align >= 0x4000, $RequiredSymbol exported"
Write-Host "Staged: $stagedLibrary"
Write-Host "Staged: $stagedOrt"
Write-Host "Staged: $stagedCxxShared"

foreach ($stagedNotice in $stagedNotices) {
    Write-Host "Staged: $stagedNotice"
}