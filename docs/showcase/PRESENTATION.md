# GitHub presentation

## About

**Description**  
Offline speech-to-text for Windows. Russian-first local transcription with app audio capture, CUDA and DirectML acceleration, and subtitle export.

**Website link**  
https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.1

**Topics**  
`speech-to-text` · `transcription` · `speech-recognition` · `automatic-speech-recognition` · `offline-transcription` · `local-first` · `russian-language` · `cuda` · `directml` · `onnx-runtime` · `windows` · `desktop-app` · `gigaam` · `subtitles`

## Social preview

![VØXSTEN social card. A graphite Ø with a burgundy waveform and the line “Offline speech-to-text for Windows”.](social-preview.jpg)

Upload [social-preview.jpg](social-preview.jpg) under the repository’s **Settings → General → Social preview**. The card is 1280 × 640. Use [hero.jpg](hero.jpg) for the README banner. The two assets share the same graphite and burgundy artwork and use different crops and text sizes.

## Release presentation

Use **VØXSTEN v0.3.1 — Windows x64** as the release title. The body below uses links to all three existing release assets. [Changelog](../../CHANGELOG.md).

---

VØXSTEN v0.3.1 is the Windows x64 release of the Russian-first offline transcription app from NZDS/SOFTWARE. Record locally or import a file, review the timestamped transcript, and export text or subtitles.

## Download

| Package | Use it to |
| --- | --- |
| [Windows x64 installer](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/voxsten-0.3.1-windows-x64-setup.exe) | Install VØXSTEN with NSIS. |
| [Windows x64 portable ZIP](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/voxsten-0.3.1-windows-x64-portable.zip) | Extract the entire archive and run `voxsten.exe`, keeping the DLLs beside it. |
| [SHA-256 checksums](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/SHA256SUMS.txt) | Verify either download. |

Requires Microsoft Edge WebView2 Runtime. On first launch, download the Russian model if prompted. Recognition on the built-in local path works offline after setup. See the [product guide](https://github.com/NEZDES/VOXSTEN#quick-start) and [screenshots](https://github.com/NEZDES/VOXSTEN/tree/main/docs/showcase).

## Changes since v0.3.0

- **Security:** Playback asset authorization limits access to app-data files and exact media paths already associated with a transcription.
- **Runtime:** Inference runs outside the shared processor lock. Model reloads use generation guards, and SQLite uses WAL with a busy timeout.
- **Build:** The Google Drive OAuth client ID can be set at build time. Drive is disabled when it is unset.
- **Documentation:** The Windows build instructions cover the Tauri build and packaging script.

## Release verification

- Rust release library tests: 294 passed.
- CPU and CUDA CTC recognition and RNNT/Ogg through the sidecar verified.
- A clean public clone built the Windows NSIS and MSI bundles. Installer/uninstaller and portable launch verified. The published installer is NSIS.
- Source: [v0.3.1 · a1fa75f](https://github.com/NEZDES/VOXSTEN/commit/a1fa75f352ac8a593d225d2d9e010626f72f1fb9).
