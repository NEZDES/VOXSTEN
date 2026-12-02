"""Static contract checks for scripts/stage_voxsten_windows_ort.ps1.

The staging script runs on a Windows build host with the locked ORT prebuilt
already provisioned by ort-sys. These checks run everywhere and pin the
clean-build invariants that caused the packaging failure: resource DLLs must
be present in target/release before the Tauri build script resolves them, the
build must stay online and locked (no CARGO_NET_OFFLINE / ORT_SKIP_DOWNLOAD),
and the source must be the exact dist pinned by the locked dependency rather
than a borrowed debug build or an old app artifact.
"""
import json
import re
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPTS = HERE.parent
REPO = SCRIPTS.parent
SCRIPT = SCRIPTS / 'stage_voxsten_windows_ort.ps1'


class WindowsOrtStagingContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = SCRIPT.read_text(encoding='utf-8-sig')
        cls.conf = json.loads((REPO / 'src-tauri/tauri.conf.json').read_text(encoding='utf-8'))
        cls.lock = (REPO / 'src-tauri/Cargo.lock').read_text(encoding='utf-8')

    def test_script_exists(self):
        self.assertTrue(SCRIPT.is_file(), SCRIPT)

    def test_dll_list_matches_tauri_resources(self):
        declared = set(re.findall(r"'([^']+\.dll)'", self.text))
        resources = {name for source, name in self.conf['bundle']['resources'].items()
                     if source.startswith('target/release/')}
        self.assertEqual(declared, resources, 'staged DLLs must equal tauri.conf.json release resources')

    def test_stages_real_files_before_build(self):
        self.assertIn('if (Test-Path -LiteralPath $destination) { Remove-Item -LiteralPath $destination -Force }',
                      self.text)
        self.assertIn('Copy-Item -LiteralPath (Join-Path $OrtSource $name)', self.text)
        self.assertLess(self.text.index('Copy-Item -LiteralPath (Join-Path $OrtSource $name)'),
                        self.text.index('& $CargoExe.Source @($Plan.cargoArgs)'),
                        'DLLs must be staged before cargo invokes tauri-build')

    def test_locked_clean_online_build(self):
        for token in ("'build'", "'--locked'", "'--target'", "'x86_64-pc-windows-msvc'",
                      "'--release'", "'--no-default-features'", "'tauri-shell,record-shortcut'"):
            self.assertIn(token, self.text, token)
        self.assertIn("foreach ($name in @('CARGO_NET_OFFLINE', 'ORT_SKIP_DOWNLOAD', 'ORT_OFFLINE', 'ORT_LIB_PATH'))",
                      self.text)
        self.assertIn('Remove-Item "Env:$name"', self.text)
        for offline in ('CARGO_NET_OFFLINE', 'ORT_SKIP_DOWNLOAD', 'ORT_OFFLINE', 'ORT_LIB_PATH'):
            self.assertIn(f"'{offline}' = $null", self.text, offline)

    def test_ort_dist_is_pinned_by_locked_dependency_not_borrowed(self):
        self.assertIn("$OrtSysVersion = '2.0.0-rc.13'", self.text)
        sys_match = re.search(r'name = "ort-sys"\nversion = "([^"]+)"', self.lock)
        self.assertIsNotNone(sys_match)
        assert sys_match is not None
        self.assertEqual(sys_match.group(1), '2.0.0-rc.13')
        self.assertIn("$OrtDistHash = 'efb686cb49318e476cbb65d8ef40d4005f541a40bdee66afb7b60e3714e78293'",
                      self.text)
        self.assertIn("dfbin", self.text)
        self.assertNotRegex(self.text, r'(?i)debug[/\\]onnxruntime')
        self.assertIn('modelOrProfilePathsTouched = $false', self.text)

    def test_packager_follows_build(self):
        self.assertIn('python scripts/package-voxsten-windows.py', self.text)
        self.assertIn('VERSION', self.text.replace('version', 'VERSION').upper())


if __name__ == '__main__':
    unittest.main()
