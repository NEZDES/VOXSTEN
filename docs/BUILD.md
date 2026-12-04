# Build VØXSTEN

## Windows x64 desktop

The published v0.3.2 desktop app uses Tauri 2, Svelte, and the Rust core. Install Git, Node.js/npm, the Rust version in [rust-toolchain.toml](../rust-toolchain.toml), and the [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/), including the C++ workload and WebView2. Use Python 3 for the Windows packager.

From the repository root:

```powershell
npm ci
npm run tauri dev                            # optional development run
npm run tauri build
python scripts/package-voxsten-windows.py
```

Tauri writes the Windows release binary to `src-tauri/target/release/voxsten.exe` and the NSIS installer below `src-tauri/target/release/bundle/nsis/`. The packaging script collects the installer, writes the portable ZIP, and generates SHA-256 checksums under `dist/voxsten`. For the released source, use [tag v0.3.2](https://github.com/NEZDES/VOXSTEN/tree/v0.3.2).

The [third-party notices](THIRD_PARTY_NOTICES.md) cover the model and runtime provenance. Published Windows packages obtain their default model through the app after installation. Review the upstream component terms before redistributing a custom build.

## Flutter development previews

The Flutter runner provides an isolated Windows preview and an early, import-only Android arm64 companion. Android system-picker and share-intent intake are implemented. The full Android flow is not yet verified on a physical device. Microphone recording and Windows desktop integrations are unavailable in that preview. For the Windows preview ZIP, extract the complete archive and launch `start-preview.cmd`.

Prerequisites: a Flutter release whose bundled Dart is 3.10.7 or newer (Flutter 3.38.8 is pinned in CI); Rust 1.99.0 as pinned in `rust-toolchain.toml`; and, for Windows, the Visual Studio C++ Build Tools plus the CMake/Ninja toolchain Flutter's Windows runner uses.

Windows x64, from the repository root:

```sh
cargo build --locked --manifest-path src-tauri/Cargo.toml --release --lib --no-default-features --features flutter-bridge
cd flutter_app
flutter pub get
flutter analyze --no-pub
flutter test --no-pub
flutter build windows --release
```

`--no-default-features --features flutter-bridge` builds the bridge library without the Tauri shell. `flutter build windows` copies `src-tauri/target/release/gigaam_desktop_lib.dll` into the runner when it exists, so build the Rust library first. An unsigned portable ZIP without model weights can then be produced from the built runner:

```powershell
# Tauri shell (NSIS/portable resource) build, Windows x64.
# Run from the repo root. CARGO_NET_OFFLINE must be unset: in offline mode
# ort-sys skips provisioning its locked prebuilt (onnxruntime.lib) and the
# release link fails with LNK1120.

# Cold cache bootstrap (once, from a clean checkout): ort-sys needs the
# locked prebuilt in its cache, but a default Tauri build cannot start until
# the ORT DLLs exist for `bundle > resources`. Break the circle by building
# the library first -- this does not need the Tauri shell or the DLLs and
# preserves all prior artifacts (do NOT run `cargo clean`):
cargo build --locked --manifest-path src-tauri/Cargo.toml --release --lib --no-default-features

# Then stage the DLLs only (no Cargo build yet), then run the locked Tauri
# shell build so tauri-build can resolve `bundle > resources`:
pwsh -NoProfile -File scripts/stage_voxsten_windows_ort.ps1 -SkipBuild
pwsh -NoProfile -File scripts/stage_voxsten_windows_ort.ps1

# The script reads the five literal `target/release/*.dll` inputs from the
# real src-tauri/tauri.conf.json and copies them from the exact locked
# ort-sys 2.0.0-rc.13 distribution into BOTH the literal resource directory
# (src-tauri/target/release) and Cargo's `--target` output directory
# (src-tauri/target/<triple>/release). This matters because tauri.conf.json
# names the resources as literal `target/release/*.dll` paths while the
# scripted Cargo build uses `--target x86_64-pc-windows-msvc`, which writes to
# `target/<triple>/release`; staging only the latter leaves tauri-build unable
# to resolve the literal paths on a clean target. Use `-DryRun` to print the
# plan (non-mutating, works with no executable present), `-SkipBuild` to stage
# only when the native build is run manually, and `-OrtCacheDir` when the ORT
# cache is not under LOCALAPPDATA. Missing target directories are created;
# existing artifacts are never deleted.

# The script's direct Cargo build does not produce an NSIS installer.
# For installer and portable packages, run Tauri CLI with its default paths
# and without a CARGO_TARGET_DIR override, then collect those artifacts:
npm run tauri -- build --bundles nsis
python scripts/package-voxsten-windows.py
```

The equivalent build command the script runs (with the DLLs staged in both
directories above) is:

```
cargo build --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --target-dir src-tauri/target --release --no-default-features --features tauri-shell,record-shortcut
```

The staging script's pinned dist (`efb686…`, `cuda13,tensorrt,nvrtx,directml`) comes from `ort-sys`'s locked dependency table; it is verified by `scripts/tests/test_stage_voxsten_windows_ort.py` (runs on any host).

```sh
python scripts/package_voxsten_flutter.py \
  --runner flutter_app/build/windows/x64/runner/Release \
  --rust-release src-tauri/target/release \
  --output dist --version 0.3.1 \
  --license LICENSE --notices docs/THIRD_PARTY_NOTICES.md
```

That ZIP is a **preview** package, not a distributable product. The packager always adds `README-PREVIEW.md` and `start-preview.cmd`, and the packaged core refuses to start unless `VOXSTEN_PROFILE_BASE` names an isolated directory and `VOXSTEN_TEST_KEYRING=1` is set. `MANIFEST.json` inside the archive records the unsigned, weight-free, installer-free state. No installer is built unless `--installer` is passed, nothing is signed, and `docs/README-RELEASE.md` is a legacy non-preview note that is deliberately not bundled.

Android arm64, on a Windows host with the Android SDK and NDK r28c plus `rustup target add aarch64-linux-android`:

```powershell
pwsh -NoProfile -File scripts/build_voxsten_android.ps1
cd flutter_app
flutter pub get
flutter build apk --release --target-platform android-arm64
```

The staging script builds the Android bridge, verifies the 16 KiB ELF page alignment and the `voxsten_service_create_android` symbol, then stages `libgigaam_desktop_lib.so` and `libc++_shared.so` under `flutter_app/android/app/src/main/jniLibs/arm64-v8a`. A Gradle gate refuses any release build that is not exactly `android-arm64` or that lacks those libraries, so a Flutter-only APK/AAB cannot be produced by accident. Release signing stays unconfigured unless a local, git-ignored `android/key.properties` supplies real keys; CI builds are unsigned.

## CI and packages

`.github/workflows/build.yml` runs on every push and pull request with read-only repository permissions:

- Flutter static analysis and widget/unit tests on Ubuntu. The golden-image baselines render Windows system fonts and skip on other hosts by design.
- The Rust bridge unit suite, the Android staging-script behaviour suite and an unsigned `flutter build windows --release` runner build on Windows, all against the `flutter-bridge` build shape. The Windows bundle is discarded: it is neither signed nor uploaded.
- An unsigned Android arm64 release build that goes through the staging script, so the Gradle native-readiness gate is exercised.
- A hygiene job that parses both workflows and rejects tag-pinned actions, write permissions, secrets, `pull_request_target`, `workflow_run`, self-hosted runners and non-manual release triggers.

CI is a source check, not a shipping pipeline: it downloads no model weights, needs no credentials, signing keys or devices, and publishes nothing. Its only artifact is a short-lived unsigned QA APK. Every third-party action is pinned to a full commit SHA with its version in a trailing comment, and the hygiene job fails on anything else. The offline consumer package is separate: the portable ZIP gains the pinned essential model files only when a caller explicitly passes `--essential-model-dir`, and each staged file must match the byte count and SHA-256 pinned in `src-tauri/src/model_manager.rs`.

`.github/workflows/release.yml` is manual QA packaging, not a release. It publishes nothing, signs nothing, stages no weights, builds no installer and stays skipped unless the repository variable `VOXSTEN_QA_PACKAGE` is set to `true`. Its artifact is named `qa-windows-x64-preview-unsigned`, and a gate re-reads `MANIFEST.json` from the finished ZIP and fails unless it declares the build unsigned, weight-free, installer-free, and dependent on an isolated profile plus the test keyring. Treat the ZIP as a local preview QA build only.

Neither workflow requests elevated privileges, an auto-update feed, a hosted signing service or repository write access. The public Windows Tauri release is distributed separately through GitHub Releases.

## Related documentation

- [Architecture](ARCHITECTURE.md)
- [Upstream development and verification notes](DEVELOPMENT.md)
- [Flutter parity matrix](FLUTTER_PARITY_MATRIX.md)
- [Experimental web mode](WEB_CURRENT_SUPPORT.md)
