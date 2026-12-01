"""Acceptance tests for stage_voxsten_android_essential.py.

Every fixture is synthetic: tiny byte blobs whose pins are computed at test
time. No real weights, no Android SDK, no APK build, no network, no device.
These tests pin the staging contract: exact pinned bytes, exact entry sets, one
source of truth, atomic all-or-nothing publish, idempotent re-runs, owned
scratch space, and fail-closed refusal to destroy existing or foreign assets.
"""
import contextlib
import hashlib
import importlib.util
import io
import shutil
import sys
import tempfile
import unittest
import warnings
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPT = HERE.parent / 'stage_voxsten_android_essential.py'
PACKAGER = HERE.parent / 'package_voxsten_flutter.py'

REPO_REL = Path('flutter_app') / 'android' / 'app' / 'src' / 'main' \
    / 'assets' / 'models' / 'essential'
ASSETS_REL = Path('flutter_app') / 'android' / 'app' / 'src' / 'main' / 'assets'
APK_PREFIX = 'assets/models/essential'

FIXTURES = {
    'v3_e2e_ctc.int8.onnx': b'synthetic-ASR-int8-bytes',
    'v3_e2e_ctc_vocab.txt': b'synthetic-vocab-bytes',
    'silero_vad.onnx': b'synthetic-silero-vad-bytes',
}


def load_module(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def synthetic_pins(files):
    return tuple((name, len(data), hashlib.sha256(data).hexdigest())
                 for name, data in files.items())


class StageEssentialTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_module(SCRIPT, 'stage_voxsten_android_essential')
        self.real_pins = self.mod.ESSENTIAL_MODELS
        self.tmp = Path(tempfile.mkdtemp(prefix='voxsten-stage-'))
        self.repo = self.tmp / 'repo'
        self.models = self.tmp / 'models'
        self.models.mkdir(parents=True)
        for name, data in FIXTURES.items():
            (self.models / name).write_bytes(data)
        self.mod.ESSENTIAL_MODELS = synthetic_pins(FIXTURES)
        self.target = self.repo / REPO_REL
        self.assets = self.repo / ASSETS_REL

    def tearDown(self):
        self.mod.ESSENTIAL_MODELS = self.real_pins
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_cli(self, extra=()):
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream), \
                contextlib.redirect_stderr(stream):
            code = self.mod.main(['--model-dir', str(self.models),
                                  '--repo-root', str(self.repo), *extra])
        return code, stream.getvalue()

    def staging_dirs(self):
        """Scratch trees a build may own, anywhere it is allowed to create one."""
        found = []
        for root in (self.target.parent, self.repo / ASSETS_REL.parent):
            if not root.is_dir():
                continue
            found.extend(p.name for p in root.iterdir()
                         if p.name.startswith(self.mod.STAGING_TAG))
        return sorted(found)

    # -- happy path -------------------------------------------------------

    def test_stages_exactly_pinned_files_into_assets_models_essential(self):
        (self.models / 'unrelated.bin').write_bytes(b'ignore me')
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        self.assertTrue(self.target.is_dir())
        self.assertEqual(sorted(p.name for p in self.target.iterdir()),
                         sorted(FIXTURES))
        for name, data in FIXTURES.items():
            self.assertEqual((self.target / name).read_bytes(), data)

    def test_second_run_is_idempotent_and_preserves_bytes(self):
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        before = {p.name: p.read_bytes() for p in self.target.iterdir()}
        code2, log2 = self.run_cli()
        self.assertEqual(code2, 0, log2)
        self.assertIn('idempotent', log2)
        after = {p.name: p.read_bytes() for p in self.target.iterdir()}
        self.assertEqual(before, after)

    # -- refuse to destroy existing assets --------------------------------

    def test_refuses_existing_different_target_and_preserves_assets(self):
        self.target.mkdir(parents=True)
        user = self.target / 'v3_e2e_ctc.int8.onnx'
        user.write_bytes(b'USER OWNED - DO NOT TOUCH')
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertEqual(user.read_bytes(), b'USER OWNED - DO NOT TOUCH')
        self.assertEqual(sorted(p.name for p in self.target.iterdir()),
                         ['v3_e2e_ctc.int8.onnx'])

    def test_refuses_partial_existing_target_and_preserves_assets(self):
        self.target.mkdir(parents=True)
        seed = self.target / 'v3_e2e_ctc_vocab.txt'
        seed.write_bytes(FIXTURES['v3_e2e_ctc_vocab.txt'])
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertEqual(seed.read_bytes(), FIXTURES['v3_e2e_ctc_vocab.txt'])
        self.assertEqual(sorted(p.name for p in self.target.iterdir()),
                         ['v3_e2e_ctc_vocab.txt'])

    def test_refuses_target_with_extra_file(self):
        self.run_cli()
        (self.target / 'stray.txt').write_bytes(b'stray')
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertTrue((self.target / 'stray.txt').exists())

    def test_refuses_target_with_extra_directory(self):
        """An extra bundled directory means the set is not the pinned set."""
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        extra = self.target / 'bundled_extra'
        extra.mkdir()
        (extra / 'model.bin').write_bytes(b'extra bundled material')
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertEqual((extra / 'model.bin').read_bytes(),
                         b'extra bundled material')
        self.assertEqual(sorted(p.name for p in self.target.iterdir()),
                         sorted(list(FIXTURES) + ['bundled_extra']))

    def test_refuses_target_with_extra_symlink(self):
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        link = self.target / 'link.onnx'
        try:
            link.symlink_to('v3_e2e_ctc_vocab.txt')
        except OSError as error:
            if getattr(error, 'winerror', None) == 1314:
                self.skipTest('Windows account cannot create symbolic links')
            raise
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertTrue(link.is_symlink())
        self.assertEqual(sorted(p.name for p in self.target.iterdir()),
                         sorted(list(FIXTURES) + ['link.onnx']))

    def test_refuses_target_where_pinned_name_is_a_directory(self):
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        name = 'silero_vad.onnx'
        (self.target / name).unlink()
        (self.target / name).mkdir()
        (self.target / name / 'inner.bin').write_bytes(b'inner')
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertTrue((self.target / name).is_dir())
        self.assertEqual((self.target / name / 'inner.bin').read_bytes(),
                         b'inner')

    # -- owned scratch space ----------------------------------------------

    def test_foreign_staging_directory_is_never_deleted(self):
        """Another build's live scratch must survive our run untouched."""
        foreign = self.assets.parent / (self.mod.STAGING_TAG + 'otherbuild')
        foreign.mkdir(parents=True)
        foreign_file = foreign / 'silero_vad.onnx'
        foreign_file.write_bytes(b'other build in flight')
        legacy = self.target.parent / (self.mod.STAGING_TAG + 'legacybuild')
        legacy.mkdir(parents=True)
        code, log = self.run_cli()
        self.assertEqual(code, 0, log)
        self.assertTrue(foreign.is_dir(), 'foreign scratch was deleted')
        self.assertEqual(foreign_file.read_bytes(), b'other build in flight')
        self.assertTrue(legacy.is_dir(), 'stale scratch inside assets deleted')
        self.assertEqual(self.staging_dirs(),
                         [self.mod.STAGING_TAG + 'legacybuild',
                          self.mod.STAGING_TAG + 'otherbuild'])

    def test_scratch_is_outside_assets_same_filesystem_and_cleaned(self):
        recorded = []
        real = self.mod.stream_verified_copy

        def recording(source, destination, expected_bytes, expected_sha):
            real(source, destination, expected_bytes, expected_sha)
            recorded.append((destination, destination.exists(),
                             destination.parent.stat().st_dev))

        self.mod.stream_verified_copy = recording
        try:
            code, log = self.run_cli()
        finally:
            self.mod.stream_verified_copy = real
        self.assertEqual(code, 0, log)
        self.assertEqual(len(recorded), len(FIXTURES))
        assets_dev = self.assets.stat().st_dev
        for destination, existed, device in recorded:
            self.assertTrue(existed, 'scratch file missing during staging')
            self.assertNotIn(self.assets, destination.parents,
                             f'scratch inside the packaged assets tree: '
                             f'{destination}')
            self.assertTrue(
                destination.parent.name.startswith(self.mod.STAGING_TAG),
                f'scratch is not an owned temp directory: {destination}')
            self.assertEqual(device, assets_dev,
                             'scratch is on a different filesystem')
        self.assertEqual(self.staging_dirs(), [])

    # -- fail closed on bad source bytes ----------------------------------

    def test_fails_closed_on_size_mismatch(self):
        (self.models / 'silero_vad.onnx').write_bytes(b'too-short')
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertFalse(self.target.exists())
        self.assertEqual(self.staging_dirs(), [])

    def test_fails_closed_on_growth(self):
        name = 'silero_vad.onnx'
        (self.models / name).write_bytes(FIXTURES[name] + b'EXTRA-BYTES')
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertFalse(self.target.exists())
        self.assertEqual(self.staging_dirs(), [])

    def test_fails_closed_on_sha_mismatch(self):
        name = 'silero_vad.onnx'
        original = FIXTURES[name]
        tampered = bytes([original[0] ^ 0xFF]) + original[1:]
        self.assertEqual(len(tampered), len(original))
        (self.models / name).write_bytes(tampered)
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertFalse(self.target.exists())
        self.assertEqual(self.staging_dirs(), [])

    def test_fails_closed_on_missing_model_file(self):
        (self.models / 'v3_e2e_ctc_vocab.txt').unlink()
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertFalse(self.target.exists())
        self.assertEqual(self.staging_dirs(), [])

    def test_missing_model_dir_fails_closed(self):
        shutil.rmtree(self.models)
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertFalse(self.target.exists())

    def test_rejects_pin_names_that_are_not_plain_file_names(self):
        escape = '../escape.bin'
        (self.tmp / 'escape.bin').write_bytes(b'evil')
        self.mod.ESSENTIAL_MODELS = synthetic_pins(FIXTURES) + (
            (escape, 4, hashlib.sha256(b'evil').hexdigest()),)
        code, log = self.run_cli()
        self.assertNotEqual(code, 0, log)
        self.assertFalse(self.target.exists())
        self.assertFalse((self.assets.parent / 'escape.bin').exists(),
                         'pin name escaped the staging directory')

    # -- concurrent publish ----------------------------------------------

    def _run_racing_publish(self, publisher):
        real = self.mod.stream_verified_copy
        calls = []

        def racing(source, destination, expected_bytes, expected_sha):
            real(source, destination, expected_bytes, expected_sha)
            calls.append(destination)
            if len(calls) == len(FIXTURES) and not self.target.exists():
                publisher(destination.parent)

        self.mod.stream_verified_copy = racing
        try:
            return self.run_cli()
        finally:
            self.mod.stream_verified_copy = real

    def test_parallel_publish_of_identical_target_is_idempotent(self):
        def publish(staging):
            shutil.copytree(staging, self.target)

        code, log = self._run_racing_publish(publish)
        self.assertEqual(code, 0, log)
        self.assertIn('idempotent', log)
        self.assertEqual(sorted(p.name for p in self.target.iterdir()),
                         sorted(FIXTURES))
        for name, data in FIXTURES.items():
            self.assertEqual((self.target / name).read_bytes(), data)
        self.assertEqual(self.staging_dirs(), [])

    def test_parallel_publish_of_foreign_target_is_refused(self):
        def publish(staging):
            shutil.copytree(staging, self.target)
            (self.target / 'silero_vad.onnx').write_bytes(b'foreign build')

        code, log = self._run_racing_publish(publish)
        self.assertNotEqual(code, 0, log)
        self.assertEqual((self.target / 'silero_vad.onnx').read_bytes(),
                         b'foreign build',
                         'foreign published content was replaced')
        self.assertEqual(self.staging_dirs(), [])

    # -- CLI / contract ---------------------------------------------------

    def test_requires_model_dir_or_verify_apk(self):
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream), \
                contextlib.redirect_stderr(stream):
            code = self.mod.main(['--repo-root', str(self.repo)])
        self.assertEqual(code, 2)
        self.assertFalse(self.target.exists())

    def test_target_directory_contract(self):
        self.assertEqual(self.mod.target_directory(self.repo),
                         self.repo / REPO_REL)
        self.assertEqual(self.mod.APK_ASSET_PREFIX, APK_PREFIX)

    def test_default_repo_root_is_repository_top(self):
        args = self.mod.parse_args(['--model-dir', str(self.models)])
        self.assertEqual(Path(args.repo_root), HERE.parent.parent)

    def test_reuses_packager_pin_table_one_source_of_truth(self):
        fresh = load_module(SCRIPT, 'stage_essential_fresh')
        self.assertIs(fresh.ESSENTIAL_MODELS,
                      sys.modules['package_voxsten_flutter'].ESSENTIAL_MODELS)
        self.assertEqual({name for name, _, _ in fresh.ESSENTIAL_MODELS},
                         set(FIXTURES))
        packager = load_module(PACKAGER, 'package_voxsten_flutter_fresh')
        self.assertEqual(fresh.ESSENTIAL_MODELS, packager.ESSENTIAL_MODELS)
        self.assertEqual(fresh.ESSENTIAL_SUBDIR, packager.ESSENTIAL_SUBDIR)

    # -- optional APK verification ---------------------------------------

    def make_apk(self, contents):
        apk = self.tmp / 'app.apk'
        with zipfile.ZipFile(apk, 'w', zipfile.ZIP_DEFLATED) as archive:
            for name, data in contents.items():
                archive.writestr(f'{APK_PREFIX}/{name}', data)
        return apk

    def verify(self, apk):
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream), \
                contextlib.redirect_stderr(stream):
            code = self.mod.main(['--verify-apk', str(apk)])
        return code, stream.getvalue()

    def test_verify_apk_accepts_matching_entries(self):
        code, log = self.verify(self.make_apk(FIXTURES))
        self.assertEqual(code, 0, log)

    def test_verify_apk_rejects_tampered_entry(self):
        contents = dict(FIXTURES)
        contents['silero_vad.onnx'] = b'not-the-pinned-bytes'
        code, log = self.verify(self.make_apk(contents))
        self.assertNotEqual(code, 0, log)

    def test_verify_apk_rejects_missing_entry(self):
        contents = dict(FIXTURES)
        contents.pop('v3_e2e_ctc_vocab.txt')
        code, log = self.verify(self.make_apk(contents))
        self.assertNotEqual(code, 0, log)

    def test_verify_apk_rejects_extra_entry(self):
        contents = dict(FIXTURES)
        contents['bundled_extra.onnx'] = b'extra bundled material'
        code, log = self.verify(self.make_apk(contents))
        self.assertNotEqual(code, 0, log)

    def test_verify_apk_rejects_nested_extra_entry(self):
        apk = self.make_apk(FIXTURES)
        with zipfile.ZipFile(apk, 'a') as archive:
            archive.writestr(f'{APK_PREFIX}/nested/extra.onnx', b'nested')
        code, log = self.verify(apk)
        self.assertNotEqual(code, 0, log)

    def test_verify_apk_rejects_duplicate_entry(self):
        apk = self.make_apk(FIXTURES)
        with zipfile.ZipFile(apk, 'a') as archive, \
                warnings.catch_warnings():
            warnings.simplefilter('ignore', UserWarning)
            archive.writestr(f'{APK_PREFIX}/silero_vad.onnx',
                             FIXTURES['silero_vad.onnx'])
        code, log = self.verify(apk)
        self.assertNotEqual(code, 0, log)


if __name__ == '__main__':
    unittest.main()