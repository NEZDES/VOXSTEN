# VØXSTEN

![VØXSTEN by NZDS/SOFTWARE. Sound into substance. A graphite Ø with a burgundy waveform.](docs/showcase/hero.jpg)

**Offline speech-to-text for Windows, built for Russian audio.** VØXSTEN (VOXSTEN) is an open-source desktop app that turns meetings, interviews, voice messages, and video into editable, timestamped transcripts. Record a microphone, a Windows application, or system audio, or import an existing file.

Transcription runs on your PC after a one-time model download. Start on CPU or use GPU-accelerated ASR through DirectML or NVIDIA CUDA on supported hardware. The local workflow needs no account, API key, Python, or Docker.

**[Download Windows x64 installer](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/voxsten-0.3.1-windows-x64-setup.exe)** · [Portable ZIP](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/voxsten-0.3.1-windows-x64-portable.zip) · [Release notes](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.1) · [Русский](README.ru.md)

[Quick start](#quick-start) · [Screenshots](#screenshots) · [Models and acceleration](#models-and-acceleration) · [FAQ](#faq) · [Build from source](#build-from-source)

## What is VØXSTEN?

VØXSTEN by **NZDS/SOFTWARE** puts capture, local transcription, playback, editing, and export in one Windows workspace. The default engine is GigaAM v3 E2E CTC, a Russian speech recognition model with built-in punctuation. The published v0.3.1 build uses a Tauri/Svelte desktop interface and a Rust core.

## Who is it for?

Russian-speaking teams, journalists, researchers, creators, and students who regularly turn recordings into notes, quotes, or subtitles. It also fits developers evaluating speech models on their own recordings and Windows hardware.

## Why use it?

- **Capture what you need.** Record a microphone, the system mix, or the process tree of an application. Import common audio and video files, including WAV, MP3, OGG/Opus, FLAC, M4A, MP4, MKV, and WebM.
- **Review in context.** Find recordings in searchable history, play audio from a timestamp, edit segments, and export plain text, Markdown, SRT, WebVTT, or JSON.
- **Choose how inference runs.** Use CPU, choose automatic GPU selection with CPU fallback, or require GPU execution. Compare installed models on the same saved audio and keep the original transcript intact.
- **Keep the default workflow local.** Optional speaker diarization can label speaker changes. Summaries and proofreading have their own settings and results, with local and configurable remote processing options.

## Use cases

| Recording | What to do in VØXSTEN |
| --- | --- |
| Team meeting | Capture the meeting app, then jump back to a timestamp to verify the wording of a decision. |
| Interview or podcast | Import the recording, edit segments against playback, and export quotes or an SRT subtitle draft. |
| Lecture or webinar | Transcribe archived audio or video and export notes as Markdown. |
| Voice message or memo | Drop in an audio file and copy the transcript into your notes. |
| ASR evaluation | Compare INT8 and FP32 on the same audio. Supply a reference transcript to calculate WER and CER. |

## Quick start

1. Run the [Windows x64 installer](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/voxsten-0.3.1-windows-x64-setup.exe), or extract the [portable ZIP](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/voxsten-0.3.1-windows-x64-portable.zip) in full and launch `voxsten.exe` with its neighboring DLLs intact.
2. On **Home**, download the standard Russian model when prompted. The initial download is approximately **227 MB**. The built-in recognition path works offline once the model is installed.
3. Drop an audio/video file into the app, or select **Microphone**, **Application**, or **System audio** and record. Application capture follows a process tree. A browser process can include multiple tabs.
4. Open **History**, select the recording, and review the transcript against playback. Edit, copy, or export it.

### System requirements

| Component | Requirement |
| --- | --- |
| Operating system | Windows x64. Windows 11 x64 is the documented verification platform. |
| Desktop runtime | Microsoft Edge WebView2 Runtime. |
| Basic transcription | CPU and disk space for the app, the selected model, and your recordings. The default model download also requires an internet connection during setup. |
| GPU acceleration | Optional. DirectML requires a compatible DirectX 12 GPU and driver. CUDA requires a compatible NVIDIA GPU and driver, CUDA 13 runtime libraries, and cuDNN 9. |

[SHA-256 checksums](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/SHA256SUMS.txt) · [First-run and data migration guide](docs/VOXSTEN.md)

## Screenshots

![VØXSTEN v0.3.1 Home showing microphone, application, system audio, and file capture options.](docs/showcase/01-home.png)

*Home. Choose an input or drop in a recording.*

![VØXSTEN History showing an editable Russian meeting transcript, segment timestamps, and playback controls.](docs/showcase/02-transcription.png)

*Transcript review. Revisit the audio from a segment timestamp and edit the text in place.*

![VØXSTEN Compare showing a Russian meeting transcript produced by GigaAM v3 E2E CTC in INT8 and FP32.](docs/showcase/04-comparison.png)

*Model comparison. Read the results side by side for the same recording.*

[All seven screenshots with captions](docs/showcase/README.md) · Captured in the Windows v0.3.1 app with demo data.

## Models and acceleration

| Recognition option | When to use it |
| --- | --- |
| **GigaAM v3 E2E CTC INT8** | Default Russian speech recognition with punctuation. Start here for everyday transcription. |
| **GigaAM v3 E2E CTC FP32** | Optional full-precision version for comparison. It uses more memory. Measure differences on your own audio. |
| **GigaAM v3 CTC INT8 / FP32** | Optional Russian CTC variants for comparison without built-in punctuation. |
| **GigaAM Multilingual CTC INT8** | Optional compact and large models for mixed-language recordings. Validate language coverage and output quality on your material. |
| **GigaAM v3 RNNT / E2E RNNT FP32** | Optional Russian model variants that use the separately configured ONNX ASR sidecar. The E2E model includes punctuation. |

For **CUDA transcription**, open **Settings → Advanced → Recognition**, choose **NVIDIA CUDA**, and run the CUDA check. **DirectML** is the other native Windows GPU backend. Choose **GPU only** if you need the job to fail when the selected GPU path is unavailable. The release notes record verified CUDA/CPU CTC and RNNT-sidecar paths. Performance depends on the hardware, runtime, model, and recording.

[Model artifacts and offline setup](docs/MODEL.md) · [Earlier RTX 2060 measurements](docs/BENCHMARKS-0.3.0-RTX2060.md)

## How it compares

| If your workflow starts with… | Where VØXSTEN fits |
| --- | --- |
| A hosted transcription service | On-device recognition after model setup, with local audio and transcript history. Hosted collaboration and centralized administration are different workflows. |
| A speech recognition CLI or SDK | A desktop workflow for capturing, finding, reviewing, and exporting recordings. A CLI or SDK fits scripting and embedding. |
| A general-purpose multilingual transcriber | Russian-first defaults, capture controls for Windows, and model comparison on your own recordings. Try the optional multilingual models if mixed-language audio is central to your work. |

## FAQ

**Does VØXSTEN work offline?** Yes. Install the selected local model while online. Local recording, recognition, playback, editing, and export then work offline. If you choose external ASR, audio goes to that server. Remote text processing sends the transcript and prompt to the configured endpoint. Google Drive backup is optional and separate from recognition.

**Do I need an NVIDIA GPU?** No. CPU transcription works without CUDA. DirectML is also available on compatible Windows hardware.

**Does it support Russian speech and punctuation?** Yes. The default GigaAM v3 E2E CTC model is designed for Russian and adds punctuation. Review names, specialist terms, noisy audio, and mixed-language speech against the recording.

**Can I make subtitles or identify speakers?** Export timed text as SRT or WebVTT. Optional diarization detects speaker changes and labels segments. You can edit those labels manually.

**Can I import an existing GigaAM Desktop library?** Yes. Close GigaAM Desktop and start the explicit read-only import from Settings with an empty VØXSTEN library. The [migration guide](docs/VOXSTEN.md) covers existing profiles and what gets copied.

**Which platforms can I download today?** The v0.3.1 release publishes Windows x64 only. Flutter builds for Windows and Android arm64 are development previews. The repository also documents an [experimental web mode](docs/WEB_CURRENT_SUPPORT.md).

## Build from source

On Windows, install Git, Node.js/npm, the Rust toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml), Visual Studio C++ Build Tools, and WebView2. Python 3 is used by the packaging command.

```powershell
git clone https://github.com/NEZDES/VOXSTEN.git
cd VOXSTEN
npm ci
npm run tauri build
python scripts/package-voxsten-windows.py
```

The build produces a Tauri executable and installer bundles. The packager assembles the Windows distribution files and checksums under `dist/voxsten`. See [Windows build and development previews](docs/BUILD.md) for Flutter, Android, and CI details.

## Project and license

[Changelog](CHANGELOG.md) · [Releases](https://github.com/NEZDES/VOXSTEN/releases) · [Report an issue](https://github.com/NEZDES/VOXSTEN/issues) · [Security policy](SECURITY.md)

VØXSTEN is maintained by **NZDS/SOFTWARE** and is an independent fork of [GigaAM Desktop](https://github.com/kwexz/GigaAM-Desktop), originally developed by **kwexz**. The original [MIT license](LICENSE) and copyright notice are preserved. Models and runtimes have their own terms, documented in [Third-party notices](docs/THIRD_PARTY_NOTICES.md).
