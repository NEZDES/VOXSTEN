# Changelog

## [0.3.1](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.1) · 2026-12-01

Windows x64 desktop release. Download the [NSIS installer](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/voxsten-0.3.1-windows-x64-setup.exe) or [portable ZIP](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/voxsten-0.3.1-windows-x64-portable.zip) and check the matching [SHA-256 digest](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/SHA256SUMS.txt).

### Changes since 0.3.0

- **Security:** Playback asset authorization now limits access to app-data files and exact media paths already associated with a transcription.
- **Runtime:** Inference runs outside the shared processor lock. Model reloads use generation guards, and SQLite uses WAL with a busy timeout.
- **Build:** The Google Drive OAuth client ID can be set at build time. Drive is disabled when it is unset.
- **Documentation:** The Windows build instructions now cover the Tauri build and the Windows packaging script.

The published release notes record verification of CPU and CUDA CTC recognition, RNNT/Ogg through the sidecar, the Windows installer lifecycle, and portable launch.

## Earlier notes

- [0.2.2](docs/releases/v0.2.2.md)
- [0.1.2](docs/releases/v0.1.2.md)
- [0.1.1](docs/releases/v0.1.1.md)
- [0.1.0](docs/releases/v0.1.0.md)
