# VØXSTEN

**Sound into substance.** Local-first speech recognition, transcription and audio intelligence.

[Русский](README.ru.md) · [Quick start](docs/VOXSTEN.md) · [Third-party notices](docs/THIRD_PARTY_NOTICES.md)

VØXSTEN by NZDS/SOFTWARE turns voice messages, recordings and meetings into editable text. The current candidate is a Flutter client over the Rust core: the Windows x64 app keeps the full local workspace, and the Android arm64 app is an import-only companion. The default native Russian recognition path works offline after the one-time model download; no account, Python, Docker or API key is required.

The Windows x64 desktop is the Tauri shell (Svelte frontend plus the `tauri-shell` Cargo feature); it is built as an NSIS installer and a portable ZIP (see the Windows desktop build below). The Flutter `flutter_app` runner provides the Android companion and a Windows preview.

## Start here

1. For the Windows x64 Preview ZIP, extract the **whole** archive, keep the DLLs beside the executable, and run `start-preview.cmd`. Preview uses an isolated profile and is not a production installer.
2. On the main screen, download the basic recognition model if prompted. The download is explicit; optional models and runtimes are separate.
3. Choose a microphone, a Windows application, computer sound, or a file. Start recording or open the file; dropping a supported audio/video file into the window also works.
4. Open the resulting transcript to copy, edit, play a timestamp or export to TXT, SRT, WebVTT or JSON.

Android arm64 is an early, import-only candidate. It implements system-picker and share-intent intake and is designed to transcribe locally with the same Rust core. The end-to-end workflow is not yet verified on a physical device. Microphone recording and Windows desktop integrations are not available in this candidate. CI builds an unsigned APK for QA; it is not an installable release.

## When you need more

- **History:** searchable recordings and folders, playback, speaker labels, segment editing, retry and export.
- **Compare:** run installed models on the same saved audio, read the variants, and export the preferred text separately. Error rates need a reference; size and precision by themselves do not measure accuracy.
- **Settings:** recognition profiles, model/device management, capture and hotkey preferences, speaker diarization and optional text processing/integrations. [Known limitations and privacy](docs/VOXSTEN.md).

For the local desktop recognition path, recordings and transcripts stay on the computer. External ASR sends audio to the configured server; remote text processing sends the transcript and prompt to the selected endpoint. Optional Google Drive backup is a separate action. Web mode is [experimental](docs/WEB_CURRENT_SUPPORT.md), is served by the legacy server crate, and is not an offline substitute for the desktop app.

## Data and existing installs

VØXSTEN (`software.nzds.voxsten`) does not replace GigaAM Desktop, access its credentials or write into its library. To copy history and managed audio from GigaAM Desktop, use the explicit, read-only import in Settings with an empty destination library. If a new profile has not been created yet but the predecessor profile (`com.voxtrace.desktop`) exists, VØXSTEN uses it in place. It does not copy or merge the two. Close the predecessor before launching VØXSTEN and keep the existing profile and keyring entries. See [quick start and identity](docs/VOXSTEN.md).

## Build

### Windows desktop (Tauri shell)

The shipped Windows x64 desktop is the Tauri shell (Svelte frontend + `tauri-shell`). From the repository root:

```sh
npm ci
npm run tauri build                          # Svelte + Rust release; NSIS installer under src-tauri/target/release/bundle/nsis
python scripts/package-voxsten-windows.py    # portable ZIP + SHA256SUMS into dist/voxsten
```

The Flutter runner described below provides the Android companion and a Windows preview; it is not the desktop installer path.

Prerequisites: a Flutter release whose bundled Dart is 3.10.7 or newer (CI pins Flutter 3.38.8, satisfying the `^3.10.7` constraint in `flutter_app/pubspec.yaml`); Rust 1.99.0 as pinned in `rust-toolchain.toml`; and, for Windows, the Visual Studio C++ Build Tools plus the CMake/Ninja toolchain Flutter's Windows runner uses.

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

Neither workflow requests elevated privileges, an auto-update feed, a hosted signing service or repository write access. No release beyond these QA artifacts is configured.

## Not verified here

Nothing in this repository establishes a public release. Signing and notarization are not configured; no installer, uninstall or upgrade path has been exercised on clean machines; microphone capture, the Android share flow, device installation and performance have not been validated on physical hardware; accuracy claims are limited to the benchmarks in `docs/`. Redistribution rights for the bundled runtimes and model weights have not been independently established.

## License and attribution

**VØXSTEN is an independent fork of GigaAM Desktop, originally developed by kwexz.** [Upstream source](https://github.com/kwexz/GigaAM-Desktop). GigaAM is a supported engine, not the product name. The original [MIT license](LICENSE) and copyright notices are preserved; models and distributed runtimes have their own terms. See [third-party notices](docs/THIRD_PARTY_NOTICES.md).

VØXSTEN is maintained by NZDS/SOFTWARE. Check naming and redistribution rights for the bundled runtimes and model weights before any public distribution; a local or CI build implies neither.
