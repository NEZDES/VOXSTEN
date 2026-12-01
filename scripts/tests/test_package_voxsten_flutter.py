"""Synthetic-layout acceptance tests for package_voxsten_flutter.py.

Every fixture is built in a temp directory: no real Flutter build, no real
Rust target, no real profile, no installer execution. These tests pin the
packaging contract that the Windows release runner must satisfy.
"""
import hashlib
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
SCRIPT = HERE.parent / 'package_voxsten_flutter.py'

WIN = sys.platform == 'win32'

FRAMEWORK = [
    'voxsten.exe',
    'flutter_windows.dll',
    'gigaam_desktop_lib.dll',
    'native_assets.json',
    'data/app.so',
    'data/icudtl.dat',
    'data/flutter_assets/AssetManifest.bin',
    'data/flutter_assets/FontManifest.json',
    'data/flutter_assets/NativeAssetsManifest.json',
    'data/flutter_assets/NOTICES.Z',
    'data/flutter_assets/shaders/ink_sparkle.frag',
    'data/flutter_assets/shaders/stretch_effect.frag',
]
PROVIDERS = ['DirectML.dll', 'onnxruntime_providers_shared.dll']


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


HOST = os.name == 'nt' and sys.platform == 'win32'


def fake_makensis(directory: Path,
                  setup_name='voxsten-0.3.0-windows-x64-setup.exe') -> Path:
    """A makensis stand-in that compiles nothing.

    The contract this pins is *hygiene*, not NSIS compilation: the script the
    packager emits must never write to the live profile, never uninstall user
    data, never auto-launch, and must carry the identity for its mode.
    """
    if HOST:
        body = ('@echo off\n'
                'for %%A in (%1) do set OUT=%%~dpA\n'
                f'> "%OUT%{setup_name}" echo fixture\n')
        name = 'fake-makensis.cmd'
    else:
        body = ('#!/bin/sh\n'
                'd=$(dirname "$1")\n'
                f'printf fixture > "$d/{setup_name}"\n')
        name = 'fake-makensis.sh'
    path = directory / name
    path.write_text(body, encoding='ascii')
    path.chmod(0o755)
    return path


LOCALAPPDATA = r'C:\Users\release\AppData\Local'
PRODUCTION_INSTALL_DIR = LOCALAPPDATA + r'\Programs\software.nzds.voxsten'


def _nsis_tokens(line):
    """Split one NSIS instruction into tokens, keeping quoted strings whole."""
    return re.findall(r'"[^"]*"|\S+', line)


class OnInitSim:
    """Behavioural simulation of the ^Function .onInit^ a recipe emits.

    It runs the real instruction sequence, relative-jump arithmetic included,
    against a fake registry and a fake folder listing: a misrouted jump or a
    missing ownership check then fails exactly where the real installer would
    install, upgrade or refuse. Nothing is compiled or written to disk.
    """

    _VAR = re.compile(r'\$[A-Za-z0-9]+')

    def __init__(self, script, installdir):
        self.installdir = installdir
        self.env = {'LOCALAPPDATA': LOCALAPPDATA}
        self.registry = {}
        self.files = set()
        self.dirs = set()
        self.unreadable = set()
        self.finds = {}
        self.errors = False
        self.vars = {}
        self.messages = []
        self.labels = {}
        self.ops = []
        inside = False
        for raw in script.splitlines():
            line = raw.strip()
            if line == 'Function .onInit':
                inside = True
                continue
            if not inside:
                continue
            if line == 'FunctionEnd':
                break
            if not line or line[0] in ';#':
                continue
            if line.endswith(':'):
                self.labels[line[:-1]] = len(self.ops)
                continue
            self.ops.append(line)
        if not self.ops:
            raise AssertionError('Function .onInit emitted no instructions')

    # -- fake machine state ------------------------------------------------
    def register(self, appid, location):
        self.registry[f'software\\{appid}\\installlocation'.casefold()] = location

    def put_files(self, *names):
        for name in names:
            path = f'{self.installdir}\\{name}'.casefold()
            self.files.add(path)
            # A file cannot sit in a folder that does not exist.
            root = self.installdir.casefold()
            parent = path.rsplit('\\', 1)[0]
            while parent.startswith(root) and parent not in self.dirs:
                self.dirs.add(parent)
                parent = parent.rsplit('\\', 1)[0]

    def make_install_dir(self):
        """The folder exists but holds nothing yet."""
        self.dirs.add(self.installdir.casefold())

    def make_unreadable(self):
        """The folder exists but the installer cannot list it."""
        self.make_install_dir()
        self.unreadable.add(self.installdir.casefold())

    def _expand(self, token):
        text = token[1:-1] if token.startswith('"') and token.endswith('"') else token

        def repl(match):
            name = match.group(0)
            if name == '$INSTDIR':
                return self.installdir
            if name in self.vars:
                return self.vars[name]
            return self.env.get(name[1:].upper(), '')

        return self._VAR.sub(repl, text)

    def _jump(self, target, ip):
        if target == '0':
            return ip + 1
        if target[0] in '+-':
            return ip + int(target)
        if target not in self.labels:
            raise AssertionError(f'.onInit jumps to undeclared label {target!r}')
        return self.labels[target]

    @staticmethod
    def _norm(path):
        # Win32 collapses repeated separators, so the fake must too.
        return re.sub(r'\\{2,}', r'\\', path.casefold()).rstrip('\\')

    def _exists(self, path):
        target = self._norm(path)
        if target.endswith('\\*.*'):
            # A wildcard matches a folder as soon as the folder exists, even
            # when it is empty: that is why it cannot test emptiness.
            root = target[:-len('\\*.*')]
            return (root in self.dirs
                    or any(name.startswith(root + '\\')
                           for name in self.files | self.dirs))
        return target in self.files or target in self.dirs

    def _list_dir(self, root):
        """Native FindFirstFile listing: '.' and '..' then real entries.

        Returns None when the folder cannot be enumerated at all.
        """
        if root in self.unreadable or root not in self.dirs:
            return None
        names = {name[len(root) + 1:].split('\\')[0]
                 for name in self.files | self.dirs
                 if name.startswith(root + '\\')}
        return ['.', '..'] + sorted(names)

    def _execute(self, op, args, ip):
        if op == 'StrCmp':
            equal = (self._expand(args[0]).casefold()
                     == self._expand(args[1]).casefold())
            if equal:
                return self._jump(args[2], ip) if len(args) > 2 else ip + 1
            return self._jump(args[3], ip) if len(args) > 3 else ip + 1
        if op == 'IfFileExists':
            if self._exists(self._expand(args[0])):
                return self._jump(args[1], ip) if len(args) > 1 else ip + 1
            return self._jump(args[2], ip) if len(args) > 2 else ip + 1
        if op == 'ClearErrors':
            self.errors = False
            return ip + 1
        if op == 'IfErrors':
            return self._jump(args[0], ip) if self.errors else ip + 1
        if op in ('FindFirst', 'FindNext'):
            return self._find(op, args, ip)
        if op == 'FindClose':
            self.finds.pop(self.vars.get(args[0]), None)
            return ip + 1
        if op == 'Goto':
            return self._jump(args[0], ip)
        if op == 'MessageBox':
            self.messages.append(self._expand(args[-1]))
            return ip + 1
        if op == 'ReadRegStr':
            key = f'{self._expand(args[2])}\\{self._expand(args[3])}'.casefold()
            if key in self.registry:
                self.vars[args[0]] = self.registry[key]
            return ip + 1
        raise AssertionError(f'.onInit simulation does not model {op!r}')

    def _find(self, op, args, ip):
        handle_reg, name_reg = args[0], args[1]
        if op == 'FindNext':
            find = self.finds.get(self.vars.get(handle_reg))
            if find is None:
                raise AssertionError('FindNext without an open FindFirst')
            find['index'] += 1
            if find['index'] < len(find['entries']):
                self.vars[name_reg] = find['entries'][find['index']]
                self.errors = False
            else:
                self.vars[name_reg] = ''
                self.errors = True
            return ip + 1
        pattern = self._norm(self._expand(args[2]))
        if not pattern.endswith('\\*.*'):
            raise AssertionError(f'unexpected find pattern {pattern!r}')
        if self.vars.get(handle_reg) in self.finds:
            raise AssertionError('FindFirst without FindClose')
        entries = self._list_dir(pattern[:-len('\\*.*')])
        if entries is None:
            self.vars[handle_reg] = ''
            self.vars[name_reg] = ''
            self.errors = True
            return ip + 1
        handle = f'find{len(self.finds) + 1}'
        self.finds[handle] = {'entries': entries, 'index': 0}
        self.vars[handle_reg] = handle
        self.vars[name_reg] = entries[0]
        self.errors = False
        return ip + 1

    def _assert_find_closed(self):
        if self.finds:
            raise AssertionError('.onInit left a find handle open')

    def run(self):
        """Return 'proceed' when .onInit lets the install start, else 'abort'."""
        ip = 0
        steps = 0
        while ip < len(self.ops):
            steps += 1
            if steps > 200:
                raise AssertionError('Function .onInit did not terminate')
            tokens = _nsis_tokens(self.ops[ip])
            if tokens[0] == 'Abort':
                self._assert_find_closed()
                return 'abort'
            ip = self._execute(tokens[0], tokens[1:], ip)
        self._assert_find_closed()
        return 'proceed'



def load_module():
    spec = importlib.util.spec_from_file_location('pv', SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Fixture:
    """A synthetic release runner tree, Rust artifact dir and repo extras."""

    def __init__(self, root: Path, framework=FRAMEWORK, providers=PROVIDERS):
        self.root = root
        self.runner = root / 'flutter_app' / 'build' / 'windows' / 'x64' / 'runner' / 'Release'
        self.rust = root / 'src-tauri' / 'target' / 'release'
        self.out = root / 'dist' / 'voxsten'
        self.extras = root / 'delivery'
        for name in framework:
            self._put(self.runner / name, f'framework:{name}')
        self.set_launch_marker(b'VXLAUNCH:PREVIEW')
        # Flutter releases legitimately ship this next to the assets.
        self._put(self.runner / 'data/flutter_assets/kernel_blob.bin', 'kernel')
        # Rust release: fresh core plus providers; the runner copy is older.
        self._put(self.rust / 'gigaam_desktop_lib.dll', 'FRESH RUST CORE')
        for name in ('DirectML.dll', 'onnxruntime_providers_shared.dll',
                     'onnxruntime_providers_cuda.dll',
                     'onnxruntime_providers_tensorrt.dll',
                     'onnxruntime_providers_nv_tensorrt_rtx.dll'):
            self._put(self.rust / name, f'rust:{name}')
        self._put(self.rust / 'voxsten.exe', 'tauri shell')
        self.crt = root / 'Microsoft.VC143.CRT'
        for name in ('msvcp140.dll', 'msvcp140_1.dll', 'vcruntime140.dll', 'vcruntime140_1.dll'):
            self._put(self.crt / name, f'crt:{name}')
        self._put(self.runner / 'gigaam_desktop_lib.dll', 'stale runner core')
        # Repo extras owned by the delivery package (not the build).
        self._put(self.extras / 'LICENSE', 'MIT License\n')
        self._put(self.extras / 'THIRD_PARTY_NOTICES.md', '# notices\n')
        self._put(self.extras / 'README-RELEASE.md', '# release\n')

    @staticmethod
    def _put(path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf-8')

    def set_launch_marker(self, marker):
        """Replace voxsten.exe with synthetic PE-ish bytes and a marker.

        The packager does not parse PE headers; it requires the raw ASCII
        RCDATA marker Runner.rc compiles into the real executable.
        """
        data = b'MZ\x90\x00' + (marker or b'') + b'\x00' * 8
        (self.runner / 'voxsten.exe').write_bytes(data)

    def say(self, kind):
        return self._put(self.out / f'{kind}', 'x')

    def args(self, out=None):
        return [
            '--runner', str(self.runner),
            '--rust-release', str(self.rust),
            '--vc-redist-dir', str(self.crt),
            '--output', str(out or self.out),
            '--version', '0.3.0',
            '--license', str(self.extras / 'LICENSE'),
            '--notices', str(self.extras / 'THIRD_PARTY_NOTICES.md'),
            '--readme', str(self.extras / 'README-RELEASE.md'),
        ]


class InjectionTests(unittest.TestCase):
    """Illegal inputs must be rejected before any artifact appears."""

    def setUp(self):
        self.mod = load_module()
        self.tmp = Path(tempfile.mkdtemp(prefix='voxsten-pkg-'))
        self.fx = Fixture(self.tmp)
        self.nsfa = None

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_cli(self, extra=(), collide=()):
        import contextlib
        import io
        for name in collide:
            self.fx._put(self.fx.runner / name, 'collide')
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream), contextlib.redirect_stderr(stream):
            code = self.mod.main([*self.fx.args(), *extra])
        return code, stream.getvalue()

    def run_installer(self, extra=(), collide=()):
        fake = fake_makensis(self.tmp)
        import contextlib
        import io
        for name in collide:
            self.fx._put(self.fx.runner / name, 'collide')
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream), contextlib.redirect_stderr(stream):
            code = self.mod.main([*self.fx.args(), '--installer',
                                  '--makensis', str(fake), *extra])
        return code, stream.getvalue()

    def assert_zip_absent(self):
        zips = list(self.fx.out.rglob('*.zip'))
        self.assertEqual(zips, [])

    def test_nested_payload_path_is_rejected(self):
        code, log = self.run_cli(collide=['data/gigaam_desktop_lib.dll'])
        self.assertEqual(code, 2, log)
        self.assertIn('data/gigaam_desktop_lib.dll', log)
        self.assert_zip_absent()

    def test_non_allowlisted_runner_file_is_rejected(self):
        code, log = self.run_cli(collide=['voxsten.pdb'])
        self.assertEqual(code, 2, log)
        self.assertIn('voxsten.pdb', log)
        self.assert_zip_absent()

    def test_missing_framework_part_is_rejected(self):
        (self.fx.runner / 'data/app.so').unlink()
        code, log = self.run_cli()
        self.assertEqual(code, 2, log)
        self.assertIn('data/app.so', log.replace('\\', '/'))
        self.assert_zip_absent()

    def test_stale_runner_core_never_overrides_rust_release(self):
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        z = next(self.fx.out.glob('*.zip'))
        with zipfile.ZipFile(z) as archive:
            self.assertEqual(
                archive.read('gigaam_desktop_lib.dll'), b'FRESH RUST CORE')

    def test_artifact_filename_mentions_version_and_arch(self):
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        zips = [p.name for p in self.fx.out.glob('*.zip')]
        self.assertEqual(len(zips), 1, log)
        self.assertRegex(zips[0], r'^voxsten-0\.3\.0-windows-x64-portable\.zip$')


def _args(fx, preview_home=''):
    argv = fx.args()
    if preview_home:
        argv += ['--preview-home', preview_home]
    return load_module().parse_args(argv)


class PayloadTests(InjectionTests):
    """ZIP carries exactly the approved files plus the manifest."""

    def names(self):
        z = next(self.fx.out.glob('*-portable.zip'))
        with zipfile.ZipFile(z) as archive:
            return archive.namelist()

    def test_portable_payload_is_the_approved_set(self):
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        names = self.names()
        for name in FRAMEWORK + PROVIDERS:
            self.assertIn(name, names)
        self.assertIn('data/flutter_assets/kernel_blob.bin', names)
        self.assertIn('LICENSE', names)
        self.assertIn('SHA256SUMS.txt', names)
        self.assertNotIn('voxsten.exe.pdb', names)
        self.assertNotIn('data/gigaam_desktop_lib.dll', names)

    def test_optional_provider_only_with_explicit_flag(self):
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        self.assertNotIn('onnxruntime_providers_cuda.dll', self.names())
        code, log = self.run_cli(extra=['--include-provider',
                                        'onnxruntime_providers_cuda.dll'])
        self.assertEqual(code, 0, log)
        self.assertIn('onnxruntime_providers_cuda.dll', self.names())

    def test_manifest_is_canonical_sha256_and_sizes(self):
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        z = next(self.fx.out.glob('*-portable.zip'))
        text = (self.fx.out / 'SHA256SUMS.txt').read_text(encoding='ascii')
        self.assertEqual(text, f'{sha(z)}  {z.name}\n')
        with zipfile.ZipFile(z) as archive:
            entries = [line.split('  ') for line in
                       archive.read('SHA256SUMS.txt').decode('ascii').splitlines()]
            self.assertEqual({e[1] for e in entries}, set(archive.namelist()) - {'SHA256SUMS.txt'})
            for digest, name in entries:
                self.assertEqual(
                    digest, hashlib.sha256(archive.read(name)).hexdigest(), name)
            manifest = json.loads(archive.read('MANIFEST.json'))
        self.assertEqual(manifest['artifact'], z.name)
        self.assertEqual(manifest['signing']['status'], 'unsigned')
        self.assertIs(manifest['weights_or_credentials_included'], False)
        self.assertEqual(set(manifest['files']),
                         {n for _, n in entries} - {'MANIFEST.json'})

    def test_preview_home_recorded_in_installer_manifest(self):
        code, log = self.run_installer(extra=['--preview-home',
                                              r'D:\VoxstenPreview'])
        self.assertEqual(code, 0, log)
        z = next(self.fx.out.glob('*-portable.zip'))
        with zipfile.ZipFile(z) as archive:
            manifest = json.loads(archive.read('MANIFEST.json'))
        installer = manifest['installer']
        self.assertEqual(installer['preview_home'], r'D:\VoxstenPreview')
        self.assertIs(installer['live_identity_written'], False)
        self.assertIs(installer['uninstall_removes_data'], False)
        self.assertIs(installer['autolaunch'], False)
        self.assertEqual(installer['signing_status'], 'unsigned')


class InstallerTests(InjectionTests):
    """NSIS recipe: distinct preview identity, no live writes, no launch."""

    def render(self, preview_home=r'D:\VoxstenPreview'):
        args = _args(self.fx, preview_home)
        return self.mod.build_plan(args), self.mod.render_nsis(args)

    def test_recipe_uses_distinct_preview_identity(self):
        plan, script = self.render()
        self.assertIn(r'D:\VoxstenPreview', script)
        self.assertIn('VØXSTEN Preview', script)
        self.assertIn('software.nzds.voxsten.preview', script)
        for live in ('Roaming\\software.nzds.voxsten', 'Roaming\\com.voxtrace',
                     'Roaming\\ru.gigaam', 'Local\\software.nzds.voxsten',
                     'Local\\com.voxtrace', 'Local\\ru.gigaam'):
            self.assertNotIn(live, script)

    def test_recipe_never_deletes_data_or_launches(self):
        plan, script = self.render(preview_home='')
        for forbidden in ('$APPDATA', '$PROFILE', 'Roaming', 'RMDir /r',
                          'gigaam.sqlite3'):
            self.assertNotIn(forbidden, script)
        # $LOCALAPPDATA appears exactly twice: the install dir and the default
        # preview home. Neither is a live profile tree.
        self.assertIn('InstallDir "$LOCALAPPDATA\\Programs\\software.nzds.voxsten.preview"', script)
        self.assertEqual(script.count('%LOCALAPPDATA%'), 1)
        self.assertNotRegex(script, r'(?i)\n\s*(Exec|ExecWait|MUI_FINISHPAGE_RUN)\b')
        self.assertIn('Delete "$INSTDIR\\data\\*.*"', script)
        self.assertIn('RMDir "$INSTDIR"', script)

    def test_recipe_packages_every_plan_file(self):
        # The staged payload's top-level files and directory must be what the
        # NSIS recipe recurses over; nothing in the plan may be left out.
        plan, script = self.render()
        self.assertIn('File /r "payload\\*.*"', script)
        self.assertIn('SetOutPath "$INSTDIR"', script)
        # The staged payload must hold every planned file, because the
        # recipe compiles exactly `payload\*.*` into $INSTDIR.
        self.mod.add_preview_guidance(plan)
        staged = dict(plan.files_for_archive())
        self.assertIn('voxsten.exe', staged)
        self.assertIn('gigaam_desktop_lib.dll', staged)
        self.assertIn('data/flutter_assets/AssetManifest.bin', staged)
        self.assertGreater(len(staged), 16)
        self.assertEqual(script.count('File /r'), 1)

    def test_installer_exe_is_manifested_unsigned(self):
        code, log = self.run_installer()
        self.assertEqual(code, 0, log)
        setup = self.fx.out / 'voxsten-0.3.0-windows-x64-setup.exe'
        text = (self.fx.out / 'SHA256SUMS.txt').read_text(encoding='ascii')
        self.assertIn(f'{sha(setup)}  {setup.name}', text)
        with zipfile.ZipFile(next(self.fx.out.glob('*-portable.zip'))) as a:
            manifest = json.loads(a.read('MANIFEST.json'))
        self.assertEqual(manifest['installer']['app_id'],
                         'software.nzds.voxsten.preview')
        self.assertEqual(manifest['installer']['signing_status'], 'unsigned')

    def test_qa_bundle_rejected_even_for_installer(self):
        code, log = self.run_installer(collide=['gigaam_desktop_lib.pdb'])
        self.assertEqual(code, 2, log)
        self.assertEqual(list(self.fx.out.rglob('*.exe')), [])

    def test_missing_makensis_fails_clearly(self):
        code, log = self.run_cli(extra=['--installer', '--makensis',
                                        str(self.tmp / 'nope.exe')])
        self.assertEqual(code, 2, log)
        self.assertIn('--makensis', log)
        self.assertEqual(list(self.fx.out.rglob('*.exe')), [])
        self.assertEqual(list(self.fx.out.rglob('*-portable.zip')), [])


def synthetic_pins(files):
    """Injected pin table for small in-memory fixtures (never real weights)."""
    return tuple((name, len(data), hashlib.sha256(data).hexdigest())
                 for name, data in files.items())


ESSENTIAL_FIXTURES = {
    'v3_e2e_ctc.int8.onnx': b'synthetic-ASR-int8-bytes',
    'v3_e2e_ctc_vocab.txt': b'synthetic-vocab-bytes',
    'silero_vad.onnx': b'synthetic-silero-vad-bytes',
}


class EssentialModelTests(unittest.TestCase):
    """--essential-model-dir: pinned, verified, fail-closed model payload."""

    def setUp(self):
        self.mod = load_module()
        self.tmp = Path(tempfile.mkdtemp(prefix='voxsten-pkg-'))
        self.fx = Fixture(self.tmp)
        self.real_pins = self.mod.ESSENTIAL_MODELS

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_cli(self, extra=()):
        import contextlib
        import io
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream), contextlib.redirect_stderr(stream):
            code = self.mod.main([*self.fx.args(), *extra])
        return code, stream.getvalue()

    def run_installer(self, extra=()):
        fake = fake_makensis(self.tmp)
        import contextlib
        import io
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream), contextlib.redirect_stderr(stream):
            code = self.mod.main([*self.fx.args(), '--installer',
                                  '--makensis', str(fake), *extra])
        return code, stream.getvalue()

    def assert_zip_absent(self):
        self.assertEqual(list(self.fx.out.rglob('*.zip')), [])

    def model_dir(self):
        directory = self.tmp / 'essential-models'
        directory.mkdir(parents=True, exist_ok=True)
        for name, data in ESSENTIAL_FIXTURES.items():
            (directory / name).write_bytes(data)
        self.mod.ESSENTIAL_MODELS = synthetic_pins(ESSENTIAL_FIXTURES)
        return directory

    def archive(self):
        z = next(self.fx.out.glob('*-portable.zip'))
        return zipfile.ZipFile(z)

    def test_essential_payload_stages_only_pinned_files_under_models_essential(self):
        directory = self.model_dir()
        code, log = self.run_cli(extra=['--essential-model-dir', str(directory)])
        self.assertEqual(code, 0, log)
        with self.archive() as archive:
            names = archive.namelist()
            expected = {f'models/essential/{n}' for n in ESSENTIAL_FIXTURES}
            self.assertEqual({n for n in names if n.startswith('models/')},
                             expected)
            for name, data in ESSENTIAL_FIXTURES.items():
                self.assertEqual(archive.read(f'models/essential/{name}'), data)
            manifest = json.loads(archive.read('MANIFEST.json'))
        self.assertIs(manifest['weights_or_credentials_included'], True)
        models = manifest['models']
        self.assertIs(models['essential_included'], True)
        self.assertEqual(models['subdir'], 'models/essential')
        self.assertEqual(set(models['files']), set(ESSENTIAL_FIXTURES))
        self.assertIs(models['runtime_loading'], False)

    def test_cli_without_model_dir_bundles_no_models(self):
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        with self.archive() as archive:
            names = archive.namelist()
            manifest = json.loads(archive.read('MANIFEST.json'))
        self.assertEqual([n for n in names if n.startswith('models/')], [])
        self.assertIs(manifest['weights_or_credentials_included'], False)
        self.assertIs(manifest['models']['essential_included'], False)

    def test_corrupt_essential_hash_fails_closed(self):
        directory = self.model_dir()
        target = directory / 'silero_vad.onnx'
        original = target.read_bytes()
        target.write_bytes(b'X' * len(original))       # same size, wrong hash
        code, log = self.run_cli(extra=['--essential-model-dir', str(directory)])
        self.assertEqual(code, 2, log)
        self.assertIn('silero_vad.onnx', log)
        self.assertIn('SHA256', log)
        self.assert_zip_absent()

    def test_truncated_essential_size_fails_closed(self):
        directory = self.model_dir()
        target = directory / 'v3_e2e_ctc_vocab.txt'
        target.write_bytes(target.read_bytes()[:-3])
        code, log = self.run_cli(extra=['--essential-model-dir', str(directory)])
        self.assertEqual(code, 2, log)
        self.assertIn('v3_e2e_ctc_vocab.txt', log)
        self.assertIn('size', log.lower())
        self.assert_zip_absent()

    def test_incomplete_essential_set_fails_closed(self):
        directory = self.model_dir()
        (directory / 'silero_vad.onnx').unlink()
        code, log = self.run_cli(extra=['--essential-model-dir', str(directory)])
        self.assertEqual(code, 2, log)
        self.assertIn('silero_vad.onnx', log)
        self.assertIn('missing', log.lower())
        self.assert_zip_absent()

    def test_missing_essential_directory_fails_closed(self):
        code, log = self.run_cli(extra=['--essential-model-dir',
                                        str(self.tmp / 'does-not-exist')])
        self.assertEqual(code, 2, log)
        self.assertIn('essential model directory not found', log)
        self.assert_zip_absent()

    def test_validation_honours_injected_pins(self):
        directory = self.model_dir()
        staged = self.mod.validate_essential_model_dir(directory)
        # Verified bytes come back, never a path that could be re-read later.
        self.assertEqual(staged, list(ESSENTIAL_FIXTURES.items()))
        # Explicit pins override the module table; the real 227 MB pins reject
        # the tiny synthetic fixture on size alone (no weights downloaded).
        with self.assertRaises(self.mod.PackagingError):
            self.mod.validate_essential_model_dir(directory,
                                                  pins=self.real_pins)
        self.mod.ESSENTIAL_MODELS = self.real_pins
        with self.assertRaises(self.mod.PackagingError):
            self.mod.validate_essential_model_dir(directory)

    def test_essential_payload_reaches_installer_plan(self):
        directory = self.model_dir()
        code, log = self.run_installer(
            extra=['--essential-model-dir', str(directory)])
        self.assertEqual(code, 0, log)
        setup = self.fx.out / 'voxsten-0.3.0-windows-x64-setup.exe'
        self.assertTrue(setup.is_file())
        args = self.mod.parse_args([*self.fx.args(),
                                    '--essential-model-dir', str(directory)])
        staged = dict(self.mod.build_plan(args).files_for_archive())
        for name in ESSENTIAL_FIXTURES:
            self.assertIn(f'models/essential/{name}', staged)


class EssentialPinsSourceTests(unittest.TestCase):
    """The constant must equal the canonical Rust pin table and MODEL.md."""

    def test_essential_pins_match_model_manager_and_docs(self):
        mod = load_module()
        repo = SCRIPT.parent.parent
        rust = (repo / 'src-tauri' / 'src' / 'model_manager.rs').read_text(
            encoding='utf-8')
        pinned = {}
        for match in re.finditer(
                r'name:\s*"([^"]+)",\s*url:\s*"[^"]*",\s*bytes:\s*([\d_]+),'
                r'\s*sha256:\s*"([a-f0-9]{64})"', rust):
            pinned[match.group(1)] = (
                int(match.group(2).replace('_', '')), match.group(3))
        doc = (repo / 'docs' / 'MODEL.md').read_text(encoding='utf-8')
        documented = {}
        for line in doc.splitlines():
            match = re.search(
                r'`([^`]+)`.*?\|\s*([\d,]+)\s*\|\s*`([a-f0-9]{64})`\s*\|',
                line)
            if match:
                documented[match.group(1)] = (
                    int(match.group(2).replace(',', '')), match.group(3))
        self.assertEqual(len(mod.ESSENTIAL_MODELS), 3)
        for name, size, digest in mod.ESSENTIAL_MODELS:
            self.assertEqual(pinned.get(name), (size, digest), name)
            self.assertEqual(documented.get(name), (size, digest), name)


class ValidatedByteBindingTests(EssentialModelTests):
    """Bytes written to ZIP/installer/installer-staging are the verified ones.

    A run may only ever ship the bytes whose exact length and SHA-256 matched
    the accepted pins, even if the source directory changes after the plan was
    created. Everything here stays a benign in-workspace synthetic fixture.
    """

    def plan_for(self, directory):
        args = self.mod.parse_args(
            [*self.fx.args(), '--essential-model-dir', str(directory)])
        plan = self.mod.build_plan(args)
        self.mod.add_preview_guidance(plan)
        return args, plan

    def mutate_sources(self, directory):
        # Same byte counts, different content: a re-read would notice nothing
        # but the digest, and the manifest would then disagree with the pins.
        for name, data in ESSENTIAL_FIXTURES.items():
            (directory / name).write_bytes(b'X' * len(data))

    def test_portable_ships_verified_bytes_after_source_mutation(self):
        directory = self.model_dir()
        args, plan = self.plan_for(directory)
        self.mutate_sources(directory)
        zip_path = self.fx.out / 'voxsten-0.3.0-windows-x64-portable.zip'
        self.fx.out.mkdir(parents=True, exist_ok=True)
        self.mod.write_portable(zip_path, plan, args)
        with zipfile.ZipFile(zip_path) as archive:
            manifest = json.loads(archive.read('MANIFEST.json'))
            sums = archive.read('SHA256SUMS.txt').decode('ascii')
            for name, data in ESSENTIAL_FIXTURES.items():
                entry = f'models/essential/{name}'
                self.assertEqual(archive.read(entry), data, entry)
                self.assertEqual(manifest['files'][entry]['sha256'],
                                 hashlib.sha256(data).hexdigest(), entry)
                self.assertIn(f'{hashlib.sha256(data).hexdigest()}  {entry}',
                              sums)

    def test_installer_staging_ships_verified_bytes_after_source_mutation(self):
        directory = self.model_dir()
        fake = self.tmp / 'makensis.exe'
        fake.touch()
        recorded = {}
        args = self.mod.parse_args(
            [*self.fx.args(), '--installer', '--makensis', str(fake),
             '--essential-model-dir', str(directory)])
        plan = self.mod.build_plan(args)
        self.mutate_sources(directory)
        self.fx.out.mkdir(parents=True, exist_ok=True)
        setup = self.fx.out / 'voxsten-0.3.0-windows-x64-setup.exe'

        def record_compiler_input(command, *, cwd, **_):
            self.assertEqual(Path(command[0]), fake)
            root = cwd / 'payload' / 'models' / 'essential'
            recorded.update({p.name: p.read_bytes() for p in root.iterdir()})
            (cwd / setup.name).write_bytes(b'fixture')
            return subprocess.CompletedProcess(command, 0)

        with mock.patch.object(self.mod.subprocess, 'run',
                               side_effect=record_compiler_input):
            self.mod.write_installer(args, plan, setup)
        self.assertEqual(recorded, ESSENTIAL_FIXTURES)
        self.assertEqual(setup.read_bytes(), b'fixture')


class ProductionPackagingTests(EssentialModelTests):
    """--production: branded, verified, and never preview-labeled."""

    def set_up_production(self, marker=b'VXLAUNCH:PRODUCTION'):
        directory = self.model_dir()
        self.fx.set_launch_marker(marker)
        return directory

    def test_production_rejects_missing_cuda_provider(self):
        (self.fx.rust / 'onnxruntime_providers_cuda.dll').unlink(missing_ok=True)
        code, log = self.run_production()
        self.assertEqual(code, 2, log)
        self.assertIn('onnxruntime_providers_cuda.dll', log)
        self.assert_zip_absent()

    def test_production_contains_cuda_and_app_local_crt(self):
        code, log = self.run_production()
        self.assertEqual(code, 0, log)
        with zipfile.ZipFile(next(self.fx.out.glob('*-portable.zip'))) as archive:
            self.assertTrue({'onnxruntime_providers_cuda.dll', 'msvcp140.dll',
                             'msvcp140_1.dll', 'vcruntime140.dll',
                             'vcruntime140_1.dll'} <= set(archive.namelist()))

    def run_production(self, extra=(), marker=b'VXLAUNCH:PRODUCTION'):
        directory = self.set_up_production(marker)
        return self.run_cli(extra=['--production', '--essential-model-dir',
                                   str(directory), *extra])

    def production_args(self):
        directory = self.set_up_production()
        return self.mod.parse_args(
            [*self.fx.args(), '--production', '--essential-model-dir',
             str(directory)])

    def test_production_package_is_branded_and_preview_free(self):
        directory = self.set_up_production()
        self.fx.set_launch_marker(b'VXLAUNCH:PRODUCTION')
        exe = (self.fx.runner / 'voxsten.exe').read_bytes()
        code, log = self.run_cli(
            extra=['--production', '--essential-model-dir', str(directory)])
        self.assertEqual(code, 0, log)
        artifacts = sorted(p.name for p in self.fx.out.iterdir())
        self.assertIn('voxsten-0.3.0-windows-x64-production-portable.zip',
                      artifacts)
        self.assertFalse([n for n in artifacts if n.endswith('-setup.exe')])
        self.assertFalse([n for n in artifacts
                          if n == 'voxsten-0.3.0-windows-x64-portable.zip'])
        with zipfile.ZipFile(self.fx.out /
                             'voxsten-0.3.0-windows-x64-production-portable.zip') as archive:
            names = set(archive.namelist())
            self.assertIn('README-PRODUCTION.md', names)
            self.assertNotIn('README-PREVIEW.md', names)
            self.assertNotIn('start-preview.cmd', names)
            self.assertEqual(archive.read('voxsten.exe'), exe)
            self.assertEqual(
                {n for n in names if n.startswith('models/')},
                {f'models/essential/{n}' for n in ESSENTIAL_FIXTURES})
            manifest = json.loads(archive.read('MANIFEST.json'))
            readme = archive.read('README-PRODUCTION.md').decode('utf-8')
        self.assertNotIn('Preview', readme)
        self.assertIn('verified by exact byte count and SHA-256', readme)
        self.assertIn('unsigned', readme)
        self.assertIn('SHA256SUMS.txt', readme)
        self.assertEqual(manifest['launch_mode']['mode'], 'production')
        self.assertEqual(manifest['launch_mode']['marker'],
                         'VXLAUNCH:PRODUCTION')
        self.assertIs(manifest['launch_mode']['verified_from_exe'], True)
        self.assertNotIn('preview', manifest)
        self.assertEqual(manifest['production']['autolaunch'], False)
        self.assertIs(manifest['models']['essential_included'], True)
        self.assertEqual(set(manifest['models']['files']),
                         set(ESSENTIAL_FIXTURES))
        self.assertIsNone(manifest['models']['runtime_loading'])
        self.assertEqual(manifest['signing']['status'], 'unsigned')

    def test_production_requires_verified_essential_payload(self):
        self.fx.set_launch_marker(b'VXLAUNCH:PRODUCTION')
        code, log = self.run_cli(extra=['--production'])
        self.assertEqual(code, 2, log)
        self.assertIn('--essential-model-dir', log)
        self.assert_zip_absent()
        self.assertEqual(list(self.fx.out.rglob('*.exe')), [])

    def test_production_refuses_preview_runner(self):
        code, log = self.run_production(marker=b'VXLAUNCH:PREVIEW')
        self.assertEqual(code, 2, log)
        self.assertIn('production runner', log)
        self.assert_zip_absent()
        self.assertEqual(list(self.fx.out.rglob('*.exe')), [])

    def test_production_refuses_unmarked_runner(self):
        code, log = self.run_production(marker=None)
        self.assertEqual(code, 2, log)
        self.assertIn('production runner', log)
        self.assert_zip_absent()

    def test_preview_refuses_production_runner(self):
        directory = self.model_dir()
        self.fx.set_launch_marker(b'VXLAUNCH:PRODUCTION')
        code, log = self.run_cli(
            extra=['--essential-model-dir', str(directory)])
        self.assertEqual(code, 2, log)
        self.assertIn('must not be packaged as preview', log)
        self.assert_zip_absent()

    def test_preview_without_marker_stays_backward_compatible(self):
        directory = self.model_dir()
        self.fx.set_launch_marker(None)
        code, log = self.run_cli(
            extra=['--essential-model-dir', str(directory)])
        self.assertEqual(code, 0, log)
        with zipfile.ZipFile(self.fx.out /
                             'voxsten-0.3.0-windows-x64-portable.zip') as archive:
            manifest = json.loads(archive.read('MANIFEST.json'))
            names = set(archive.namelist())
        self.assertIn('start-preview.cmd', names)
        self.assertIn('README-PREVIEW.md', names)
        self.assertEqual(manifest['launch_mode']['mode'], 'preview')
        self.assertIs(manifest['launch_mode']['verified_from_exe'], False)
        self.assertEqual(manifest['preview']['env'],
                         ['VOXSTEN_PROFILE_BASE', 'VOXSTEN_TEST_KEYRING'])

    def test_production_installer_is_branded_and_profile_safe(self):
        directory = self.set_up_production()
        self.fx.set_launch_marker(b'VXLAUNCH:PRODUCTION')
        fake = fake_makensis(
            self.tmp, 'voxsten-0.3.0-windows-x64-production-setup.exe')
        import contextlib
        import io
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream), contextlib.redirect_stderr(stream):
            code = self.mod.main(
                [*self.fx.args(), '--production', '--installer',
                 '--makensis', str(fake), '--essential-model-dir',
                 str(directory)])
        log = stream.getvalue()
        self.assertEqual(code, 0, log)
        setup = self.fx.out / 'voxsten-0.3.0-windows-x64-production-setup.exe'
        self.assertTrue(setup.is_file())
        sums = (self.fx.out / 'SHA256SUMS.txt').read_text(encoding='ascii')
        self.assertIn(f'{sha(setup)}  {setup.name}', sums)
        with zipfile.ZipFile(
                self.fx.out /
                'voxsten-0.3.0-windows-x64-production-portable.zip') as archive:
            manifest = json.loads(archive.read('MANIFEST.json'))
        installer = manifest['installer']
        self.assertEqual(installer['app_id'], 'software.nzds.voxsten')
        self.assertIn('VØXSTEN', installer['display_name'])
        self.assertNotIn('Preview', installer['display_name'])
        self.assertIs(installer['autolaunch'], False)
        self.assertIs(installer['uninstall_removes_data'], False)
        self.assertIs(installer['profile_written'], False)
        self.assertIs(installer['upgrade_preserves_profile'], True)
        self.assertEqual(installer['signing_status'], 'unsigned')
        self.assertNotIn('preview_home', installer)

    def test_production_recipe_keeps_profiles_and_never_launches(self):
        script = self.mod.render_nsis_production(self.production_args())
        self.assertIn('!define APPID "software.nzds.voxsten"', script)
        self.assertIn(
            'InstallDir "$LOCALAPPDATA\\Programs\\software.nzds.voxsten"',
            script)
        self.assertIn('Name "VØXSTEN ${VERSION}"', script)
        self.assertIn('DisplayName" "VØXSTEN (${VERSION})', script)
        self.assertNotIn('start-preview', script)
        self.assertNotIn('$DESKTOP', script)
        self.assertIn('CreateShortCut "$SMPROGRAMS\\VØXSTEN\\VØXSTEN.lnk"',
                      script)
        self.assertIn('Delete "$SMPROGRAMS\\VØXSTEN\\VØXSTEN.lnk"',
                      script)
        self.assertNotIn('software.nzds.voxsten.preview\\', script)
        self.assertNotIn('Programs\\software.nzds.voxsten.preview', script)
        self.assertIn('ReadRegStr $1 HKCU "Software\\software.nzds.voxsten'
                      '.preview" "InstallLocation"', script)
        self.assertIn('holds a VØXSTEN Preview install', script)
        for forbidden in ('$APPDATA', '$PROFILE', 'Roaming', 'RMDir /r',
                          'gigaam.sqlite3'):
            self.assertNotIn(forbidden, script)
        self.assertNotRegex(script, r'(?i)\n\s*(Exec|ExecWait|MUI_FINISHPAGE_RUN)\b')
        # Upgrade is allowed only for the folder this identity recorded; an
        # unowned non-empty folder is refused.
        self.assertIn('ReadRegStr $0 HKCU "Software\\software.nzds.voxsten"',
                      script)
        self.assertIn('StrCmp $0 "" unregistered', script)
        self.assertIn('StrCmp $0 "$INSTDIR" proceed', script)
        self.assertIn('is not empty and does not hold a VØXSTEN install', script)
        # Emptiness needs enumeration: IfFileExists only proves existence.
        self.assertIn('ClearErrors', script)
        self.assertIn('FindFirst $0 $1 "$INSTDIR', script)
        self.assertIn('FindNext $0 $1', script)
        self.assertIn('FindClose $0', script)
        self.assertIn('StrCmp $1 "." inspect_next', script)
        self.assertIn('StrCmp $1 ".." inspect_next', script)
        self.assertIn('IfErrors inspect_failed', script)
        # Uninstall removes only program files and preserves user data.
        self.assertIn('@PAYLOAD_CLEANUP@', script)
        self.assertIn('Your library, settings and credentials were kept',
                      script)
        self.assertIn('DeleteRegValue HKCU "Software\\software.nzds.voxsten" '
                      '"InstallLocation"', script)
        self.assertNotIn('DeleteRegKey HKCU "Software\\software.nzds.voxsten"',
                         script)

    def on_init(self):
        script = self.mod.render_nsis_production(self.production_args())
        return OnInitSim(script, PRODUCTION_INSTALL_DIR)

    def test_absent_default_folder_installs(self):
        """No folder and no registry key: nothing to protect, so install."""
        sim = self.on_init()
        self.assertEqual(sim.run(), 'proceed', sim.messages)

    def test_existing_empty_default_folder_installs(self):
        """An existing folder with no entries is not an occupied folder."""
        sim = self.on_init()
        sim.make_install_dir()
        self.assertEqual(sim.run(), 'proceed', sim.messages)

    def test_existing_folder_with_only_a_subdirectory_is_refused(self):
        """A subdirectory is a real entry even with no top-level file."""
        sim = self.on_init()
        sim.put_files(r'data\\app.so')
        self.assertEqual(sim.run(), 'abort')
        self.assertIn('is not empty', ' '.join(sim.messages))

    def test_existing_folder_that_cannot_be_listed_is_refused(self):
        """Fail closed: a folder that cannot be enumerated is not empty."""
        sim = self.on_init()
        sim.make_unreadable()
        self.assertEqual(sim.run(), 'abort')
        self.assertIn('cannot be inspected and is not known to be empty',
                      ' '.join(sim.messages))

    def test_preview_owned_folder_is_refused(self):
        sim = self.on_init()
        sim.register(self.mod.PREVIEW_ID, PRODUCTION_INSTALL_DIR)
        sim.register(self.mod.PRODUCTION_ID, PRODUCTION_INSTALL_DIR)
        sim.put_files('voxsten.exe', 'uninstall.exe')
        self.assertEqual(sim.run(), 'abort')
        self.assertIn('Preview install', ' '.join(sim.messages))

    def test_unregistered_nonempty_folder_with_both_files_is_refused(self):
        """Two familiar filenames are not proof of ownership."""
        sim = self.on_init()
        sim.put_files('voxsten.exe', 'uninstall.exe')
        self.assertEqual(sim.run(), 'abort')
        self.assertIn('is not empty', ' '.join(sim.messages))

    def test_unregistered_folder_with_user_files_is_refused(self):
        sim = self.on_init()
        sim.put_files('notes.txt')
        self.assertEqual(sim.run(), 'abort')
        self.assertIn('is not empty', ' '.join(sim.messages))

    def test_registered_same_folder_upgrades(self):
        sim = self.on_init()
        sim.register(self.mod.PRODUCTION_ID, PRODUCTION_INSTALL_DIR)
        sim.put_files('voxsten.exe', 'uninstall.exe', r'data\app.so')
        self.assertEqual(sim.run(), 'proceed', sim.messages)

    def test_registered_other_location_is_refused(self):
        sim = self.on_init()
        sim.register(self.mod.PRODUCTION_ID, r'C:\VoxstenOld')
        self.assertEqual(sim.run(), 'abort')
        self.assertIn(r'already installed at C:\VoxstenOld', ' '.join(sim.messages))

    def test_on_init_has_no_relative_jumps(self):
        sim = self.on_init()
        relative = [op for op in sim.ops if re.search(r'\s[+-]\d+\s*$', op)]
        self.assertEqual(relative, [], 'use named labels, not relative jumps')

    def test_production_conflicts_with_preview_home(self):
        directory = self.set_up_production()
        self.fx.set_launch_marker(b'VXLAUNCH:PRODUCTION')
        code, log = self.run_cli(
            extra=['--production', '--essential-model-dir', str(directory),
                   '--preview-home', r'D:\VoxstenPreview'])
        self.assertEqual(code, 2, log)
        self.assertIn('conflicts with --preview-home', log)
        self.assert_zip_absent()

    def test_launch_marker_reader_requires_one_unambiguous_marker(self):
        mod = self.mod
        self.assertEqual(
            mod.launch_mode_from_exe(b'..VXLAUNCH:PRODUCTION..'), 'production')
        self.assertEqual(
            mod.launch_mode_from_exe(b'..VXLAUNCH:PREVIEW..'), 'preview')
        self.assertIsNone(mod.launch_mode_from_exe(b'MZ with no marker'))
        both = b'VXLAUNCH:PRODUCTION VXLAUNCH:PREVIEW'
        self.assertIsNone(mod.launch_mode_from_exe(both))
        self.assertIsNone(mod.launch_mode_from_exe(b'VXLAUNCH:PREVIEW' * 2))
        with self.assertRaises(mod.PackagingError):
            mod.verify_runner_launch_mode(both, production=True)
        with self.assertRaises(mod.PackagingError):
            mod.verify_runner_launch_mode(b'VXLAUNCH:PREVIEW',
                                          production=True)

    def test_runner_rc_compiles_macro_selected_ascii_marker(self):
        rc = (SCRIPT.parent.parent / 'flutter_app' / 'windows' / 'runner' /
              'Runner.rc').read_text(encoding='utf-8')
        self.assertIn('VOXSTEN_PRODUCTION_LAUNCH', rc)
        self.assertIn(
            '#if defined(VOXSTEN_PRODUCTION_LAUNCH) && '
            'VOXSTEN_PRODUCTION_LAUNCH', rc)
        self.assertIn('VXLAUNCH:PRODUCTION', rc)
        self.assertIn('VXLAUNCH:PREVIEW', rc)
        self.assertEqual(rc.count('1000 RCDATA'), 2)
        self.assertGreaterEqual(rc.count('#if defined(VOXSTEN_PRODUCTION_LAUNCH)'),
                                1)


if __name__ == '__main__':
    unittest.main()
