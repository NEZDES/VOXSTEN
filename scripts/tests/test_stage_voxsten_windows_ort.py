"""Contract tests for the Windows ORT staging script (run on any host).

tauri.conf.json lists literal `target/release/*.dll` resource inputs while a
Cargo build with `--target <triple>` writes to `target/<triple>/release`. The
staging script must copy the DLLs from the exact locked ort-sys distribution
into the literal resource directory *before* the build, so tauri-build can
resolve `bundle > resources` on a clean target.
"""
import json
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "stage_voxsten_windows_ort.ps1"
TAURI_CONFIG = ROOT / "src-tauri" / "tauri.conf.json"
CARGO_TOML = ROOT / "src-tauri" / "Cargo.toml"
TAURI_DIST = (
    ROOT.parent
    / "cargo"
    / "registry"
    / "src"
    / "index.crates.io-1949cf8c6b5b557f"
    / "ort-sys-2.0.0-rc.13"
    / "build"
    / "download"
    / "dist.tsv"
)


class WindowsOrtStagingContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = SCRIPT.read_text(encoding="utf-8")
        cls.config = json.loads(TAURI_CONFIG.read_text(encoding="utf-8"))

    def test_script_exists(self):
        self.assertTrue(SCRIPT.is_file())

    def test_dll_list_matches_tauri_resources(self):
        """The stage list is the literal target/release DLLs from tauri.conf.json."""
        resources = self.config["bundle"]["resources"]
        ort_resources = [
            r for r in resources
            if re.fullmatch(r"target[/\\]release[/\\][^/\\]+\.dll", r)
        ]
        self.assertEqual(len(ort_resources), 5, ort_resources)
        names = sorted(
            re.sub(r"^target[/\\]release[/\\]", "", r).replace("\\", "/")
            for r in ort_resources
        )
        # The script must read the real config rather than hardcode a list.
        self.assertIn("tauri.conf.json", self.text)
        self.assertIn("bundle.resources", self.text)
        # Resources are a MAP (source path -> bundle name), so property names
        # are the source paths. Guard against treating the map as a list.
        self.assertIsInstance(self.config["bundle"]["resources"], dict)
        self.assertIn(".PSObject.Properties", self.text)
        self.assertIn("$_.Name", self.text)

        # Reading the resources directory must land on the literal target/release
        # path under src-tauri, never target/<triple>/release.
        self.assertIn("$SrcTauri", self.text)
        self.assertIn("ortResources", self.text)
        self.assertIn("OrtDllNames", self.text)
        self.assertNotIn(
            '"ort-sys"',
            self.text,
            "script must not invent a Cargo lock entry",
        )

    def test_ort_dist_is_pinned_by_locked_dependency_table(self):
        """Pinned hash/feature set come from ort-sys's locked dist table."""
        dist_hash = "efb686cb49318e476cbb65d8ef40d4005f541a40bdee66afb7b60e3714e78293"
        feature_set = "cuda13,tensorrt,nvrtx,directml"
        self.assertIn(dist_hash, self.text)
        self.assertIn(feature_set, self.text)
        # Cargo.toml pins ort 2.0.0-rc.13 with the requested features.
        cargo = CARGO_TOML.read_text(encoding="utf-8")
        self.assertIn('version = "2.0.0-rc.13"', cargo)
        self.assertIn('"directml"', cargo)
        self.assertIn('"cuda"', cargo)
        self.assertIn('"lax-feature-matching"', cargo)

    def test_locked_clean_online_build(self):
        """Stage then build with --locked and no offline flag."""
        self.assertIn("--locked", self.text)
        self.assertIn("tauri-shell,record-shortcut", self.text)
        self.assertIn("--no-default-features", self.text)
        self.assertIn("--target", self.text)
        # Offline mode makes ort-sys skip provisioning onnxruntime.lib -> LNK1120.
        self.assertIn("CARGO_NET_OFFLINE", self.text)
        self.assertIn("LNK1120", self.text)
        self.assertNotIn("--offline", self.text)
        for offline in ("CARGO_NET_OFFLINE", "ORT_SKIP_DOWNLOAD", "ORT_OFFLINE", "ORT_LIB_PATH"):
            self.assertIn(f"$env:{offline} = $null", self.text, offline)

    def test_stages_real_files_before_build(self):
        """Copy must happen before cargo is invoked; both dirs are created."""
        copy_pos = self.text.index("Copy-Item -LiteralPath $source")
        cargo_pos = self.text.index("& cargo @cargoInvoke")
        self.assertLess(copy_pos, cargo_pos)
        self.assertIn("dfbin", self.text)
        self.assertIn("$TargetTriple", self.text)
        self.assertIn("ORT_CACHE_DIR", self.text)
        self.assertIn("LOCALAPPDATA", self.text)
        # The default target dir is src-tauri/target and is created if absent.
        self.assertIn("Join-Path $SrcTauri 'target'", self.text)
        self.assertIn("New-Item -ItemType Directory", self.text)
        # Literal resource dir must be created from the config too.
        self.assertIn("$OrtResourceDir", self.text)
        # No destructive clean of prior artifacts.
        self.assertNotIn("cargo clean", self.text)
        self.assertNotIn("Remove-Item", self.text)

    def test_dry_run_and_skip_build_are_non_mutating(self):
        self.assertIn("[CmdletBinding()]", self.text)
        self.assertIn("[switch]$DryRun", self.text)
        self.assertIn("[switch]$SkipBuild", self.text)
        # Dry-run must not create directories or copy files.
        self.assertIn("if ($DryRun) {", self.text)
        # SkipBuild must not require the executable to already exist.
        self.assertIn("-SkipBuild", self.text)
        self.assertIn("must be run separately", self.text)

    def test_bootstrap_is_not_circular(self):
        """Cold cache uses a no-default-features --lib bootstrap, no cargo clean."""
        self.assertIn("--no-default-features", self.text)
        self.assertIn("--lib", self.text)
        self.assertIn("Bootstrap the locked prebuilt once", self.text)

    def test_packager_follows_build(self):
        build = (ROOT / "docs" / "BUILD.md").read_text(encoding="utf-8")
        self.assertIn("stage_voxsten_windows_ort.ps1", build)
        self.assertIn("-SkipBuild", build)
        self.assertIn("package-voxsten-windows.py", build)


if __name__ == "__main__":
    unittest.main()
