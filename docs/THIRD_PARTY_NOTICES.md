# Third-party components and licenses

This document is an attribution and audit aid, not legal advice. The root [MIT license](../LICENSE) applies to this repository's original code only. It does **not** relicense model weights, converted artifacts, libraries, SDKs, or operating-system components. Each item remains subject to its upstream terms.

A Windows package built with `--notices docs/THIRD_PARTY_NOTICES.md` stages this file at the package root as `THIRD_PARTY_NOTICES.md`. The model inventory below applies only when the build also supplies `--essential-model-dir`. Preview packages built without it contain no model files.

## Upstream project and fork attribution

- **GigaAM Desktop**, the original application, was developed by **kwexz** (<https://github.com/kwexz/GigaAM-Desktop>). Its MIT copyright notice is preserved unchanged in the root [`LICENSE`](../LICENSE), which reads `Copyright (c) 2026 kwexz`.
- **VØXSTEN** by NZDS/SOFTWARE is an independent fork of that project. Fork changes do not remove or replace the original attribution.
- "GigaAM" is the upstream model family and engine name. It is not this product's name, and this application is not an official GigaAM distribution.

## Bundled Essential models

`scripts/package_voxsten_flutter.py` stages exactly these three files under `models/essential/`, after checking each byte count and full SHA-256 against the table below. Packaging fails closed on any mismatch. The same pins are the default `ARTIFACTS` generation in `src-tauri/src/model_manager.rs` and are recorded in [MODEL.md](MODEL.md).

| File | Upstream | Revision | Bytes | SHA-256 | Upstream notice |
| --- | --- | --- | ---: | --- | --- |
| `models/essential/v3_e2e_ctc.int8.onnx` | [`istupakov/gigaam-v3-onnx`](https://huggingface.co/istupakov/gigaam-v3-onnx) | `322c3b29492673eb7d0b434bfa9dfb8653e34d02` | 224,893,347 | `2e3fcb7a7b66030336fd10c2fcfb033bd1dc7e1bf238fe5cfd83b1d0cfc9d28e` | MIT, `LICENSE.txt` (below) |
| `models/essential/v3_e2e_ctc_vocab.txt` | same repository and revision | `322c3b2...` | 2,007 | `142de7570b3de5b3035ce111a89c228e80e6085273731d944093ddf24fa539cd` | MIT, `LICENSE.txt` (below) |
| `models/essential/silero_vad.onnx` | [`snakers4/silero-vad`](https://github.com/snakers4/silero-vad) | `1e261b036686cd0017d500ee96acd1c4ba572a9d` | 2,327,524 | `1a153a22f4509e292a94e67d6f9b85e8deb25b4988682b7e174c65279d8788e3` | MIT, `LICENSE` (below) |

The ASR file is an int8 ONNX conversion of GigaAM v3 E2E CTC. The conversion repository names `ai-sage/GigaAM-v3` as its base model and declares `license: mit` in its model card.

## Verbatim Essential model notices

The blocks below are reproduced verbatim from the pinned upstream revisions. They are the notices for the bundled files in the table above.

### GigaAM v3 ONNX conversion and vocabulary

- Upstream file: `LICENSE.txt` in `istupakov/gigaam-v3-onnx` at revision `322c3b29492673eb7d0b434bfa9dfb8653e34d02`.
- Fetched 2026-11-25 from <https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/LICENSE.txt>: 1,070 bytes, SHA-256 `f00de6715714c7a63d08639cdbfaa40224eefc407302614bd19f1a8b98c875aa`.
- That text is byte-identical (1,070 bytes, same SHA-256) to the `LICENSE` of the original model project [`salute-developers/GigaAM`](https://github.com/salute-developers/GigaAM), fetched the same day from <https://raw.githubusercontent.com/salute-developers/GigaAM/main/LICENSE>. The original repository is not revision-pinned by this project, so that comparison holds for its default branch on 2026-11-25 and for no other revision.
- Copyright line: `Copyright (c) 2024 GigaChat Team`.

```text
MIT License

Copyright (c) 2024 GigaChat Team

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Silero VAD

- Upstream file: `LICENSE` in `snakers4/silero-vad` at commit `1e261b036686cd0017d500ee96acd1c4ba572a9d`.
- Fetched 2026-11-25 from <https://raw.githubusercontent.com/snakers4/silero-vad/1e261b036686cd0017d500ee96acd1c4ba572a9d/LICENSE>: 1,075 bytes, SHA-256 `2e63e9a38b6e8fc0c7bc37ce174caca1862870856c6daf5697cfb785e925520b`.
- Copyright line: `Copyright (c) 2020-present Silero Team`.

```text
MIT License

Copyright (c) 2020-present Silero Team

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Other models downloaded on user request, not bundled

These artifacts are downloaded only by explicit user action and are never staged by the Windows packager, which accepts only the three Essential names above.

| Artifact | Upstream revision | Licensing evidence |
| --- | --- | --- |
| GigaAM v3 fp32 CTC, v3 RNNT, v3 E2E RNNT and their vocabularies | `istupakov/gigaam-v3-onnx@322c3b29492673eb7d0b434bfa9dfb8653e34d02` | Same `LICENSE.txt` as the Essential conversion; the verbatim MIT notice above covers them. |
| GigaAM multilingual CTC int8 | `istupakov/gigaam-multilingual-ctc-onnx@458860e1983aef670dd9795fb6af603c82767d5d` | Model card declares `license: mit`; the revision has **no** `LICENSE.txt` file, so no upstream copyright line was verified. Unresolved before any bundling. |
| GigaAM multilingual large CTC int8 and vocabulary | `istupakov/gigaam-multilingual-large-ctc-onnx@07665ab5e54371dd1ac7b8b10f06478003723573` | Same as above: card-declared MIT, no license file verified at that revision. |
| WeSpeaker / PyAnnote speaker embeddings | not pinned in the current manifest | Different upstream projects with their own terms; not verified here. |

## Native runtime components

The Windows desktop build requests DirectML and CUDA features in `src-tauri/Cargo.toml`; `Cargo.lock` pins `ort` and `ort-sys` to `2.0.0-rc.13`. The `ort-sys` build manifest (`build/download/dist.tsv`) labels its selected archives `ms@1.28.0`. The exact pinned Windows x64 CUDA/DirectML and Android ARM64 NNAPI archives were inspected after SHA-256 verification; neither contained a license or notice file. Runtime features compiled into the bridge are distinct from optional provider DLLs packaged separately.

| Component | Ships in a default package | Notice status |
| --- | --- | --- |
| ONNX Runtime core (Windows x64) | The inspected portable QA bundle contains the Rust bridge; it contains no standalone `onnxruntime.dll` | A reference MIT text is reproduced below; the exact native build's third-party notice set remains open. |
| `onnxruntime_providers_shared.dll` | Yes, listed in the packager allow-list | Part of the same ORT dist; covered by the ORT entry above. |
| `DirectML.dll` | Yes, present in the inspected package | The source repository's MIT text is reproduced below. The shipped binary's complete notices still need verification. |
| `onnxruntime_providers_cuda.dll`, `onnxruntime_providers_tensorrt.dll`, `onnxruntime_providers_nv_tensorrt_rtx.dll` | Only with an explicit `--include-provider` | NVIDIA CUDA / cuDNN / TensorRT redistributable terms, not reproduced. Must be resolved before any package includes them. |
| Android ARM64: ONNX Runtime from the `aarch64-linux-android+nnapi` build and `libc++_shared.so` from NDK r28c | The inspected QA APK contains `libgigaam_desktop_lib.so` and `libc++_shared.so`, but no standalone `libonnxruntime.so`. The bridge lists `libc++_shared.so` as an ELF dependency. | The exact NDK provides `NOTICE` and `NOTICE.toolchain`. Android packages do not yet include a verified runtime notice set. |

### ONNX Runtime

The MIT text below was read from a locally installed ONNX Runtime 1.32.0 Python distribution (`onnxruntime/LICENSE`, 1,073 bytes). The license text is the same MIT grant; the copyright line is reproduced from that file. The exact `LICENSE` inside the pinned 1.28.0 native distribution was not fetched in this pass.

```text
MIT License

Copyright (c) Microsoft Corporation

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Microsoft DirectML

- Upstream file: `LICENSE` in [`microsoft/DirectML`](https://github.com/microsoft/DirectML), default branch, fetched 2026-11-25 from <https://raw.githubusercontent.com/microsoft/DirectML/master/LICENSE>: 1,162 bytes, SHA-256 `27ebda9d51f0a56b7e281ccd8230a27236dcb51c05f64b07869ecf6e965d68b0`.

```text
    MIT License

    Copyright (c) Microsoft Corporation. All rights reserved.

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE
```

### Notices still missing before distribution

1. **ONNX Runtime and DirectML.** Identify the exact upstream source revisions and component notices for both pinned native archives and the shipped DirectML DLL. Neither archive contains those notices. A `ThirdPartyNotices.txt` from an unrelated distribution is not evidence for these exact binaries.
2. **CUDA and TensorRT provider libraries.** Optional. If `--include-provider` is used, verify the applicable terms for the actual NVIDIA libraries shipped, and include the required notices.
3. **Android libc++ and ONNX Runtime.** Include the applicable notices from the exact NDK prebuilts and ONNX Runtime build in the final package. The NDK notices were located, not integrated.

## Direct runtime and build dependencies

The complete resolved Rust dependency graph is recorded in `src-tauri/Cargo.lock`; JavaScript dependencies are recorded in `package-lock.json`. Important direct components include:

| Component | Purpose | Declared license |
| --- | --- | --- |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Native inference engine loaded through `ort` | MIT; see the native runtime section above |
| [`ort`](https://github.com/pykeio/ort) | Rust bindings and build integration for ONNX Runtime | MIT OR Apache-2.0 |
| [Tauri](https://github.com/tauri-apps/tauri) | Desktop shell and plugins | Apache-2.0 OR MIT |
| [Svelte](https://github.com/sveltejs/svelte), [SvelteKit](https://github.com/sveltejs/kit), [Vite](https://github.com/vitejs/vite) | Static application UI and build tooling | MIT |
| [Symphonia](https://github.com/pdeljanov/Symphonia) | Media demuxing and audio decoding | MPL-2.0 |
| [`shine-rs`](https://github.com/wshon/shine-rs) | MP3 encoding for optional live archives | LGPL-2.0 as declared by the resolved crate; upstream ships the GNU Library General Public License v2 text |
| [`wasapi`](https://github.com/HEnquist/wasapi-rs) | Windows microphone and loopback capture; a patched copy is vendored under `vendor/wasapi` | MIT; copyright and license text are retained in [`vendor/wasapi/LICENSE.txt`](../vendor/wasapi/LICENSE.txt) |
| [`screencapturekit`](https://github.com/doom-fish/screencapturekit-rs) | macOS microphone/system-audio capture | MIT OR Apache-2.0 |
| [`rusqlite`](https://github.com/rusqlite/rusqlite) | SQLite persistence; SQLite is bundled by the selected crate feature | MIT for `rusqlite`; SQLite itself is public domain per upstream |
| [`rubato`](https://github.com/HEnquist/rubato) | Audio resampling | MIT |
| [`flac-codec`](https://github.com/tuffy/flac-codec) | FLAC archive encoding | MIT OR Apache-2.0 |
| [`hound`](https://github.com/ruuda/hound), [`ndarray`](https://github.com/rust-ndarray/ndarray), [`rustfft`](https://github.com/ejmahler/RustFFT), [`reqwest`](https://github.com/seanmonstar/reqwest) | WAV I/O, tensors, FFT, and HTTPS model download | See each resolved package's license metadata and upstream license |

Operating-system APIs and redistributables (WebView2, Windows audio APIs, Apple ScreenCaptureKit, system WebView) remain governed by their platform terms.

## Distribution review notes

- No statement in this file grants legal clearance for publication. Unlisted or unverified items above remain open until someone with the rights decides.
- A package built with `--essential-model-dir` contains the three Essential files and needs the model notices above. A preview package built without it contains no model files and needs none of the model notices.
- Symphonia's MPL-2.0 and `shine-rs`'s LGPL-2.0 deserve explicit release-compliance review. The repository's own MIT label must not be used as a blanket statement for the complete executable.
- Before each public binary release, generate or refresh a machine-readable dependency/license report from the lockfiles and preserve all notices required by resolved dependency versions.
- When an upstream license declaration changes, the pinned revision, not the latest default branch, governs an already published release.

## Test audio fixtures (`tests/fixtures/besarab*`)

The `besarab-*` WAV/Ogg fixtures are derivatives of "Voice introduction of
Siarhei Besarab (Russian)" by Siarhei Besarab, licensed under CC BY-SA 4.0
(https://creativecommons.org/licenses/by-sa/4.0/),
source: https://commons.wikimedia.org/wiki/File:Voice_introduction_of_Siarhei_Besarab_(Russian).ogg .
Derivatives (mono 16 kHz PCM conversion, deterministic-noise variants) remain
CC BY-SA 4.0. Machine-readable attribution lives in `tests/fixtures/besarab.json`.
