#!/usr/bin/env python3
"""Package the already-built VØXSTEN Flutter Windows x64 release locally.

Inputs (all read-only)
  --runner        Windows release runner dir, normally
                  flutter_app/build/windows/x64/runner/Release.
  --rust-release  Rust release dir (src-tauri/target/release): the explicit
                  core DLL and provider DLLs. The runner's own copy of the
                  core is a build by-product and is never packaged.
  --license, --notices, --readme   delivery documents bundled at the root.
  --essential-model-dir  optional directory holding the pinned essential
                  generation (v3_e2e_ctc.int8.onnx, v3_e2e_ctc_vocab.txt,
                  silero_vad.onnx). Every file must match the exact byte count
                  and SHA-256 pinned in src-tauri/src/model_manager.rs and
                  docs/MODEL.md; otherwise packaging fails closed before any
                  artifact is written. The three files are staged verbatim under
                  models/essential/. Nothing else in the directory is read and
                  no weights are ever downloaded.
  --preview-home  data root for the optional preview installer.
  --production    explicit opt-in for the branded consumer package: requires
                  a production runner (VOXSTEN_PRODUCTION_LAUNCH=1) and the
                  exact pinned essential payload; refuses preview runners.
  --makensis      makensis.exe path (default %LOCALAPPDATA%\\tauri\\NSIS,
                  then PATH). Required for --installer.

Outputs (only inside --output)
  voxsten-<ver>-windows-x64-portable.zip   payload + LICENSE + NOTICES +
      README-PREVIEW.md + start-preview.cmd (+ models/essential/<pinned files>
      when --essential-model-dir is given) + SHA256SUMS.txt + MANIFEST.json
  voxsten-<ver>-windows-x64-setup.exe      (only with --installer; unsigned)
  voxsten-<ver>-windows-x64-production-portable.zip
      production payload + docs + README-PRODUCTION.md (no preview launcher)
  voxsten-<ver>-windows-x64-production-setup.exe
      production consumer installer (only with --installer; unsigned)
  SHA256SUMS.txt                           next to the artifacts

The default preview installer is the distinct "VØXSTEN Preview" /
software.nzds.voxsten.preview install. The explicit --production installer
uses the branded software.nzds.voxsten identity: per-user, upgrades only the
install that identity owns, never writes the app profile, never removes user
data on uninstall, and never launches the app.

Both modes read the launch-mode marker from the bytes of voxsten.exe itself
(the VXLAUNCH:* RCDATA resource compiled by Runner.rc from
VOXSTEN_PRODUCTION_LAUNCH). A production package refuses a preview runner and
a preview package refuses a production runner; inherited environment and the
shared core DLL are never treated as evidence.

Anything in --runner outside the exact allowlist, a missing framework part,
or a nested/non-basename payload path is rejected before an artifact is
written (QA/test bundles fail here). No weights are downloaded; model weights
are only staged from an explicit --essential-model-dir. Credentials, settings
and logs are never collected.

Text files are written as UTF-8 and verified ASCII-readable.

Model payload bytes are pinned, read and verified once while the plan is built;
every artifact (ZIP entries, installer staging, SHA256SUMS.txt, MANIFEST.json)
is then written from those exact bytes, never from a later re-read of the input
directory.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from zipfile import ZipFile

# Flutter Windows x64 release runner: exact relative paths under --runner.
FRAMEWORK_REQUIRED = [
    'voxsten.exe',
    'flutter_windows.dll',
    'gigaam_desktop_lib.dll',          # runner copy; verified, then replaced
    'data/app.so',
    'data/icudtl.dat',
    'data/flutter_assets/AssetManifest.bin',
    'data/flutter_assets/FontManifest.json',
    'data/flutter_assets/NativeAssetsManifest.json',
    'data/flutter_assets/NOTICES.Z',
    'data/flutter_assets/shaders/ink_sparkle.frag',
    'data/flutter_assets/shaders/stretch_effect.frag',
]
FRAMEWORK_OPTIONAL = ['native_assets.json']
# A Flutter release may emit this next to the assets; allowed, not required.
EXTRA_ALLOWED = {'kernel_blob.bin'}
DIRECTORIES = ['data', 'data/flutter_assets', 'data/flutter_assets/shaders']

# Rust release: the only approved DLLs. DirectML + shared are required;
# Production always ships its matching CUDA EP; NVIDIA dependencies are opt-in.
CORE_DLL = 'gigaam_desktop_lib.dll'
RUST_REQUIRED = ['gigaam_desktop_lib.dll',
                 'DirectML.dll',
                 'onnxruntime_providers_shared.dll']
RUST_OPTIONAL = ['onnxruntime_providers_cuda.dll',
                 'onnxruntime_providers_tensorrt.dll',
                 'onnxruntime_providers_nv_tensorrt_rtx.dll']
CUDA_PROVIDER = 'onnxruntime_providers_cuda.dll'
VC_RUNTIME = ('msvcp140.dll', 'msvcp140_1.dll',
              'vcruntime140.dll', 'vcruntime140_1.dll')

PRODUCT = 'VØXSTEN'
PUBLISHER = 'NZDS/SOFTWARE'
PREVIEW_DISPLAY = 'VØXSTEN Preview'
PREVIEW_ID = 'software.nzds.voxsten.preview'
PRODUCTION_ID = 'software.nzds.voxsten'
EXE_NAME = 'voxsten.exe'

# Raw ASCII RCDATA markers compiled into voxsten.exe by Runner.rc. Exactly one
# marker must be present in the executable bytes; the shared core DLL and the
# inherited environment carry no launch-mode evidence.
LAUNCH_MARKERS = (
    (b'VXLAUNCH:PRODUCTION', 'production'),
    (b'VXLAUNCH:PREVIEW', 'preview'),
)
EXCLUDED = ['model weights (unless explicitly supplied via --essential-model-dir)',
            'credentials', 'settings', 'logs', 'journals', 'QA/test bundles']

# The pinned default generation: INT8 CTC weights plus the shared assets
# (src-tauri/src/model_manager.rs ARTIFACTS = INT8_ASR, VOCAB, SILERO; documented
# in docs/MODEL.md). A supplied --essential-model-dir must match every name,
# exact byte count and SHA-256 or packaging fails closed. These three names are
# the only model files the packager will ever stage; nothing else in the
# directory is read. No weights are downloaded.
ESSENTIAL_SUBDIR = 'models/essential'
ESSENTIAL_MODELS = (
    ('v3_e2e_ctc.int8.onnx', 224_893_347,
     '2e3fcb7a7b66030336fd10c2fcfb033bd1dc7e1bf238fe5cfd83b1d0cfc9d28e'),
    ('v3_e2e_ctc_vocab.txt', 2_007,
     '142de7570b3de5b3035ce111a89c228e80e6085273731d944093ddf24fa539cd'),
    ('silero_vad.onnx', 2_327_524,
     '1a153a22f4509e292a94e67d6f9b85e8deb25b4988682b7e174c65279d8788e3'),
)


class PackagingError(Exception):
    pass


# --------------------------------------------------------------------------
# Plan

class Plan:
    """Resolved payload: destination -> verified bytes, source file or text.

    Model files arrive as ``payloads``: bytes already checked against their
    pins, held in memory and never re-read, so no later edit to the model
    directory can change what the artifacts contain.

    Destinations are flat names or forward-slash relative paths with no '..',
    no drive letter and no leading slash, so nothing can escape the packages.
    """

    def __init__(self):
        self.sources: dict[str, Path] = {}
        self.payloads: dict[str, bytes] = {}   # verified pins, never re-read
        self.contents: dict[str, bytes] = {}   # generated text, encoded UTF-8
        self.skipped: list[str] = []
        self.launch_mode = 'preview'
        self.launch_marker = 'absent'          # verified | absent

    def _shape_ok(self, destination: str) -> bool:
        parts = destination.split('/')
        return (destination and not Path(destination).is_absolute()
                and not destination.startswith('/') and '..' not in parts
                and '' not in parts and '\\' not in destination)

    def _claim(self, destination):
        if not self._shape_ok(destination):
            raise PackagingError(f'unexpected payload path {destination!r}')
        if (destination in self.sources or destination in self.payloads
                or destination in self.contents):
            raise PackagingError(f'duplicate payload path {destination!r}')

    def add(self, destination, source, required=True):
        self._claim(destination)
        source = Path(source)
        if not source.is_file():
            if required:
                raise PackagingError(f'missing required artifact: {source}')
            self.skipped.append(destination)
            return False
        self.sources[destination] = source
        return True

    def add_text(self, destination, text: str):
        self._claim(destination)
        self.contents[destination] = text.encode('utf-8')

    def add_payload(self, destination, data: bytes):
        """Registers already-verified bytes that are never re-read from disk.

        The pins are checked once, against the bytes as read; those same bytes
        are what every artifact (ZIP, installer staging, SHA256SUMS,
        MANIFEST.json) is built from. A source file changed after validation
        can no longer alter what ships.
        """
        self._claim(destination)
        self.payloads[destination] = data

    def names(self):
        return set(self.sources) | set(self.payloads) | set(self.contents)

    def files_for_archive(self):
        for name in sorted(self.payloads):
            yield name, self.payloads[name]
        for name in sorted(self.sources):
            yield name, self.sources[name].read_bytes()
        for name in sorted(self.contents):
            yield name, self.contents[name]


def check_runner(runner: Path):
    """Yields (destination, source) for the approved framework files."""
    if not runner.is_dir():
        raise PackagingError(f'runner directory not found: {runner}')
    for directory in DIRECTORIES:
        if not (runner / directory).is_dir():
            raise PackagingError(
                f'missing framework directory: {runner / directory}')
    present = {p.relative_to(runner).as_posix(): p
               for p in runner.rglob('*') if p.is_file()}
    allowed = set(FRAMEWORK_REQUIRED) | set(FRAMEWORK_OPTIONAL)
    allowed |= {f'data/flutter_assets/{n}' for n in EXTRA_ALLOWED}
    unexpected = sorted(set(present) - allowed)
    if unexpected:
        raise PackagingError(
            'runner contains files outside the allowlist (QA/debug/PDB '
            'bundles are rejected): ' + ', '.join(unexpected))
    for name in FRAMEWORK_REQUIRED:
        if name not in present:
            raise PackagingError(f'missing framework file: {runner / name}')
        yield name, present[name]
    for name in FRAMEWORK_OPTIONAL:
        if name in present:
            yield name, present[name]
    for name in sorted(EXTRA_ALLOWED):
        extra = present.get(f'data/flutter_assets/{name}')
        if extra is not None:
            yield f'data/flutter_assets/{name}', extra


def _file_sha256(path: Path) -> str:
    hasher = hashlib.sha256()
    with open(path, 'rb') as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b''):
            hasher.update(chunk)
    return hasher.hexdigest()


def launch_mode_from_exe(data: bytes):
    """Return the mode recorded in the EXE, or None if not unambiguous.

    The marker is the raw ASCII RCDATA resource Runner.rc compiles from
    VOXSTEN_PRODUCTION_LAUNCH. It lives in voxsten.exe itself; the core DLL is
    shared by both modes and an inherited environment variable proves nothing.
    """
    counts = {mode: data.count(marker) for marker, mode in LAUNCH_MARKERS}
    present = [mode for mode, count in counts.items() if count]
    if len(present) == 1 and counts[present[0]] == 1:
        return present[0]
    return None


def verify_runner_launch_mode(data: bytes, production: bool):
    """Returns (mode, marker_state) for these exact EXE bytes or raises."""
    counts = {mode: data.count(marker) for marker, mode in LAUNCH_MARKERS}
    if production:
        if counts['production'] == 1 and counts['preview'] == 0:
            return 'production', 'verified'
        raise PackagingError(
            'production packaging requires a production runner: voxsten.exe '
            'must carry exactly one VXLAUNCH:PRODUCTION marker (build with '
            'VOXSTEN_PRODUCTION_LAUNCH=1); found production marker '
            f"{counts['production']}x, preview marker {counts['preview']}x")
    if counts['production']:
        raise PackagingError(
            'voxsten.exe carries the production launch marker; a production '
            'runner must not be packaged as preview. Use --production for a '
            'production package')
    if counts['preview'] == 1:
        return 'preview', 'verified'
    if counts['preview']:
        raise PackagingError(
            'voxsten.exe carries an ambiguous duplicated preview launch '
            'marker; rebuild the runner')
    # A runner built before the marker existed cannot be inspected. Preview
    # packaging stays backward-compatible with those CI artifacts and records
    # that the mode was not verified; production always refuses them.
    return 'preview', 'absent'


def validate_essential_model_dir(directory, pins=None):
    """Validate the pinned essential generation before any artifact is written.

    Returns ``[(name, verified_bytes), ...]`` for exactly the pinned,
    allowlisted files, read once here so packaging cannot later receive other
    bytes. Fail-closed: a missing directory/file, wrong byte count, wrong
    SHA-256, or a file that changes size while being read raises
    PackagingError. Only the pinned names are read, and never more than their
    pinned byte count (plus one, to detect growth), so a swapped or growing
    file cannot trigger an unbounded read; any other file in the directory is
    ignored (never staged). ``pins`` defaults to the module table and can be
    overridden by tests with small synthetic fixtures.
    """
    pins = ESSENTIAL_MODELS if pins is None else pins
    directory = Path(directory)
    if not directory.is_dir():
        raise PackagingError(f'essential model directory not found: {directory}')
    verified = []
    for name, expected_bytes, expected_sha in pins:
        source = directory / name
        if not source.is_file():
            raise PackagingError(f'missing essential model file: {source}')
        size = source.stat().st_size
        if size != expected_bytes:
            raise PackagingError(
                f'essential model size mismatch for {name}: '
                f'expected {expected_bytes} bytes, found {size}')
        with open(source, 'rb') as handle:
            data = handle.read(expected_bytes + 1)
        if len(data) != expected_bytes:
            raise PackagingError(
                f'essential model size changed while reading {name}: '
                f'expected {expected_bytes} bytes, read {len(data)}')
        digest = hashlib.sha256(data).hexdigest()
        if digest != expected_sha:
            raise PackagingError(
                f'essential model SHA256 mismatch for {name}: '
                f'expected {expected_sha}, found {digest}')
        verified.append((name, data))
    return verified


def build_plan(args) -> Plan:
    runner = Path(args.runner).resolve()
    rust = Path(args.rust_release).resolve()
    if not rust.is_dir():
        raise PackagingError(f'rust release directory not found: {rust}')
    plan = Plan()
    for name, source in check_runner(runner):
        if name == CORE_DLL:
            continue                      # runner build by-product only
        if name == EXE_NAME:
            # Verify the launch mode from the bytes that will ship, then keep
            # those exact bytes as a payload so a later edit cannot swap them.
            data = source.read_bytes()
            plan.launch_mode, plan.launch_marker = verify_runner_launch_mode(
                data, bool(args.production))
            plan.add_payload(name, data)
            continue
        plan.add(name, source)
    for name in RUST_REQUIRED:
        plan.add(name, rust / name)
    providers = dict.fromkeys(args.include_provider or [])
    if args.production:
        providers[CUDA_PROVIDER] = None
    for name in providers:
        plan.add(name, rust / name)
    if args.production and not args.vc_redist_dir:
        raise PackagingError('production requires --vc-redist-dir (x64 Microsoft.VC143.CRT)')
    if args.vc_redist_dir:
        for name in VC_RUNTIME:
            plan.add(name, Path(args.vc_redist_dir) / name)
    for name, data in validate_essential_model_dir(
            args.essential_model_dir) if args.essential_model_dir else ():
        plan.add_payload(f'{ESSENTIAL_SUBDIR}/{name}', data)
    for destination, path in (('LICENSE', args.license),
                              ('THIRD_PARTY_NOTICES.md', args.notices),
                              ('README-RELEASE.md', args.readme)):
        if path is not None:
            plan.add(destination, Path(path))
    return plan


# --------------------------------------------------------------------------
# Portable preview guidance

def preview_readme(plan: Plan) -> str:
    providers = sorted(n for n in plan.names()
                       if n == 'DirectML.dll' or n.startswith('onnxruntime_'))
    dll_lines = ''.join(f'- `{n}`\n' for n in sorted(plan.names())
                        if n.lower().endswith('.dll'))
    has_essential = any(name.startswith(ESSENTIAL_SUBDIR + '/')
                        for name in plan.names())
    model_note = (
        '- The pinned essential ASR (INT8) + vocabulary + Silero VAD files are\n'
        '  bundled under `models/essential` for offline delivery. This preview\n'
        '  does not load them at runtime yet; it neither fetches nor verifies\n'
        '  them.\n'
        if has_essential else
        '- No model weights ship here. Install a model from the UI once; it lands\n'
        "  in the isolated profile's `models` folder.\n")
    return f"""# {PRODUCT} — portable preview

This preview front end talks to the pinned Rust core `gigaam_desktop_lib.dll`
through C ABI v1. The core is a preview build: it **refuses to start unless it
is given an isolated profile and a test keyring**, so it never opens your live
profile, the machine credential store, your Drive credential or the outbox.
That refusal is the contract, not a bug.

## Start it

1. Extract the whole folder to a scratch location, e.g.
   `C:\\VoxstenPreview\\portable`. Never run it from inside the ZIP viewer:
   `data\\` and the DLLs must sit next to `voxsten.exe`, and the working
   directory must not matter.
2. Either double-click `start-preview.cmd` (it creates `profile` next to the
   executable and sets both variables), or use a fresh shell:

       set "VOXSTEN_PROFILE_BASE=C:\\VoxstenPreview\\profile"
       set "VOXSTEN_TEST_KEYRING=1"
       voxsten.exe

3. `VOXSTEN_PROFILE_BASE` must be an absolute path that does not overlap a
   live profile (`%APPDATA%` or `%LOCALAPPDATA%` trees of
   `software.nzds.voxsten`, `com.voxtrace.desktop`, `ru.gigaam.desktop`).
   Such a path is rejected at startup with `preview_requires_isolated_profile`.

## What the preview does not do

{model_note}- No settings, logs or credentials are carried over from any other install.
- The keyring is process-local and in-memory (`VOXSTEN_TEST_KEYRING=1`);
  anything you add disappears when the app exits.

## Runtime prerequisites

- Windows 10/11 x64.
- Microsoft Visual C++ 2015-2022 x64 redistributable (`vcruntime140.dll`,
  `msvcp140.dll`). The native runner needs no WebView2.

## Bundled native libraries

{dll_lines}
ONNX Runtime providers present: {', '.join(providers) or 'none'}.
Prefer the DirectML provider on this build. CUDA/TensorRT provider DLLs ship
only when the packager was explicitly asked to include their licensed deps.

## Remove it

Close the app, then delete the extracted folder and its `profile` folder.
Nothing outside those two folders is touched.
"""


def start_cmd() -> str:
    return ('@echo off\r\n'
            'rem Portable preview launcher: isolated profile + test keyring.\r\n'
            'rem Do not point VOXSTEN_PROFILE_BASE at a live AppData profile.\r\n'
            'setlocal\r\n'
            'if not defined VOXSTEN_PROFILE_BASE set '
            '"VOXSTEN_PROFILE_BASE=%~dp0profile"\r\n'
            'if not exist "%VOXSTEN_PROFILE_BASE%\\." mkdir "%VOXSTEN_PROFILE_BASE%"\r\n'
            'if not exist "%VOXSTEN_PROFILE_BASE%\\." exit /b 1\r\n'
            'set "VOXSTEN_REQUIRE_ISOLATED_PROFILE=1"\r\n'
            'set "VOXSTEN_TEST_KEYRING=1"\r\n'
            'start "" "%~dp0voxsten.exe" %*\r\n')


def add_preview_guidance(plan: Plan):
    plan.add_text('README-PREVIEW.md', preview_readme(plan))
    plan.add_text('start-preview.cmd', start_cmd())


def production_readme(plan: Plan) -> str:
    providers = sorted(n for n in plan.names()
                       if n == 'DirectML.dll' or n.startswith('onnxruntime_'))
    dll_lines = ''.join(f'- `{n}`\n' for n in sorted(plan.names())
                        if n.lower().endswith('.dll'))
    model_lines = ''.join(
        f'- `models/essential/{name}`\n' for name in sorted(
            n.split('/', 2)[2] for n in plan.names()
            if n.startswith(ESSENTIAL_SUBDIR + '/')))
    notice_note = (
        '- `THIRD_PARTY_NOTICES.md` accompanies them; consult it and the\n'
        '  upstream model card for their terms. The packager asserts only the\n'
        '  provenance pins above.\n'
        if 'THIRD_PARTY_NOTICES.md' in plan.names() else
        '- No third-party notices file was supplied with this package.\n')
    return f"""# {PRODUCT} — Windows package

This is the {PRODUCT} consumer build for Windows 10/11 x64. It ships the
Flutter front end and the pinned Rust core `gigaam_desktop_lib.dll`. The
launch mode is fixed in `voxsten.exe` at build time; this package does not
contain the preview launcher.

## Start it

1. Extract the whole folder to a normal location, e.g.
   `C:\\Program Files\\Voxsten` or a personal folder. Never run it from inside
   the ZIP viewer: `data\\` and the DLLs must sit next to `voxsten.exe`.
2. Run `voxsten.exe`. If you used the installer, its Start Menu shortcut
   starts the same program. No environment variable and no launcher script is
   required.

## Bundled models

These pinned files are staged verbatim under `models/essential` and are
verified by exact byte count and SHA-256 before any artifact is written.
Nothing is downloaded by the packager.

{model_lines}
{notice_note}
## Signing

This is a locally built, unsigned package. `SHA256SUMS.txt` lets you verify
the bytes that were produced; it is not a code-signing or publisher-identity
claim.

## Your data

Installing, upgrading and uninstalling write only program files in the
install folder. The {PRODUCT} library, settings, credentials and profiles are
kept; the uninstaller never deletes them.

## Runtime prerequisites

- Windows 10/11 x64.
- Microsoft Visual C++ 2015-2022 x64 redistributable (`vcruntime140.dll`,
  `msvcp140.dll`). The native runner needs no WebView2.

## Bundled native libraries

{dll_lines}
ONNX Runtime providers present: {', '.join(providers) or 'none'}.
Prefer the DirectML provider on this build. CUDA/TensorRT provider DLLs ship
only when the packager was explicitly asked to include their licensed deps.
"""


def add_production_guidance(plan: Plan):
    plan.add_text('README-PRODUCTION.md', production_readme(plan))


# --------------------------------------------------------------------------
# NSIS installer (unsigned)

def render_nsis(args) -> str:
    """NSIS recipe text for the distinct preview install identity."""
    preview_home = args.preview_home or f'%LOCALAPPDATA%\\{PREVIEW_ID}'
    name = f'voxsten-{args.version}-windows-x64-setup.exe'
    appid = PREVIEW_ID
    uninstkey = ('Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\'
                 + appid)
    return '\n'.join([
        '; Generated by package_voxsten_flutter.py — local, unsigned preview.',
        '; Distinct identity from the live VØXSTEN Tauri/Flutter install.',
        'Unicode true',
        '!include "MUI2.nsh"',
        '!define APPID "' + appid + '"',
        '!define VERSION "' + args.version + '"',
        '!define UNINSTKEY "' + uninstkey + '"',
        '!define PREVIEWHOME "' + preview_home + '"',
        '',
        'Name "' + PREVIEW_DISPLAY + ' ' + args.version + ' (preview)"',
        'OutFile "' + name + '"',
        'InstallDir "$LOCALAPPDATA\\Programs\\' + appid + '"',
        'RequestExecutionLevel user',
        'SetCompressor /SOLID lzma',
        'ShowInstDetails show',
        '',
        '!define MUI_ABORTWARNING',

        '!insertmacro MUI_PAGE_INSTFILES',
        '; No run-after-install and no Exec/ExecWait: the user launches',
        '; start-preview.cmd or voxsten.exe with the preview variables set.',
        '!insertmacro MUI_PAGE_FINISH',
        '!insertmacro MUI_UNPAGE_CONFIRM',
        '!insertmacro MUI_UNPAGE_INSTFILES',
        '!insertmacro MUI_LANGUAGE "English"',
        '!insertmacro MUI_LANGUAGE "Russian"',
        '',
        'Function .onInit',
        '  StrCmp "$INSTDIR" "$LOCALAPPDATA\\Programs\\' + appid + '" +2',
        '  Abort',
        '  ; Never overwrite another program or a different existing preview.',
        '  ReadRegStr $0 HKCU "Software\\' + appid + '" "InstallLocation"',
        '  StrCmp $0 "" check_dir',
        '  StrCmp $0 "$INSTDIR" check_dir',
        '    MessageBox MB_ICONSTOP|MB_OK "' + PREVIEW_DISPLAY + ' is already'
        ' installed at $0. Remove that install first."',
        '    Abort',
        '  check_dir:',
        '  IfFileExists "$INSTDIR\\uninstall.exe" 0 proceed',
        '    IfFileExists "$INSTDIR\\voxsten.exe" 0 proceed',
        '    MessageBox MB_ICONSTOP|MB_OK "$INSTDIR holds another program.'
        ' Choose a different folder."',
        '    Abort',
        '  proceed:',
        'FunctionEnd',
        '',
        'Section "Preview runtime" SecRuntime',
        '  SetOutPath "$INSTDIR"',
        '  SetOverwrite on',
        '  File /r "payload\\*.*"',
        '  WriteUninstaller "$INSTDIR\\uninstall.exe"',
        '  WriteRegStr HKCU "Software\\' + appid + '" "InstallLocation" "$INSTDIR"',
        '  WriteRegStr HKCU "Software\\' + appid + '" "Version" "$' + '{VERSION}"',
        '  WriteRegStr HKCU "Software\\' + appid + '" "PreviewHome" "$' + '{PREVIEWHOME}"',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "DisplayName" "' + PREVIEW_DISPLAY
        + ' ($' + '{VERSION} preview)"',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "DisplayVersion" "$' + '{VERSION}"',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "Publisher" "' + PUBLISHER + '"',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "InstallLocation" "$INSTDIR"',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "DisplayIcon" "$INSTDIR\\voxsten.exe"',
        '  WriteRegDWORD HKCU "$' + '{UNINSTKEY}" "NoModify" 1',
        '  WriteRegDWORD HKCU "$' + '{UNINSTKEY}" "NoRepair" 1',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "UninstallString"'
        ' \'"$INSTDIR\\uninstall.exe"\'',
        'SectionEnd',
        '',
        '; The uninstaller removes only the program files it wrote (including any',
        '; bundled models/essential payload). User data in the preview home and',
        '; every live profile are kept.',
        'Section "Uninstall"',
        '  ; @PAYLOAD_CLEANUP@ is rewritten with the exact staged file list.',
        '  Delete "$INSTDIR\\data\\*.*"',
        '  RMDir "$INSTDIR\\data"',
        '  Delete "$INSTDIR\\*.dll"',
        '  Delete "$INSTDIR\\*.exe"',
        '  Delete "$INSTDIR\\*.md"',
        '  Delete "$INSTDIR\\*.json"',
        '  Delete "$INSTDIR\\*.txt"',
        '  Delete "$INSTDIR\\start-preview.cmd"',
        '  RMDir "$INSTDIR"',
        '  ; @PAYLOAD_CLEANUP_END@',
        '  DeleteRegKey HKCU "$' + '{UNINSTKEY}"',
        '  DeleteRegKey HKCU "Software\\' + appid + '"',
        '  MessageBox MB_OK|MB_ICONINFORMATION "Preview data was kept in $'
        + '{PREVIEWHOME}. Delete that folder when done; no live profile was'
        ' touched."',
        'SectionEnd',
        '',
    ])


def production_setup_name(version: str) -> str:
    return f'voxsten-{version}-windows-x64-production-setup.exe'


def production_portable_name(version: str) -> str:
    return f'voxsten-{version}-windows-x64-production-portable.zip'


def render_nsis_production(args) -> str:
    """NSIS recipe for the branded production consumer install.

    Distinct from the preview identity: software.nzds.voxsten, the displayed
    product name (never Preview), no preview launcher, no run-after-install.
    Upgrade is allowed only in the folder this identity recorded, and the
    uninstaller removes only the program files it wrote; the app profile is
    never touched.
    """
    appid = PRODUCTION_ID
    name = production_setup_name(args.version)
    uninstkey = ('Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\'
                 + appid)
    installdir = '$LOCALAPPDATA\\Programs\\' + appid
    return '\n'.join([
        '; Generated by package_voxsten_flutter.py — production, unsigned.',
        '; Distinct from VØXSTEN Preview (software.nzds.voxsten.preview).',
        'Unicode true',
        '!include "MUI2.nsh"',
        '!define APPID "' + appid + '"',
        '!define VERSION "' + args.version + '"',
        '!define UNINSTKEY "' + uninstkey + '"',
        '',
        'Name "' + PRODUCT + ' $' + '{VERSION}"',
        'OutFile "' + name + '"',
        'InstallDir "' + installdir + '"',
        'RequestExecutionLevel user',
        'SetCompressor /SOLID lzma',
        'ShowInstDetails show',
        '',
        '!define MUI_ABORTWARNING',
        '!insertmacro MUI_PAGE_INSTFILES',
        '; No run-after-install and no Exec/ExecWait: the user launches the app.',
        '!insertmacro MUI_PAGE_FINISH',
        '!insertmacro MUI_UNPAGE_CONFIRM',
        '!insertmacro MUI_UNPAGE_INSTFILES',
        '!insertmacro MUI_LANGUAGE "English"',
        '!insertmacro MUI_LANGUAGE "Russian"',
        '',
        'Function .onInit',
        '  StrCmp "$INSTDIR" "' + installdir + '" install_dir_ok',
        '  Abort',
        '  install_dir_ok:',
        '  ; Refuse a folder owned by the preview identity, and upgrade only',
        '  ; the production install this identity recorded; never replace',
        '  ; another program or another product identity in this folder.',
        '  ReadRegStr $1 HKCU "Software\\' + PREVIEW_ID + '"'
        ' "InstallLocation"',
        '  ; Equal means preview owns this folder: fall through to the',
        '  ; refusal, otherwise jump past it.',
        '  StrCmp $1 "$INSTDIR" 0 preview_folder_ok',
        '    MessageBox MB_ICONSTOP|MB_OK "This folder holds a VØXSTEN'
        ' Preview install. Remove it before installing VØXSTEN."',
        '    Abort',
        '  preview_folder_ok:',
        '  ReadRegStr $0 HKCU "Software\\' + appid + '" "InstallLocation"',
        '  StrCmp $0 "" unregistered',
        '  ; Only the folder this identity recorded may be replaced in place.',
        '  StrCmp $0 "$INSTDIR" proceed',
        '    MessageBox MB_ICONSTOP|MB_OK "' + PRODUCT + ' is already'
        ' installed at $0. Remove that install first."',
        '    Abort',
        '  unregistered:',
        '  ; Nothing is recorded for this folder. An absent folder is fine and',
        '  ; so is an existing folder with no entries: only a real entry shows',
        '  ; the folder belongs to something else. IfFileExists cannot tell an',
        '  ; empty folder from a populated one, so enumerate the entries.',
        '  IfFileExists "$INSTDIR\\\\*.*" 0 proceed',
        '  ClearErrors',
        '  FindFirst $0 $1 "$INSTDIR\\\\*.*"',
        '  IfErrors inspect_failed',
        '  inspect_entry:',
        '  ; "." and ".." are directory artifacts, not installed content.',
        '  StrCmp $1 "" inspect_empty',
        '  StrCmp $1 "." inspect_next',
        '  StrCmp $1 ".." inspect_next',
        '    FindClose $0',
        '    MessageBox MB_ICONSTOP|MB_OK "$INSTDIR is not empty and does not'
        ' hold a ' + PRODUCT + ' install. Choose another folder."',
        '    Abort',
        '  inspect_next:',
        '  FindNext $0 $1',
        '  IfErrors inspect_empty',
        '  Goto inspect_entry',
        '  inspect_empty:',
        '  FindClose $0',
        '  Goto proceed',
        '  inspect_failed:',
        '  ; Fail closed: a folder that cannot be listed is not known to be',
        '  ; empty, so never install into it.',
        ('  MessageBox MB_ICONSTOP|MB_OK "$INSTDIR cannot be inspected'
         ' and is not known to be empty. Choose another folder."'),
        '  Abort',
        '  proceed:',
        'FunctionEnd',
        '',
        'Section "' + PRODUCT + '" SecRuntime',
        '  SetOutPath "$INSTDIR"',
        '  SetOverwrite on',
        '  File /r "payload\\*.*"',
        '  WriteUninstaller "$INSTDIR\\uninstall.exe"',
        '  CreateDirectory "$SMPROGRAMS\\VØXSTEN"',
        '  CreateShortCut "$SMPROGRAMS\\VØXSTEN\\VØXSTEN.lnk"'
        ' "$INSTDIR\\voxsten.exe"',
        '  WriteRegStr HKCU "Software\\' + appid + '" "InstallLocation"'
        ' "$INSTDIR"',
        '  WriteRegStr HKCU "Software\\' + appid + '" "Version"'
        ' "$' + '{VERSION}"',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "DisplayName" "'
        + PRODUCT + ' ($' + '{VERSION})"',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "DisplayVersion"'
        ' "$' + '{VERSION}"',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "Publisher" "'
        + PUBLISHER + '"',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "InstallLocation"'
        ' "$INSTDIR"',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "DisplayIcon"'
        ' "$INSTDIR\\voxsten.exe"',
        '  WriteRegDWORD HKCU "$' + '{UNINSTKEY}" "NoModify" 1',
        '  WriteRegDWORD HKCU "$' + '{UNINSTKEY}" "NoRepair" 1',
        '  WriteRegStr HKCU "$' + '{UNINSTKEY}" "UninstallString"'
        ' \'"$INSTDIR\\uninstall.exe"\'',
        'SectionEnd',
        '',
        '; The uninstaller removes only the program files it wrote. The app',
        '; library, settings, credentials and every profile are kept.',
        'Section "Uninstall"',
        '  ; @PAYLOAD_CLEANUP@ is rewritten with the exact staged file list.',
        '  ; @PAYLOAD_CLEANUP_END@',
        '  Delete "$SMPROGRAMS\\VØXSTEN\\VØXSTEN.lnk"',
        '  RMDir "$SMPROGRAMS\\VØXSTEN"',
        '  DeleteRegKey HKCU "$' + '{UNINSTKEY}"',
        '  DeleteRegValue HKCU "Software\\' + appid + '" "InstallLocation"',
        '  DeleteRegValue HKCU "Software\\' + appid + '" "Version"',
        '  DeleteRegKey /ifempty HKCU "Software\\' + appid + '"',
        '  MessageBox MB_OK|MB_ICONINFORMATION "' + PRODUCT + ' was removed.'
        ' Your library, settings and credentials were kept."',
        'SectionEnd',
        '',
    ])


def pick_makensis(args):
    if args.makensis:
        return Path(args.makensis)
    local = os.environ.get('LOCALAPPDATA')
    if local:
        cached = Path(local) / 'tauri' / 'NSIS' / 'makensis.exe'
        if cached.is_file():
            return cached
    found = shutil.which('makensis')
    return Path(found) if found else None


def write_installer(args, plan: Plan, setup_path: Path):
    makensis = pick_makensis(args)
    if makensis is None or not Path(makensis).is_file():
        raise PackagingError(
            'installer requested but makensis.exe was not found; pass '
            '--makensis PATH (the Tauri cache is '
            '%LOCALAPPDATA%\\tauri\\NSIS\\makensis.exe) or omit --installer '
            'to build the portable ZIP only')
    root = Path(tempfile.mkdtemp(prefix='voxsten-nsis-'))
    try:
        stage = root / 'payload'
        staged_names = []
        for name, data in plan.files_for_archive():
            target = stage / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
            staged_names.append(name)
        script = root / 'installer.nsi'
        recipe = render_nsis_production(args) if args.production else render_nsis(args)
        start = recipe.index('  ; @PAYLOAD_CLEANUP@')
        end = recipe.index('  ; @PAYLOAD_CLEANUP_END@', start)
        names = [name.replace('/', '\\') for name in staged_names]
        dirs = {str(p).replace('/', '\\') for name in staged_names
                for p in Path(name).parents if str(p) != '.'}
        cleanup = [f'  Delete "$INSTDIR\\{name}"' for name in names]
        cleanup.append('  Delete "$INSTDIR\\uninstall.exe"')
        cleanup.extend(f'  RMDir "$INSTDIR\\{directory}"'
                       for directory in sorted(dirs, key=lambda p: (-p.count('\\'), p)))
        script.write_text(recipe[:start] + '\n'.join(cleanup) + '\n'
                          + recipe[end:], encoding='utf-8-sig')
        result = subprocess.run([str(makensis), str(script)], cwd=root,
                                capture_output=True, text=True,
                                errors='replace')
        if result.returncode != 0:
            tail = (result.stderr or result.stdout or '').strip()[-800:]
            raise PackagingError(
                f'makensis failed ({result.returncode}): {tail}')
        produced = root / setup_path.name
        if not produced.is_file():
            raise PackagingError(
                f'NSIS produced no installer: {setup_path.name}')
        shutil.move(produced, setup_path)
    finally:
        shutil.rmtree(root, ignore_errors=True)


# --------------------------------------------------------------------------
# Portable ZIP + manifests

def installer_record(args) -> dict:
    if not args.installer:
        return {'built': False,
                'note': 'portable ZIP; start from the extracted folder'}
    if args.production:
        return {
            'built': True,
            'app_id': PRODUCTION_ID,
            'display_name': f'{PRODUCT} {args.version}',
            'install_dir': f'%LOCALAPPDATA%\\Programs\\{PRODUCTION_ID}',
            'level': 'current-user (no admin)',
            'profile_written': False,
            'uninstall_removes_data': False,
            'upgrade_preserves_profile': True,
            'autolaunch': False,
            'signing_status': 'unsigned',
        }
    return {
        'built': True,
        'app_id': PREVIEW_ID,
        'display_name': f'{PREVIEW_DISPLAY} {args.version}',
        'preview_home': args.preview_home or f'%LOCALAPPDATA%\\{PREVIEW_ID}',
        'level': 'current-user (no admin)',
        'live_identity_written': False,
        'uninstall_removes_data': False,
        'autolaunch': False,
        'signing_status': 'unsigned',
    }


def essential_record(plan: Plan, production=False) -> dict:
    names = sorted(name[len(ESSENTIAL_SUBDIR) + 1:]
                   for name in plan.names()
                   if name.startswith(ESSENTIAL_SUBDIR + '/'))
    if not names:
        return {'essential_included': False,
                'note': 'no model payload supplied; install a model from the UI'}
    record = {
        'essential_included': True,
        'subdir': ESSENTIAL_SUBDIR,
        'source': '--essential-model-dir',
        'verified': 'exact size + SHA-256 pinned in model_manager.rs / MODEL.md',
        'files': names,
        'license_review': 'pending parent verification; no model notices bundled',
        'runtime_loading': False,
    }
    if production:
        # Facts only: the bytes were verified against the pins; the packager
        # asserts nothing about runtime loading or redistribution terms.
        record['bundled_verbatim'] = True
        record['runtime_loading'] = None
        record['license_review'] = (
            'provenance pins only; terms are not asserted beyond bundled notices')
    return record


def build_manifest(args, plan: Plan, artifact: str, items) -> dict:
    essential = essential_record(plan, production=bool(args.production))
    manifest = {
        'product': PRODUCT,
        'version': args.version,
        'arch': 'windows-x64',
        'built_by': 'package_voxsten_flutter.py',
        'artifact': artifact,
        'launch_mode': {
            'mode': plan.launch_mode,
            'marker': ('VXLAUNCH:PRODUCTION'
                       if plan.launch_mode == 'production' else
                       'VXLAUNCH:PREVIEW'
                       if plan.launch_marker == 'verified' else None),
            'verified_from_exe': plan.launch_marker == 'verified',
        },
        'files': {name: {'size': size, 'sha256': digest}
                  for name, digest, size in items},
        'signing': {'status': 'unsigned',
                    'note': 'local build; no Authenticode signature'},
        'installer': installer_record(args),
        'models': essential,
        'weights_or_credentials_included': essential['essential_included'],
        'excluded': EXCLUDED,
        'skipped_optional': plan.skipped,
        'core': {'name': CORE_DLL, 'source': '--rust-release'},
    }
    if args.production:
        manifest['production'] = {
            'requires_isolated_profile': False,
            'requires_test_keyring': False,
            'bundles_essential_payload': True,
            'autolaunch': False,
        }
    else:
        manifest['preview'] = {
            'requires_isolated_profile': True,
            'requires_test_keyring': True,
            'env': ['VOXSTEN_PROFILE_BASE', 'VOXSTEN_TEST_KEYRING'],
        }
    return manifest


def write_portable(zip_path: Path, plan: Plan, args) -> tuple[str, str]:
    """Writes the ZIP; returns (manifest SHA256, SHA256SUMS text).

    Each entry is hashed from the exact bytes handed to the archive in the same
    pass, so MANIFEST.json and SHA256SUMS.txt cannot describe different bytes
    than the ones shipped.
    """
    rows = []
    tmp = zip_path.with_name(zip_path.name + '.part')
    try:
        with ZipFile(tmp, 'w', compression=8) as archive:
            for name, data in plan.files_for_archive():
                rows.append((name, hashlib.sha256(data).hexdigest(), len(data)))
                archive.writestr(name, data)
            rows.sort()
            manifest = (json.dumps(
                build_manifest(args, plan, zip_path.name, rows),
                indent=2, ensure_ascii=False) + '\n').encode('utf-8')
            sums = ('\n'.join(f'{digest}  {name}' for name, digest, _ in rows)
                    + f'\n{hashlib.sha256(manifest).hexdigest()}  MANIFEST.json\n'
                    ).encode('utf-8')
            archive.writestr('SHA256SUMS.txt', sums)
            archive.writestr('MANIFEST.json', manifest)
        expected = {name for name, _, _ in rows} | {
            'SHA256SUMS.txt', 'MANIFEST.json'}
        with ZipFile(tmp) as archive:
            bad = archive.testzip()
            if bad is not None:
                raise PackagingError(f'portable archive is corrupt at {bad}')
            if set(archive.namelist()) != expected:
                raise PackagingError(
                    'portable archive contents differ from plan')
        tmp.replace(zip_path)
    finally:
        if tmp.exists():
            tmp.unlink()
    return hashlib.sha256(manifest).hexdigest(), sums.decode('ascii')


# --------------------------------------------------------------------------
# CLI

def parse_args(argv=None):
    parser = argparse.ArgumentParser(
        description='Package the VØXSTEN Flutter Windows x64 release.')
    parser.add_argument('--runner', required=True)
    parser.add_argument('--rust-release', required=True)
    parser.add_argument('--vc-redist-dir',
                        help='Licensed x64 Visual C++ CRT directory; required for production')
    parser.add_argument('--output', required=True)
    parser.add_argument('--version', default='0.3.0')
    parser.add_argument('--license')
    parser.add_argument('--notices')
    parser.add_argument('--readme')
    parser.add_argument('--essential-model-dir',
                        help='optional directory holding the pinned essential '
                             'ASR INT8 + vocabulary + Silero VAD files; each '
                             'must match the exact size and SHA-256 from '
                             'model_manager.rs/MODEL.md and is staged under '
                             'models/essential/ (no downloads)')
    parser.add_argument('--preview-home', default='',
                        help='data root recorded for the preview installer')
    parser.add_argument('--production', action='store_true',
                        help='build the branded consumer package: requires a '
                             'production runner (VOXSTEN_PRODUCTION_LAUNCH=1) '
                             'and --essential-model-dir with the exact pinned '
                             'files; default remains preview')
    parser.add_argument('--installer', action='store_true',
                        help='also emit the unsigned NSIS setup.exe')
    parser.add_argument('--makensis')
    parser.add_argument('--include-provider', action='append',
                        choices=RUST_OPTIONAL, default=[])
    return parser.parse_args(argv)


def setup_sums(setup_path: Path) -> str:
    return f'{_file_sha256(setup_path)}  {setup_path.name}\n'


def main(argv=None) -> int:
    args = parse_args(argv)
    try:
        if not re.fullmatch(r'\d+\.\d+\.\d+', args.version):
            raise PackagingError(
                '--version must be X.Y.Z (ASCII artifact names)')
        if args.production:
            if args.preview_home:
                raise PackagingError(
                    '--production conflicts with --preview-home: the '
                    'production install keeps the app-managed profile and has '
                    'no preview data root')
            if not args.essential_model_dir:
                raise PackagingError(
                    '--production requires --essential-model-dir with the '
                    'exact three pinned essential files')
        plan = build_plan(args)
        if args.production:
            add_production_guidance(plan)
        else:
            add_preview_guidance(plan)
        output = Path(args.output)
        output.mkdir(parents=True, exist_ok=True)
        if args.production:
            portable = output / production_portable_name(args.version)
            setup = output / production_setup_name(args.version)
        else:
            portable = output / f'voxsten-{args.version}-windows-x64-portable.zip'
            setup = output / f'voxsten-{args.version}-windows-x64-setup.exe'
        if args.installer:
            write_installer(args, plan, setup)
        manifest_hash, _ = write_portable(portable, plan, args)
        (output / 'SHA256SUMS.txt').write_text(
            setup_sums(portable) + (setup_sums(setup) if args.installer else ''),
            encoding='ascii')
    except PackagingError as error:
        print(f'ERROR: {error}', file=sys.stderr)
        return 2
    for a in [portable] + ([setup] if args.installer else []):
        print(f'{a.name}: {a.stat().st_size} bytes; SHA256 '
              f'{_file_sha256(a)}')
    print(f'MANIFEST.json: SHA256 {manifest_hash}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
