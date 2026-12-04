"""Static contract checks for scripts/build_voxsten_android.ps1.

The script itself needs a Windows host with the Android SDK/NDK, so its
behavioral suite (scripts/tests/test_build_voxsten_android.ps1) runs only on
that host. These checks run everywhere and pin the safety boundaries that must
not drift: locked Android-only cargo invocation, x-target toolchain wiring,
16 KiB linker alignment, ELF/symbol verification before staging, and the
absence of signing/download/device side effects.
"""
import re
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPTS = HERE.parent
SCRIPT = SCRIPTS / 'build_voxsten_android.ps1'
BEHAVIOR_TEST = HERE / 'test_build_voxsten_android.ps1'


class BuildScriptContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = SCRIPT.read_text(encoding='utf-8-sig')

    def test_script_and_windows_behavior_suite_exist(self):
        self.assertTrue(SCRIPT.is_file(), SCRIPT)
        self.assertTrue(BEHAVIOR_TEST.is_file(), BEHAVIOR_TEST)

    def test_cargo_invocation_is_locked_android_release_lib(self):
        for token in (
            "'build'",
            "'--locked'",
            "'--target'",
            "'aarch64-linux-android'",
            "'--release'",
            "'--no-default-features'",
            "'--features'",
            "'flutter-bridge'",
            "'--lib'",
        ):
            self.assertIn(token, self.text, token)

    def test_x_target_toolchain_uses_clang_with_android_api(self):
        self.assertIn('clang.exe', self.text)
        self.assertRegex(self.text, r'\$ApiLevel\s*=\s*24')
        self.assertIn('--target=aarch64-linux-android$ApiLevel', self.text)
        self.assertIn('CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER', self.text)

    def test_env_is_x_target_scoped_and_restored(self):
        for name in (
            'CC_aarch64-linux-android',
            'CXX_aarch64-linux-android',
            'CFLAGS_aarch64-linux-android',
            'CXXFLAGS_aarch64-linux-android',
            'AR_aarch64-linux-android',
            'RANLIB_aarch64-linux-android',
            'CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS',
        ):
            self.assertIn(name, self.text, name)
        self.assertIn('GetEnvironmentVariable', self.text)
        self.assertIn("SetEnvironmentVariable($name, $saved, 'Process')", self.text)
        self.assertIn('finally', self.text)

    def test_16k_linker_flag_and_verification(self):
        self.assertIn('-Wl,-z,max-page-size=16384', self.text)
        self.assertIn('llvm-readelf', self.text)
        self.assertIn('llvm-nm', self.text)
        self.assertIn('--defined-only', self.text)
        self.assertIn('--dynamic', self.text)
        self.assertIn('voxsten_service_create_android', self.text)
        self.assertIn('0x4000', self.text)

    def test_stages_both_arm64_libraries_into_jni_libs(self):
        self.assertIn('libgigaam_desktop_lib.so', self.text)
        self.assertIn('libc++_shared.so', self.text)
        self.assertIn('jniLibs', self.text)
        self.assertIn('arm64-v8a', self.text)
        self.assertIn('CARGO_TARGET_DIR', self.text)

    def test_no_signing_download_device_or_model_side_effects(self):
        self.assertIsNone(re.search(r'(?i)\bapksigner\b|\bjarsigner\b|\bkeytool\b', self.text))
        self.assertIsNone(re.search(r'(?i)\badb(\.exe)?\b', self.text))
        self.assertIsNone(re.search(r'(?i)flutter\s+build|gradlew', self.text))
        self.assertIsNone(re.search(r'(?i)Invoke-RestMethod|Start-BitsTransfer|\bcurl\b|\bwget\b', self.text))
        self.assertIsNone(re.search(r'(?i)Start-Process', self.text))
        self.assertIsNone(re.search(r'&\s*\$Rustup\s+target\s+add', self.text))
        self.assertIsNone(re.search(r'(?i)\.onnx\b|/models\b', self.text))

    def test_only_download_is_the_hash_pinned_ort_aar(self):
        # The header documents exactly one network fetch: the pinned ONNX
        # Runtime AAR. Anything else must stay out of this script.
        self.assertRegex(
            self.text,
            r'(?i)downloads only the pinned ONNX Runtime AAR',
        )
        fetches = re.findall(r'(?im)^[^\r\n]*Invoke-WebRequest[^\r\n]*$', self.text)
        self.assertEqual(len(fetches), 1, fetches)
        self.assertIn('$url', fetches[0])
        self.assertIn('$aar.download', fetches[0])
        self.assertRegex(
            self.text,
            r'(?m)^\s*\$url\s*=\s*"https://repo\.maven\.apache\.org/maven2/com/microsoft/onnxruntime/onnxruntime-android/\$OrtVersion/onnxruntime-android-\$OrtVersion\.aar"\s*$',
        )
        self.assertRegex(self.text, r"(?m)^\$OrtAarSha256\s*=\s*'[0-9a-f]{64}'\s*$")
        # The fetched bytes are hashed and compared to the pin before use.
        self.assertRegex(
            self.text,
            r'(?s)Invoke-WebRequest.{0,400}?Get-FileHash -LiteralPath "\$aar\.download".{0,200}?\$OrtAarSha256',
        )


if __name__ == '__main__':
    unittest.main()