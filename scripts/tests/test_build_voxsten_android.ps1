# Windows-only behavioral tests for scripts/build_voxsten_android.ps1.
# Run: pwsh -NoProfile -File scripts/tests/test_build_voxsten_android.ps1
#
# Fake cargo/readelf/nm/rustup and a synthetic SDK/NDK tree keep this suite
# free of a real NDK build, device access, downloads and signing.
$ErrorActionPreference = 'Stop'

if ($env:OS -ne 'Windows_NT') { throw 'test_build_voxsten_android.ps1 is Windows-only.' }

$script:ScriptPath = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\build_voxsten_android.ps1')).Path
$script:Failures = 0
$script:EnvironmentNames = @(
    'CC_aarch64-linux-android',
    'CXX_aarch64-linux-android',
    'CFLAGS_aarch64-linux-android',
    'CXXFLAGS_aarch64-linux-android',
    'AR_aarch64-linux-android',
    'RANLIB_aarch64-linux-android',
    'CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER',
    'CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS',
    'ANDROID_NDK_HOME',
    'ANDROID_NDK_ROOT',
    'CARGO_TARGET_DIR',
    'FAKE_CARGO_EXIT',
    'FAKE_READELF_MODE',
    'FAKE_NM_MODE'
)
$script:SavedEnvironment = @{}
foreach ($name in $script:EnvironmentNames) {
    $script:SavedEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
}

function Assert-True {
    param([bool]$Condition, [string]$Message)
    if ($Condition) {
        Write-Host "ok: $Message"
    } else {
        $script:Failures++
        Write-Host "FAIL: $Message" -ForegroundColor Red
    }
}

function Assert-Equal {
    param($Expected, $Actual, [string]$Message)
    Assert-True ($Expected -eq $Actual) "$Message (expected '$Expected', got '$Actual')"
}

function Write-Fake {
    param([string]$Path, [string]$Body)
    Set-Content -LiteralPath $Path -Value $Body -Encoding Ascii
}

# Mock the pinned download and its digest; use real ZIP extraction and staging.
function Invoke-WebRequest {
    param([switch]$UseBasicParsing, [string]$Uri, [string]$OutFile)
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::Open($OutFile, 'Create')
    try {
        $writer = [IO.StreamWriter]::new($zip.CreateEntry('jni/arm64-v8a/libonnxruntime.so').Open())
        try { $writer.Write('fake ONNX Runtime ELF') } finally { $writer.Dispose() }
    } finally { $zip.Dispose() }
}

function Get-FileHash {
    param([string]$LiteralPath, [string]$Algorithm)
    if ($LiteralPath -match 'onnxruntime-android-1\.27\.0\.aar(?:\.download)?$') {
        return @{ Hash = '077dec5e2d821234c7dc0aba584bec8f999854b546c754cab93a90741c56fbeb' }
    }
    Microsoft.PowerShell.Utility\Get-FileHash -LiteralPath $LiteralPath -Algorithm $Algorithm
}

function New-FakeFixture {
    $root = Join-Path ([IO.Path]::GetTempPath()) ('voxsten-android-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $root | Out-Null
    $root = (Resolve-Path -LiteralPath $root).Path
    $repo = Join-Path $root 'repo'
    $sdk = Join-Path $root 'sdk'
    $ndk = Join-Path $sdk 'ndk/28.2.13676358'
    $toolchain = Join-Path $ndk 'toolchains/llvm/prebuilt/windows-x86_64'
    $bin = Join-Path $toolchain 'bin'
    $sysrootLib = Join-Path $toolchain 'sysroot/usr/lib/aarch64-linux-android'
    $fakes = Join-Path $root 'fakes'
    $cmakeBin = Join-Path $sdk 'cmake/3.22.1/bin'

    $directories = @(
        (Join-Path $repo 'src-tauri'),
        (Join-Path $repo 'flutter_app/android/app/src/main/jniLibs/x86_64'),
        $bin,
        $sysrootLib,
        $fakes,
        $cmakeBin
    )
    foreach ($directory in $directories) {
        New-Item -ItemType Directory -Force -Path $directory | Out-Null
    }

    Set-Content -LiteralPath (Join-Path $repo 'src-tauri/Cargo.toml') -Value '' -NoNewline
    Set-Content -LiteralPath (Join-Path $ndk 'source.properties') -Value 'Pkg.Revision = 28.2.13676358'
    Set-Content -LiteralPath (Join-Path $sysrootLib 'libc++_shared.so') -Value 'fake-libcxx' -NoNewline
    Set-Content -LiteralPath (Join-Path $repo 'flutter_app/android/app/src/main/jniLibs/x86_64/libgigaam_desktop_lib.so') -Value 'x86_64-sentinel' -NoNewline
    Set-Content -LiteralPath (Join-Path $cmakeBin 'cmake.exe') -Value '' -NoNewline
    Set-Content -LiteralPath (Join-Path $ndk 'NOTICE') -Value 'fake-ndk-NOTICE original bytes' -NoNewline
    Set-Content -LiteralPath (Join-Path $ndk 'NOTICE.toolchain') -Value 'fake-ndk-NOTICE.toolchain original bytes' -NoNewline

    $cargo = Join-Path $fakes 'cargo.cmd'
    Write-Fake $cargo @'
@echo off
if "%FAKE_CARGO_EXIT%"=="0" goto build
if "%FAKE_CARGO_EXIT%"=="" goto build
exit /b %FAKE_CARGO_EXIT%
:build
set "OUT=%CARGO_TARGET_DIR%\aarch64-linux-android\release"
if not exist "%OUT%" mkdir "%OUT%"
> "%OUT%\libgigaam_desktop_lib.so" echo fake-arm64-elf
> "%OUT%\build-env.txt" echo CC=%CC_aarch64-linux-android%
>> "%OUT%\build-env.txt" echo CXX=%CXX_aarch64-linux-android%
>> "%OUT%\build-env.txt" echo AR=%AR_aarch64-linux-android%
>> "%OUT%\build-env.txt" echo LINKER=%CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER%
>> "%OUT%\build-env.txt" echo RUSTFLAGS=%CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS%
>> "%OUT%\build-env.txt" echo NDK=%ANDROID_NDK_HOME%
exit /b 0
'@

    $readelf = Join-Path $fakes 'llvm-readelf.cmd'
    Write-Fake $readelf @'
@echo off
if "%1"=="-h" goto header
if "%1"=="-d" goto dynamic
if "%FAKE_READELF_MODE%"=="badalign" goto badalign
echo   Type           Offset   VirtAddr           PhysAddr           FileSiz  MemSiz   Flg Align
echo   LOAD           0x000000 0x0000000000000000 0x0000000000000000 0x001000 0x001000 R   0x4000
exit /b 0
:header
if "%FAKE_READELF_MODE%"=="notelf" goto notelf
echo Class:                             ELF64
echo Machine:                           AArch64
exit /b 0
:dynamic
echo 0x0000000000000001 ^(NEEDED^) Shared library: [libonnxruntime.so]
exit /b 0
:notelf
echo Class:                             ELF64
echo Machine:                           Advanced Micro Devices X86-64
exit /b 0
:badalign
echo   Type           Offset   VirtAddr           PhysAddr           FileSiz  MemSiz   Flg Align
echo   LOAD           0x000000 0x0000000000000000 0x0000000000000000 0x001000 0x001000 R   0x1000
exit /b 0
'@

    $nm = Join-Path $fakes 'llvm-nm.cmd'
    Write-Fake $nm @'
@echo off
if /I "%FAKE_NM_MODE%"=="missing" goto missing
echo 0000000000001234 T voxsten_service_create_android
exit /b 0
:missing
echo 0000000000001234 T voxsten_something_else
exit /b 0
'@

    $rustup = Join-Path $fakes 'rustup.cmd'
    Write-Fake $rustup @'
@echo off
echo aarch64-linux-android
exit /b 0
'@

    $clang = Join-Path $fakes 'clang.cmd'
    $llvmAr = Join-Path $fakes 'llvm-ar.cmd'
    $llvmRanlib = Join-Path $fakes 'llvm-ranlib.cmd'
    foreach ($tool in @($clang, $llvmAr, $llvmRanlib)) {
        Write-Fake $tool ('@echo off' + "`r`nexit /b 0")
    }

    Clear-Environment

    return [pscustomobject]@{
        Root = $root
        Repo = $repo
        Sdk = $sdk
        Ndk = $ndk
        Cargo = $cargo
        Rustup = $rustup
        Clang = $clang
        LlvmAr = $llvmAr
        LlvmRanlib = $llvmRanlib
        Readelf = $readelf
        Nm = $nm
        CxxShared = (Join-Path $sysrootLib 'libc++_shared.so')
        StageDir = (Join-Path $repo 'flutter_app/android/app/src/main/jniLibs/arm64-v8a')
        ExternalTarget = (Join-Path $root 'external-target')
    }
}

function Invoke-Build {
    param([pscustomobject]$Fixture, [hashtable]$Extra = @{})
    $parameters = @{
        RepoRoot = $Fixture.Repo
        SdkRoot = $Fixture.Sdk
        NdkRoot = $Fixture.Ndk
        Cargo = $Fixture.Cargo
        Rustup = $Fixture.Rustup
        Clang = $Fixture.Clang
        LlvmAr = $Fixture.LlvmAr
        LlvmRanlib = $Fixture.LlvmRanlib
        LlvmReadelf = $Fixture.Readelf
        LlvmNm = $Fixture.Nm
    }
    foreach ($key in $Extra.Keys) { $parameters[$key] = $Extra[$key] }
    & $script:ScriptPath @parameters
}

function Invoke-ExpectFailure {
    param([pscustomobject]$Fixture, [hashtable]$Extra, [string]$Needle, [string]$Message)
    $failed = $false
    $detail = ''
    try {
        $null = Invoke-Build -Fixture $Fixture -Extra $Extra
    } catch {
        $failed = $true
        $detail = "$_"
    }
    Assert-True $failed "$Message (expected a failure)"
    if ($failed) {
        Assert-True ($detail -match [regex]::Escape($Needle)) "$Message (message mentions '$Needle'; got: $detail)"
    }
}

function Clear-Environment {
    foreach ($name in $script:EnvironmentNames) {
        Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
    }
}

function Remove-Fixture {
    param([pscustomobject]$Fixture)
    if (Test-Path -LiteralPath $Fixture.Root) {
        Remove-Item -LiteralPath $Fixture.Root -Recurse -Force -ErrorAction SilentlyContinue
    }
    Clear-Environment
}

function Test-PlanOnlyResolvesAndroidBuild {
    $fixture = New-FakeFixture
    try {
        ${env:CC_aarch64-linux-android} = 'keep-cc'
        try {
            $plan = (Invoke-Build -Fixture $fixture -Extra @{ PlanOnly = $true } | Out-String) | ConvertFrom-Json
            Assert-True ($plan.command -contains '--locked') 'plan carries --locked'
            Assert-True ($plan.command -contains '--no-default-features') 'plan disables default features'
            Assert-True ($plan.command -contains 'flutter-bridge') 'plan enables flutter-bridge'
            Assert-True ($plan.command -contains '--lib') 'plan builds the library only'
            Assert-Equal 'aarch64-linux-android' $plan.target 'plan targets ARM64 Android'
            Assert-True ($plan.env.'CC_aarch64-linux-android' -eq $fixture.Clang) 'plan points CC at clang.exe'
            Assert-True ($plan.env.'CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER' -eq $fixture.Clang) 'plan points the linker at clang.exe'
            Assert-True ($plan.env.'CFLAGS_aarch64-linux-android' -match '--target=aarch64-linux-android24') 'plan passes API 24 to clang'
            Assert-True ($plan.env.'CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS' -match 'max-page-size=16384') 'plan carries the 16 KiB linker flag'
            Assert-True ($plan.env.ANDROID_NDK_HOME -eq $fixture.Ndk) 'plan exposes the resolved NDK to C/C++ build scripts'
            Assert-True ($plan.stageDirectory -match 'jniLibs\\arm64-v8a$') 'plan stages into jniLibs/arm64-v8a'
            Assert-True ($plan.cmakeBin -eq (Join-Path $fixture.Sdk 'cmake/3.22.1/bin')) 'plan finds SDK CMake'
            Assert-Equal 'keep-cc' ${env:CC_aarch64-linux-android} 'plan leaves caller environment untouched'
            Assert-True (-not (Test-Path -LiteralPath $fixture.StageDir)) 'plan writes nothing'
        } finally {
            [Environment]::SetEnvironmentVariable('CC_aarch64-linux-android', $null, 'Process')
        }
    } finally {
        Remove-Fixture $fixture
    }
}

function Test-SuccessStagesVerifiedLibraries {
    $fixture = New-FakeFixture
    try {
        ${env:CC_aarch64-linux-android} = 'keep-cc'
        ${env:CXX_aarch64-linux-android} = 'keep-cxx'
        $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS = '-Ckeep-target=1'
        $oldPath = $env:PATH
        try {
            $null = Invoke-Build -Fixture $fixture
            Assert-True (Test-Path -LiteralPath (Join-Path $fixture.StageDir 'libgigaam_desktop_lib.so')) 'stages the Rust JNI library'
            Assert-True (Test-Path -LiteralPath (Join-Path $fixture.StageDir 'libc++_shared.so')) 'stages NDK libc++_shared.so'
            Assert-Equal 'fake ONNX Runtime ELF' (Get-Content -Raw -LiteralPath (Join-Path $fixture.StageDir 'libonnxruntime.so')) 'stages ARM64 ONNX Runtime from the pinned AAR'
            Assert-True (Test-Path -LiteralPath (Join-Path $fixture.Repo 'flutter_app/android/app/src/main/jniLibs/x86_64/libgigaam_desktop_lib.so')) 'leaves other ABIs untouched'
            $buildEnv = Get-Content -LiteralPath (Join-Path $fixture.Repo 'src-tauri/target/aarch64-linux-android/release/build-env.txt') -Raw
            Assert-True ($buildEnv -match [regex]::Escape("CC=$($fixture.Clang)")) 'build runs with the x-target C compiler'
            Assert-True ($buildEnv -match [regex]::Escape("LINKER=$($fixture.Clang)")) 'build links with the NDK clang'
            Assert-True ($buildEnv -match 'RUSTFLAGS=.*max-page-size=16384') 'build links with 16 KiB pages'
            Assert-True ($buildEnv -match [regex]::Escape("NDK=$($fixture.Ndk)")) 'build exposes the resolved NDK'
            Assert-Equal 'keep-cc' ${env:CC_aarch64-linux-android} 'restores CC after success'
            Assert-Equal 'keep-cxx' ${env:CXX_aarch64-linux-android} 'restores CXX after success'
            Assert-Equal '-Ckeep-target=1' $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS 'restores caller Rust flags after success'
            Assert-Equal $oldPath $env:PATH 'restores PATH after adding SDK CMake'
        } finally {
            Clear-Environment
        }
    } finally {
        Remove-Fixture $fixture
    }
}

function Test-CargoFailureRestoresEnvironmentAndDoesNotStage {
    $fixture = New-FakeFixture
    try {
        Remove-Item -LiteralPath Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
        ${env:CC_aarch64-linux-android} = 'keep-cc'
        $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS = '-Ckeep-target=1'
        $env:FAKE_CARGO_EXIT = '7'
        try {
            Invoke-ExpectFailure -Fixture $fixture -Extra @{} -Needle 'cargo build failed' -Message 'cargo failure aborts the build'
            Assert-True (-not (Test-Path -LiteralPath (Join-Path $fixture.StageDir 'libgigaam_desktop_lib.so'))) 'failed build stages nothing'
            Assert-Equal 'keep-cc' ${env:CC_aarch64-linux-android} 'restores CC after failure'
            Assert-Equal '-Ckeep-target=1' $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS 'restores Rust flags after failure'
            Assert-True ($null -eq [Environment]::GetEnvironmentVariable('CARGO_TARGET_DIR', 'Process')) 'restores an unset CARGO_TARGET_DIR'
        } finally {
            Clear-Environment
        }
    } finally {
        Remove-Fixture $fixture
    }
}

function Test-AlignmentAndSymbolChecksGateStaging {
    $fixture = New-FakeFixture
    try {
        $env:FAKE_READELF_MODE = 'badalign'
        try {
            Invoke-ExpectFailure -Fixture $fixture -Extra @{} -Needle 'not 16 KiB compatible' -Message '16 KiB LOAD alignment is enforced'
        } finally {
            [Environment]::SetEnvironmentVariable('FAKE_READELF_MODE', $null, 'Process')
        }
        Assert-True (-not (Test-Path -LiteralPath (Join-Path $fixture.StageDir 'libgigaam_desktop_lib.so'))) 'bad alignment stages nothing'

        $env:FAKE_NM_MODE = 'missing'
        try {
            Invoke-ExpectFailure -Fixture $fixture -Extra @{} -Needle 'voxsten_service_create_android is missing' -Message 'the Android FFI symbol is enforced'
        } finally {
            [Environment]::SetEnvironmentVariable('FAKE_NM_MODE', $null, 'Process')
        }
        Assert-True (-not (Test-Path -LiteralPath (Join-Path $fixture.StageDir 'libgigaam_desktop_lib.so'))) 'missing symbol stages nothing'
    } finally {
        Remove-Fixture $fixture
    }
}

function Test-CallerCargoTargetDirIsHonored {
    $fixture = New-FakeFixture
    try {
        $env:CARGO_TARGET_DIR = $fixture.ExternalTarget
        try {
            $null = Invoke-Build -Fixture $fixture
            $artifact = Join-Path $fixture.ExternalTarget 'aarch64-linux-android/release/libgigaam_desktop_lib.so'
            Assert-True (Test-Path -LiteralPath $artifact) 'builds into the caller CARGO_TARGET_DIR'
            Assert-True (Test-Path -LiteralPath (Join-Path $fixture.StageDir 'libgigaam_desktop_lib.so')) 'stages from the caller CARGO_TARGET_DIR'
            Assert-Equal $fixture.ExternalTarget $env:CARGO_TARGET_DIR 'restores the caller CARGO_TARGET_DIR'
        } finally {
            Clear-Environment
        }
    } finally {
        Remove-Fixture $fixture
    }
}

function Test-MissingSdkFailsClearly {
    $fixture = New-FakeFixture
    $savedAndroidHome = $env:ANDROID_HOME
    $savedAndroidSdkRoot = $env:ANDROID_SDK_ROOT
    try {
        [Environment]::SetEnvironmentVariable('ANDROID_HOME', $null, 'Process')
        [Environment]::SetEnvironmentVariable('ANDROID_SDK_ROOT', $null, 'Process')
        Invoke-ExpectFailure -Fixture $fixture -Extra @{ SdkRoot = '' } -Needle 'Android SDK not found' -Message 'missing SDK fails with guidance'
        Assert-True (-not (Test-Path -LiteralPath $fixture.StageDir)) 'missing SDK writes nothing'
    } finally {
        [Environment]::SetEnvironmentVariable('ANDROID_HOME', $savedAndroidHome, 'Process')
        [Environment]::SetEnvironmentVariable('ANDROID_SDK_ROOT', $savedAndroidSdkRoot, 'Process')
        Remove-Fixture $fixture
    }
}

Test-PlanOnlyResolvesAndroidBuild
Test-SuccessStagesVerifiedLibraries
Test-CargoFailureRestoresEnvironmentAndDoesNotStage
Test-AlignmentAndSymbolChecksGateStaging
Test-CallerCargoTargetDirIsHonored
Test-MissingSdkFailsClearly

foreach ($name in $script:SavedEnvironment.Keys) {
    [Environment]::SetEnvironmentVariable($name, $script:SavedEnvironment[$name], 'Process')
}

if ($script:Failures -gt 0) {
    Write-Host "$($script:Failures) assertion(s) failed."
    exit 1
}
Write-Host 'All build_voxsten_android.ps1 tests passed.'
exit 0