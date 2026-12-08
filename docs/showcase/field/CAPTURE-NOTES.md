# VØXSTEN 0.3.5 FIELD

[Release notes](../../releases/v0.3.5.md) · [Attribution](ATTRIBUTION.md) · [Manifest and SHA-256](manifest.json)

Ten native screenshots from the packaged Windows x64 portable, build 73.
The QA display was smaller than the target window, so CDP
`Emulation.setDeviceMetricsOverride` set the viewport to 1440 × 960 at 1× scale.
The native frames are unretouched.

| View | Interface | Screenshot |
| --- | --- | --- |
| home | EN / light | [PNG](screenshots/01-home-en-light.png) |
| home | RU / dark | [PNG](screenshots/01-home-ru-dark.png) |
| recording | RU / dark | [PNG](screenshots/02-recording-ru-dark.png) |
| history | RU / dark | [PNG](screenshots/03-history-ru-dark.png) |
| transcript | EN / light | [PNG](screenshots/04-transcript-en-light.png) |
| transcript | RU / dark | [PNG](screenshots/04-transcript-ru-dark.png) |
| compare | RU / dark | [PNG](screenshots/05-compare-ru-dark.png) |
| models | RU / dark | [PNG](screenshots/06-models-ru-dark.png) |
| runtime | RU / dark | [PNG](screenshots/07-runtime-ru-dark.png) |
| settings | RU / dark | [PNG](screenshots/08-settings-ru-dark.png) |

The application transcribed three synthetic Russian speech files locally with
`v3_e2e_ctc.fp32`. Compare ran `v3_e2e_ctc.int8` and `v3_e2e_ctc.fp32` on the
same recording. The screenshots document the interface and example output.
The separate [native QA report](../../qa/0.3.5-field-telemetry.md) records the execution check.
