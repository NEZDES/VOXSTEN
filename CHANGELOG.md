# Changelog

## [0.3.2](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.2) · REFORGED · 2026-12-02

Interface release. Recognition core, Flutter sources and Android targets are unchanged.

### Changes since 0.3.1

- **Design system:** shared graphite/burgundy and light tokens, one vector icon set, and unified
  button, field and focus states replace ad-hoc markup across the workstation.
- **App shell:** editorial rail with all five workspaces reachable on the compact 390px bottom bar.
- **Home / History / Transcript:** denser composition, readable metadata, correct Russian plural
  wording, and human-readable model names with identifiers kept secondary.
- **Player:** legible timecodes and a comfortable seek target; the native audio element remains the
  source of truth.
- **Compare:** localized model titles and clearer run layout; no accuracy claims are implied.
- **Settings:** a full control center instead of a modal, with Models and Runtime promoted to
  top-level workspaces so navigation is not duplicated.
- **Runtime:** explicit GPU memory, policy and per-backend state. Capability, availability and
  verified inference are shown as distinct states.
- **Localization:** complete RU/EN parity for the interface, persisted across restarts.

The Windows x64 [installer](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.2/voxsten-0.3.2-windows-x64-setup.exe), [portable ZIP](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.2/voxsten-0.3.2-windows-x64-portable.zip), and [SHA-256 checksums](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.2/SHA256SUMS.txt) are published. Native verification exercised real ASR via DirectML on an RTX 2060. [Verification details](docs/qa/0.3.2-reforged.md) · [Native showcase](docs/showcase/reforged/README.md).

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
