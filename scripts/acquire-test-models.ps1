param(
    [Parameter(Mandatory = $true)][switch]$AllowDownload,
    [string]$ModelDirectory = "$env:APPDATA/ru.gigaam.desktop/models"
)
$ErrorActionPreference = 'Stop'
if (-not $AllowDownload) { throw 'Explicit -AllowDownload required (227 MB)' }
$source = Get-Content -Raw (Join-Path $PSScriptRoot '../src-tauri/src/model_manager.rs')
$pattern = 'name: "([^"]+)",\s+url: "([^"]+)",\s+bytes: ([\d_]+),\s+sha256: "([a-f0-9]+)"'
$required = @('v3_e2e_ctc.int8.onnx', 'v3_e2e_ctc_vocab.txt', 'silero_vad.onnx')
$pins = [regex]::Matches($source, $pattern)
$artifacts = foreach ($name in $required) {
    $matchesForName = @($pins | Where-Object { $_.Groups[1].Value -ceq $name })
    if ($matchesForName.Count -ne 1) { throw "Expected exactly one pinned artifact for $name" }
    $matchesForName[0]
}
New-Item -ItemType Directory -Force $ModelDirectory | Out-Null
foreach ($artifact in $artifacts) {
    $name = $artifact.Groups[1].Value
    $path = Join-Path $ModelDirectory $name
    $hash = $artifact.Groups[4].Value
    if ((Test-Path $path) -and (Get-FileHash $path).Hash.ToLowerInvariant() -eq $hash) { continue }
    $partial = "$path.partial"
    Invoke-WebRequest -UseBasicParsing -Uri $artifact.Groups[2].Value -OutFile $partial
    if ((Get-Item $partial).Length -ne [long]($artifact.Groups[3].Value.Replace('_', ''))) { throw "Size mismatch: $name" }
    if ((Get-FileHash $partial).Hash.ToLowerInvariant() -ne $hash) { throw "Checksum mismatch: $name" }
    Move-Item -Force $partial $path
}
& "$PSScriptRoot/verify-models.ps1" -ModelDirectory $ModelDirectory
# The runtime requires this marker in addition to the verified model bytes.
Set-Content -LiteralPath (Join-Path $ModelDirectory '.verified') -Value 'verified' -Encoding Ascii
