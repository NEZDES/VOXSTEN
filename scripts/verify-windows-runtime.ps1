# Exercise the native service from an extracted or installed package, without live user data.
param(
    [Parameter(Mandatory)][string]$Package,
    [Parameter(Mandatory)][string]$Wav,
    [Parameter(Mandatory)][string]$QaRoot,
    [ValidateSet('cpu','fallback','cuda','directml','install-cuda','sidecar','sidecar-transcribe')][string]$Mode = 'cpu'
)
$ErrorActionPreference = 'Stop'
$Package = (Resolve-Path -LiteralPath $Package).Path
$Wav = (Resolve-Path -LiteralPath $Wav).Path
$QaRoot = (Resolve-Path -LiteralPath $QaRoot).Path
$exe = Join-Path $Package 'runtime-qa.exe'
if (Test-Path -LiteralPath $exe) { throw 'Refusing to replace an existing harness' }
$source = @'
using System;
using System.IO;
using System.Text;
using System.Runtime.InteropServices;
public class RuntimeQa {
  [DllImport("kernel32.dll", SetLastError=true)] public static extern bool SetDefaultDllDirectories(uint flags);
  [DllImport("gigaam_desktop_lib.dll", CallingConvention=CallingConvention.Cdecl)] public static extern uint voxsten_abi_version();
  [DllImport("gigaam_desktop_lib.dll", CallingConvention=CallingConvention.Cdecl)] public static extern IntPtr voxsten_service_create(IntPtr hwnd, IntPtr events, out IntPtr err);
  [DllImport("gigaam_desktop_lib.dll", CallingConvention=CallingConvention.Cdecl)] public static extern IntPtr voxsten_service_call_sync(IntPtr svc, byte[] method, byte[] data);
  [DllImport("gigaam_desktop_lib.dll", CallingConvention=CallingConvention.Cdecl)] public static extern void voxsten_string_free(IntPtr p);
  [DllImport("gigaam_desktop_lib.dll", CallingConvention=CallingConvention.Cdecl)] public static extern void voxsten_service_destroy(IntPtr svc);

  const string Token = "@@QA@@";
  static readonly UTF8Encoding Utf8 = new UTF8Encoding(false);

  static string Take(IntPtr p) {
    if (p == IntPtr.Zero) return null;
    try {
      int n = 0;
      while (Marshal.ReadByte(p, n) != 0) n++;
      var b = new byte[n];
      Marshal.Copy(p, b, 0, n);
      return Utf8.GetString(b);
    } finally { voxsten_string_free(p); }
  }

  static string Quote(string s) {
    if (s == null) return "null";
    var sb = new StringBuilder("\"");
    foreach (char c in s) {
      switch (c) {
        case '"': sb.Append("\\\""); break;
        case '\\': sb.Append("\\\\"); break;
        case '\n': sb.Append("\\n"); break;
        case '\r': sb.Append("\\r"); break;
        case '\t': sb.Append("\\t"); break;
        default:
          if (c < ' ') sb.Append("\\u").Append(((int)c).ToString("x4"));
          else sb.Append(c);
          break;
      }
    }
    return sb.Append('"').ToString();
  }

  static void Emit(TextWriter w, string json) {
    w.WriteLine(Token + Convert.ToBase64String(Utf8.GetBytes(json)));
  }

  // JSON-RPC worker: runs as <Package>/runtime-qa.exe so the native core's
  // GetModuleFileNameW(NULL) reports this package directory as current_exe and
  // prepare_cuda() finds onnxruntime_providers_cuda.dll next to it. Holds one
  // service (state persists across calls) and answers one request per stdin line:
  //   base64(method) TAB base64(json-params)
  // Each response is one line: "@@QA@@" + base64(c-abi-json).
  public static int Main(string[] args) {
    var w = new StreamWriter(Console.OpenStandardOutput(), Utf8);
    w.AutoFlush = true;
    var r = new StreamReader(Console.OpenStandardInput(), Utf8);
    string originalPath = Environment.GetEnvironmentVariable("PATH") ?? "";
    string sysroot = Environment.GetEnvironmentVariable("SystemRoot") ?? "C:\\Windows";
    // Restrict dependent-DLL lookup to System32 while the native core loads,
    // exactly as the retired in-process harness did; PATH is restored after so
    // the sidecar can still discover the user's Python launcher.
    Environment.SetEnvironmentVariable("PATH", sysroot + "\\System32;" + sysroot);
    if (!SetDefaultDllDirectories(0x800)) { Emit(w, "{\"ok\":false,\"error\":\"Cannot restrict dependent DLL lookup\"}"); return 2; }
    uint abi = 0;
    IntPtr svc = IntPtr.Zero;
    try {
      abi = voxsten_abi_version();
      IntPtr err = IntPtr.Zero;
      svc = voxsten_service_create(IntPtr.Zero, IntPtr.Zero, out err);
      if (svc == IntPtr.Zero) { Emit(w, "{\"ok\":false,\"error\":" + Quote(Take(err)) + "}"); return 3; }
    } catch (Exception ex) {
      Emit(w, "{\"ok\":false,\"error\":" + Quote(ex.Message) + "}");
      return 4;
    }
    Environment.SetEnvironmentVariable("PATH", originalPath);
    Emit(w, "{\"ok\":true,\"abi\":" + abi + "}");
    try {
      string line;
      while ((line = r.ReadLine()) != null) {
        if (line.Length == 0) continue;
        int tab = line.IndexOf('\t');
        string m64 = tab >= 0 ? line.Substring(0, tab) : line;
        string p64 = tab >= 0 ? line.Substring(tab + 1) : "";
        string method, json;
        try {
          method = Utf8.GetString(Convert.FromBase64String(m64));
          json = p64.Length == 0 ? "{}" : Utf8.GetString(Convert.FromBase64String(p64));
        } catch (Exception ex) {
          Emit(w, "{\"ok\":false,\"error\":" + Quote("bad request: " + ex.Message) + "}");
          continue;
        }
        var mb = Utf8.GetBytes(method + "\0");
        var pb = Utf8.GetBytes(json + "\0");
        string res = Take(voxsten_service_call_sync(svc, mb, pb));
        Emit(w, string.IsNullOrEmpty(res) ? "{\"ok\":false,\"error\":\"null C ABI response\"}" : res);
      }
    } finally { voxsten_service_destroy(svc); }
    return 0;
  }
}
'@
# The harness MUST run as a real <Package>/runtime-qa.exe process (not in this
# pwsh process): prepare_cuda() locates the CUDA provider DLLs via
# std::env::current_exe(), so the calls have to execute with current_exe inside
# the package, beside gigaam_desktop_lib.dll and the provider DLLs. An absolute
# native core path is baked in; neither this script nor PowerShell ships in app.
$dll = (Join-Path $Package 'gigaam_desktop_lib.dll').Replace('"','""')
$source = $source.Replace('"gigaam_desktop_lib.dll"', ('@"' + $dll + '"'))
$env:VOXSTEN_PROFILE_BASE = $QaRoot
$env:VOXSTEN_REQUIRE_ISOLATED_PROFILE = '1'
$env:VOXSTEN_TEST_KEYRING = '1'
$env:VOXSTEN_SIMULATE_NO_GPU = ''
if (!(Test-Path -LiteralPath "$Package\models\essential\v3_e2e_ctc.int8.onnx")) { throw 'Essential payload missing' }
Add-Type -TypeDefinition $source -OutputAssembly $exe -OutputType ConsoleApplication -IgnoreWarnings
$qaToken = '@@QA@@'
$psi = New-Object System.Diagnostics.ProcessStartInfo
$psi.FileName = $exe
$psi.WorkingDirectory = $Package
$psi.UseShellExecute = $false
$psi.RedirectStandardInput = $true
$psi.RedirectStandardOutput = $true
$psi.RedirectStandardError = $false
$psi.CreateNoWindow = $true
$proc = [System.Diagnostics.Process]::Start($psi)
function Read-Qa {
    while ($true) {
        $line = $proc.StandardOutput.ReadLine()
        if ($null -eq $line) {
            $code = if ($proc.HasExited) { $proc.ExitCode } else { 'unknown' }
            throw "runtime-qa.exe terminated without a reply (exit $code)"
        }
        if ($line.StartsWith($qaToken, [StringComparison]::Ordinal)) {
            return ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($line.Substring($qaToken.Length))))
        }
    }
}
$hello = Read-Qa | ConvertFrom-Json
if (!$hello.ok) { throw "runtime-qa.exe init failed: $($hello.error)" }
$abi = $hello.abi
if ($abi -ne 1) { throw "Unexpected C ABI $abi" }
function Invoke-Core([string]$method, [hashtable]$params = @{}) {
    $json = ConvertTo-Json -InputObject $params -Depth 12 -Compress
    if ($null -eq $json) { $json = '{}' }
    $req = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($method)) + "`t" + [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($json))
    $proc.StandardInput.WriteLine($req)
    $proc.StandardInput.Flush()
    $res = Read-Qa | ConvertFrom-Json
    if (!$res.ok) { throw "$method failed: $($res.error | ConvertTo-Json -Compress)" }
    $res.result
}
try {
    $paths = Invoke-Core 'get_app_paths'
    $data = [IO.Path]::GetFullPath($paths.data_dir)
    if (!$paths.isolated -or !$data.StartsWith($QaRoot.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Non-isolated profile' }
    $config = @{ mode='cpu_only'; preferred_gpu='auto'; capture_profile_on_first_run=$true }
    switch ($Mode) {
        'cuda' { $config.mode='gpu_only'; $config.preferred_gpu='cuda' }
        'directml' { $config.mode='gpu_only'; $config.preferred_gpu='direct_ml' }
        'fallback' { $config.mode='auto'; $config.preferred_gpu='cuda' }
    }
    $null = Invoke-Core 'set_device_config' @{config=$config}
    if ($Mode -eq 'install-cuda') {
        Invoke-Core 'install_cuda_runtime' | ConvertTo-Json -Depth 8
        return
    }
    if ($Mode -in @('sidecar','sidecar-transcribe')) {
        # The harness process restores the user PATH after loading the native
        # core, so the Python launcher is discoverable while DLL lookup stays
        # restricted by SetDefaultDllDirectories.
        $installed = Invoke-Core 'install_asr_sidecar'
        $status = Invoke-Core 'get_sidecar_status'
        if (!$installed.installed -or !$installed.running -or !$status.running -or @($status.providers).Count -eq 0) {
            throw "Sidecar did not pass authenticated health verification: $($status | ConvertTo-Json -Depth 8 -Compress)"
        }
        if ($Mode -eq 'sidecar') {
            [ordered]@{ mode=$Mode; installed=$installed; status=$status } | ConvertTo-Json -Depth 10
            return
        }

        $variant = 'v3_e2e_rnnt.fp32'
        $catalog = Invoke-Core 'list_asr_models'
        $selected = @($catalog.variants | Where-Object id -eq $variant)
        if (!$selected -or !$selected[0].installed) {
            $null = Invoke-Core 'download_model' @{ variant=$variant }
            $until = (Get-Date).AddMinutes(10)
            do {
                Start-Sleep -Seconds 1
                $download = Invoke-Core 'model_status'
                if ($download.error) { throw "RNNT model download failed: $($download.error)" }
                $catalog = Invoke-Core 'list_asr_models'
                $selected = @($catalog.variants | Where-Object id -eq $variant)
            } until (($selected -and $selected[0].installed) -or (Get-Date) -gt $until)
        }
        if (!$selected -or !$selected[0].installed) { throw 'RNNT model download timed out' }
        $null = Invoke-Core 'select_asr_model' @{ variant=$variant }

        $id = (Invoke-Core 'enqueue_files' @{ paths=@($Wav) }).id
        $null = Invoke-Core 'start_transcription' @{ id=$id }
        $until = (Get-Date).AddMinutes(10)
        do {
            Start-Sleep -Milliseconds 300
            $items = @(Invoke-Core 'list_history' | Where-Object id -eq $id)
            $terminal = $items | Where-Object { $_.status -in @('completed','failed','error','cancelled') }
        } until ($terminal -or (Get-Date) -gt $until)
        if (!$terminal -or $terminal.status -ne 'completed') {
            throw "Sidecar ASR failed or timed out: $($items | ConvertTo-Json -Depth 8 -Compress)"
        }
        $segments = @(Invoke-Core 'get_segments' @{ id=$id })
        $text = ($segments.text -join ' ').Trim()
        $telemetry = Invoke-Core 'get_transcription_telemetry' @{ id=$id }
        $status = Invoke-Core 'get_sidecar_status'
        [ordered]@{ mode=$Mode; status=$status; transcription=$text; telemetry=$telemetry } | ConvertTo-Json -Depth 12
        if (!$text) { throw 'Sidecar ASR returned empty text' }
        if ($telemetry.backend -ne 'onnx-asr-sidecar' -or !$status.running) { throw 'Missing real sidecar execution evidence' }
        return
    }
    $modelDir = Invoke-Core 'model_directory'
    if (!(Test-Path -LiteralPath (Join-Path $modelDir 'v3_e2e_ctc.int8.onnx'))) {
        New-Item -ItemType Directory -Force -Path $modelDir | Out-Null
        Copy-Item -LiteralPath (Get-ChildItem -LiteralPath "$Package\models\essential" -File).FullName -Destination $modelDir
        Set-Content -LiteralPath (Join-Path $modelDir '.verified') -Value 'verified' -Encoding Ascii
    }
    $model = Invoke-Core 'model_status'
    if (!$model.installed) { throw 'Offline model not installed' }
    $gpu = Invoke-Core 'gpu_status'
    $id = (Invoke-Core 'enqueue_files' @{ paths=@($Wav) }).id
    $null = Invoke-Core 'start_transcription' @{ id=$id }
    $until = (Get-Date).AddMinutes(5)
    do {
        Start-Sleep -Milliseconds 300
        $t = @(Invoke-Core 'list_history' | Where-Object id -eq $id)
        $terminal = $t | Where-Object { $_.status -in @('completed','failed','error','cancelled') }
    } until ($terminal -or (Get-Date) -gt $until)
    if (!$terminal -or $terminal.status -ne 'completed') {
        throw "ASR failed or timed out: $($t | ConvertTo-Json -Depth 6 -Compress). GPU: $($gpu | ConvertTo-Json -Depth 8 -Compress)"
    }
    $segments = @(Invoke-Core 'get_segments' @{ id=$id })
    $text = ($segments.text -join ' ').Trim()
    if (!$text) { throw 'Empty ASR result' }
    $telemetry = Invoke-Core 'get_transcription_telemetry' @{ id=$id }
    $profile = $telemetry.profile_path
    $providers = @{}
    if ($profile -and (Test-Path -LiteralPath $profile)) {
        $events = Get-Content -LiteralPath $profile -Raw | ConvertFrom-Json
        foreach($entry in $events) {
            if ($entry.cat -eq 'Node' -and $entry.args.provider) {
                $name = $entry.args.provider
                $providers[$name] = 1 + [int]$providers[$name]
            }
        }
    }
    $expected = switch ($Mode) { 'cuda' {'CUDAExecutionProvider'} 'directml' {'DmlExecutionProvider'} default {'CPUExecutionProvider'} }
    $report = [ordered]@{ mode=$Mode; abi=$abi; model=$model; gpu=$gpu; transcription=$text; status=$terminal.status; telemetry=$telemetry; profile_node_events=$providers }
    $report | ConvertTo-Json -Depth 12
    if (!$providers.ContainsKey($expected) -or $telemetry.provider -ne $expected) { throw "No actual $expected evidence" }
    if ($Mode -eq 'fallback' -and !$telemetry.fallback_reason) { throw 'CPU execution without recorded fallback' }
} finally {
    try { $proc.StandardInput.Close() } catch {}
    if (!$proc.WaitForExit(15000)) { try { $proc.Kill() } catch {} }
}
