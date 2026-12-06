# Attribution — VØXSTEN 0.3.5 FIELD showcase

## Application

- **VØXSTEN 0.3.5 FIELD**, build 73, source commit `ff0b5d8`, tag `v0.3.5`.
- Original application code and interface: **kwexz**, MIT License — `Copyright (c) 2026 kwexz`.
  The MIT text is distributed with the product (`LICENSE` in the repository).
- VØXSTEN is an independent product built on the GigaAM model family. It is not an official
  GigaAM distribution and the name "GigaAM" refers to the upstream models and engine.

## Recognition stack shown in the screenshots

| Component | Source | Licence |
|---|---|---|
| GigaAM v3 E2E CTC fp32 / int8 ONNX | [`istupakov/gigaam-v3-onnx`](https://huggingface.co/istupakov/gigaam-v3-onnx) at `322c3b2` | MIT (upstream `LICENSE.txt`) |
| Silero VAD | [`snakers4/silero-vad`](https://github.com/snakers4/silero-vad) at `1e261b0` | MIT |
| ONNX Runtime (CUDA provider) | Microsoft ONNX Runtime | MIT |

Model weights are **not** relicensed by the application's MIT licence; each item keeps its upstream
terms. Full notices ship with the product in [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md).

## Demo audio

The three recordings shown (`release-brief.wav`, `product-review.wav`, `field-notes.wav`) were
synthesized for this showcase with Windows SAPI, voice **Microsoft Irina Desktop**. They are
machine-generated speech written specifically as neutral product copy: no person was recorded, no
client material is present, and no third-party audio is reused.

## Screenshots

Captured from the packaged portable build on Windows x64 in an isolated QA profile. Viewport
1440 × 960 at 1× scale; the viewport size was forced through CDP because the QA display is smaller
than the designed window. Nothing in the interface, transcripts, model list or telemetry was
composed by hand.

Publication of these frames should keep this file alongside them.

## Editorial visuals

`hero.png`, `interface-pair.png` and `social-preview.jpg` use the native captures above,
proportionally resized on neutral graphite editorial canvases. No interface elements, transcripts,
measurements or charts were generated, repainted or substituted. Original captures are unchanged.
Brand composition: NZDS/SOFTWARE, FIELD profile; design baseline: NIDL v1.0,
`NZDS_DESIGN_LANGUAGE.md` (2026-12-04). Typography is rasterized from installed
Segoe UI, Bahnschrift and Consolas; no font files are redistributed.
