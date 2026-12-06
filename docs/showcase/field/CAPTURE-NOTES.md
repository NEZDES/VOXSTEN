# VØXSTEN 0.3.5 FIELD — showcase

Ten native screenshots of the packaged Windows build of VØXSTEN 0.3.5 FIELD (build 73),
captured for product communication and review.

## What is in the box

```
README.md
manifest.json          machine-readable index: view, locale, theme, size, SHA-256
ATTRIBUTION.md         authorship, licences, demo-data provenance
screenshots/
  01-home-ru-dark.png
  02-recording-ru-dark.png
  03-history-ru-dark.png
  04-transcript-ru-dark.png
  05-compare-ru-dark.png
  06-models-ru-dark.png
  07-runtime-ru-dark.png
  08-settings-ru-dark.png
  01-home-en-light.png
  04-transcript-en-light.png
```

All frames are 1440 × 960 px, 1× scale. Eight Russian/dark frames cover the full workstation;
two English/light frames (Home, Transcript) demonstrate localization and the light theme.

## What is real

The application is the packaged portable from the accepted 0.3.5 FIELD build. The recordings,
their durations, the model list with sizes, the comparison run and the runtime numbers are produced
by the real build: three synthetic Russian speech files were transcribed locally with
`v3_e2e_ctc.fp32`, and Compare ran `v3_e2e_ctc.int8` and `v3_e2e_ctc.fp32` on the same recording.
The interface text, transcripts and telemetry are not mocked.

## What is imposed

Only the viewport. The QA host display is smaller than the application's designed window, so the
WebView viewport was set to 1440 × 960 with CDP `Emulation.setDeviceMetricsOverride` before each
capture. The layout is the real application at its intended size.

## Demo data

The audio fixtures are synthesized speech (Windows SAPI, voice "Microsoft Irina Desktop") written
for this showcase. They contain no personal data, no client material and no third-party recording.
The transcript text is the real output of the recognition model on that speech.

## Usage

The screenshots may be used to describe, review or illustrate VØXSTEN 0.3.5 FIELD. If you publish
them, keep this attribution file with them. The application code is MIT-licensed; model weights keep
their own upstream terms (see `ATTRIBUTION.md`).
