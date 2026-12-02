# VØXSTEN 0.3.2 — REFORGED · native showcase

14 screenshots captured from the real Windows build of VØXSTEN 0.3.2 (commit `620cc77`,
tag `v0.3.2`), running in an isolated QA profile with the real recognition model.

## Contents

```
ru/01-home.png                  ru/05-settings-appearance.png
ru/02-history.png               ru/06-settings-recognition.png
ru/03-transcript.png            ru/07-settings-runtime.png
ru/04-compare.png
en/01-home.png                  en/05-settings-appearance.png
en/02-history.png               en/06-settings-recognition.png
en/03-transcript.png            en/07-settings-runtime.png
```

Dark theme, 1440 × 960 px.

## What is real and what is imposed

Real: the application, the recordings, their durations, the installed model list and sizes,
the GPU state (`NVIDIA GeForce RTX 2060`, 6144 MB VRAM, DirectML verified, CUDA runtime absent),
and the transcript text produced by `v3_e2e_ctc.int8` on that GPU.

Imposed: the capture viewport. The QA host display is 1024 × 768, so the WebView viewport was
set to the application's designed 1440 × 960 with `Emulation.setDeviceMetricsOverride` before
each capture. The layout is the real application; only the viewport size is forced.

## Demo material attribution

The two recordings shown are derived from a public Wikimedia Commons recording:

- Author: **Siarhei Besarab**
- Source: <https://commons.wikimedia.org/wiki/File:Voice_introduction_of_Siarhei_Besarab_(Russian).ogg>
- Licence: **CC BY-SA 4.0** — <https://creativecommons.org/licenses/by-sa/4.0/>
- Changes: converted to mono 16 kHz PCM; a second derivative adds deterministic white noise.
  Derivatives remain licensed under CC BY-SA 4.0.
- This is a public licensed recording, not private user audio.

The screenshots themselves reproduce the application interface; they are published alongside
this attribution so the CC BY-SA 4.0 terms of the source audio are preserved.

## Manifest / Манифест

[Capture metadata and SHA-256 for all 14 unmodified frames](showcase-native-manifest.json). The manifest's `showcase-native/` prefix denotes the original archive location.

## Атрибуция демонстрационной речи

Автор записи — Сергей Бесараб (Siarhei Besarab). [Оригинал на Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Voice_introduction_of_Siarhei_Besarab_%28Russian%29.ogg) опубликован на условиях [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Аудио преобразовано в моно PCM 16 кГц. Во второй версии добавлен детерминированный белый шум. Производные аудиозаписи сохраняют лицензию CC BY-SA 4.0.
