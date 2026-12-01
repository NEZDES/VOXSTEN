# Run from the repository on Windows. Uses a fresh app-data root, never the user's library.
param([switch]$Install)
$ErrorActionPreference = 'Stop'
Set-Location (Resolve-Path (Join-Path $PSScriptRoot '..'))
$out = (Resolve-Path 'dist/voxsten').Path
$version = (Get-Content 'src-tauri/tauri.conf.json' -Raw | ConvertFrom-Json).version
$ascii = "voxsten-$version-windows-x64"
$newId = 'software.nzds.voxsten'
$oldId = 'com.voxtrace.desktop'
$root = Join-Path $out "qa-$([guid]::NewGuid().ToString('N'))"
$portable = Join-Path $root 'portable'
$profile = Join-Path $root 'profile'
$fresh = Join-Path $profile "data/$newId"
$legacy = Join-Path $profile "data/$oldId"
$evidence = Join-Path $root 'evidence'
$env:VOXSTEN_PROFILE_BASE = $profile
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-address=127.0.0.1 --remote-debugging-port=49317'
Remove-Item Env:WEBVIEW2_USER_DATA_FOLDER -ErrorAction SilentlyContinue
if (Get-Process -Name voxsten,voxtrace -ErrorAction SilentlyContinue |
    Where-Object { !$_.HasExited }) { throw 'Close VØXSTEN/VØXTRACE before QA.' }
if (Get-NetTCPConnection -LocalPort 49317 -State Listen -ErrorAction SilentlyContinue) { throw 'QA port in use.' }
New-Item -ItemType Directory -Path (Join-Path $fresh 'models'), $evidence -Force | Out-Null
Expand-Archive -LiteralPath (Join-Path $out "$ascii-portable.zip") -DestinationPath $portable
foreach ($name in @('v3_e2e_ctc.int8.onnx', 'v3_e2e_ctc_vocab.txt', 'silero_vad.onnx')) {
  Copy-Item -LiteralPath (Resolve-Path "src-tauri/target/native-test-models/$name") -Destination (Join-Path $fresh 'models')
}
Set-Content -LiteralPath (Join-Path $fresh 'models/.verified') -Value 'verified' -Encoding Ascii

function Smoke($exe, $mode, $data) {
  $p = Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -PassThru
  try {
    $deadline = (Get-Date).AddSeconds(35)
    do {
      if ($p.HasExited) { throw "Desktop exited before WebView2: $($p.ExitCode)" }
      try { $ready = Invoke-RestMethod -Uri 'http://127.0.0.1:49317/json/version' -TimeoutSec 2; break }
      catch { Start-Sleep -Milliseconds 350 }
    } while ((Get-Date) -lt $deadline)
    if (!$ready.webSocketDebuggerUrl) { throw 'Desktop WebView2 did not become ready.' }
    & node scripts/voxsten-smoke.mjs $mode $data $evidence
    if ($LASTEXITCODE -ne 0) { throw "Desktop smoke failed: $LASTEXITCODE" }
  } finally {
    if (!$p.HasExited) {
      $null = $p.CloseMainWindow()
      if (!$p.WaitForExit(5000)) {
        & taskkill.exe /PID $p.Id /T /F | Out-Null
        if (!$p.WaitForExit(5000)) { throw 'Desktop process did not exit after QA.' }
      }
    }
  }
}

Smoke (Join-Path $portable 'voxsten.exe') 'new' $fresh
# Convert only our disposable fixture to the predecessor's real layout, with the
# same SQLite/WebView formats. No files are moved during subsequent app startup.
Move-Item -LiteralPath $fresh -Destination $legacy
# Edge's WebView2 children may still hold this directory briefly after the
# host exits. Retry the atomic directory rename, not PowerShell's recursive move.
$deadline = (Get-Date).AddSeconds(25)
while ($true) {
  try {
    [IO.Directory]::Move((Join-Path $profile "local/$newId"), (Join-Path $profile "local/$oldId"))
    break
  } catch {
    if ($_.Exception.GetBaseException() -isnot [IO.IOException] -or (Get-Date) -ge $deadline) { throw }
    Start-Sleep -Milliseconds 250
  }
}
$upstream = Join-Path $profile 'data/ru.gigaam.desktop'
New-Item -ItemType Directory -Path $upstream | Out-Null
$sentinel = Join-Path $upstream 'untouched.txt'
Set-Content -LiteralPath $sentinel 'upstream sentinel'
$sentinelHash = (Get-FileHash -LiteralPath $sentinel).Hash
$exe = Join-Path $portable 'voxsten.exe'
Smoke $exe 'continuity' $legacy
if ((Test-Path -LiteralPath $fresh) -or (Test-Path -LiteralPath (Join-Path $profile "local/$newId"))) { throw 'Unexpected second profile' }
if ((Get-FileHash -LiteralPath $sentinel).Hash -ne $sentinelHash) { throw 'Upstream sentinel changed' }

if ($Install) {
  $hkcu = 'HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall'
  $hklm = 'HKLM:/Software/Microsoft/Windows/CurrentVersion/Uninstall'
  $hklm32 = 'HKLM:/Software/WOW6432Node/Microsoft/Windows/CurrentVersion/Uninstall'
  function Apps($base) { @(Get-ItemProperty "$base/*" -ErrorAction SilentlyContinue) }
  function IsVoxsten($app) { $app.DisplayName -match '^V[OØ]XSTEN( \(\d+\.\d+\.\d+\))?$' }
  function Neighbors {
    foreach ($base in @($hkcu, $hklm, $hklm32)) {
      Apps $base | Where-Object DisplayName -match 'GigaAM|V[OØ]XTRACE' | Sort-Object PSPath | Select-Object PSPath, DisplayName, DisplayVersion, InstallLocation, UninstallString
    }
  }
  if (@(foreach ($base in @($hkcu, $hklm, $hklm32)) { Apps $base | Where-Object { IsVoxsten $_ } }).Count) { throw 'Existing VØXSTEN install; refusing lifecycle QA.' }
  $before = @(Neighbors) | ConvertTo-Json -Compress
  $dir = Join-Path $root 'nsis-install'
  $setup = Join-Path $out "$ascii-setup.exe"
  $installResult = Start-Process -FilePath $setup -ArgumentList "/S /D=$dir" -Wait -PassThru
  if ($installResult.ExitCode -ne 0) { throw "NSIS installer exit: $($installResult.ExitCode)" }
  $uninstall = Join-Path $dir 'uninstall.exe'
  if (!(Test-Path -LiteralPath $uninstall)) { throw 'Expected uninstaller in isolated install directory' }
  try {
    $registration = @(Apps $hkcu | Where-Object { (IsVoxsten $_) -and ((($_.InstallLocation) -replace '"','') -eq $dir) })
    if ($registration.Count -ne 1 -or $registration[0].Publisher -ne 'NZDS/SOFTWARE') { throw 'Unexpected uninstall registration or publisher' }
    Smoke (Join-Path $dir 'voxsten.exe') 'continuity' $legacy
  } finally {
    $result = Start-Process -FilePath $uninstall -ArgumentList "/S _?=$dir" -Wait -PassThru
    if ($result.ExitCode -ne 0) { throw "NSIS uninstall exit: $($result.ExitCode)" }
  }
  if (@(Apps $hkcu | Where-Object { (IsVoxsten $_) -and ((($_.InstallLocation) -replace '"','') -eq $dir) }).Count -or (Test-Path -LiteralPath (Join-Path $dir 'voxsten.exe'))) { throw 'NSIS did not remove program and registration' }
  if (!(Test-Path -LiteralPath (Join-Path $legacy 'gigaam.sqlite3'))) { throw 'Uninstall removed fixture data' }
  if ((@(Neighbors) | ConvertTo-Json -Compress) -ne $before) { throw 'Neighbor install registrations changed' }
  Write-Output 'NSIS per-user install, publisher, installed runtime, uninstall, preserved library and unchanged neighbor registrations verified.'
}
Write-Output "Evidence: $evidence"
