# Live ASR input trace (opt-in, local)

`src-tauri/src/pipeline.rs` can record the exact 16 kHz mono windows that the
native CTC model receives from `transcribe_live_ready`. It exists so two
**consented** live captures (for example a Telemost session on two builds) can
be compared sample-for-sample, including the audio actually fed to ASR rather
than the archive file.

The trace is off unless every gate below is satisfied. It never runs for file
transcription and it never touches the network.

## Activation

All of these must be set in the app process environment:

| Variable | Meaning |
| --- | --- |
| `VOXSTEN_ASR_INPUT_TRACE=1` | Master switch. |
| `VOXSTEN_PROFILE_BASE=<absolute path>` | Isolated profile base; the resolved profile must report `isolated = true`. |
| `VOXSTEN_ASR_INPUT_TRACE_DIR=<absolute path>` | Output directory. After canonicalization it must stay inside the profile base. |
| `VOXSTEN_ASR_INPUT_TRACE_PCM=1` | Optional. Writes exact `f32le` PCM. Without it the run is metadata-only. |

`1`, `true` and any other non-empty value except `0`/`false` count as enabled.
If a gate is missing or invalid, the app logs `asr input trace: disabled; …`
and continues normally.

Example (Linux):

```sh
VOXSTEN_PROFILE_BASE=/srv/voxsten-profile \
VOXSTEN_ASR_INPUT_TRACE=1 \
VOXSTEN_ASR_INPUT_TRACE_DIR=/srv/voxsten-profile/diagnostics/asr-input \
VOXSTEN_ASR_INPUT_TRACE_PCM=1 \
  ./voxsten
```

## Output

- `trace-header.json` — version, creation time, sample rate, format, model
  variant, provider, device, profile id, and the active caps.
- `windows.jsonl` — one `window` event per model input: track
  (`microphone`/`system`), session id, `start_s`/`end_s` on the session
  timeline, sample count, duration, RMS, peak, and — only with PCM opt-in —
  the window SHA-256 and the `pcm_offset_bytes`/`pcm_samples` span in
  `windows.f32`. A final `stopped` event records the stop reason.
- `windows.f32` — only with `VOXSTEN_ASR_INPUT_TRACE_PCM=1`: raw little-endian
  f32, 16 kHz mono, concatenated in manifest order.
- `trace-summary.json` — written on drop: window count, PCM samples/bytes,
  stop reason, whether the trace disabled itself.

## Limits

- 512 windows per run, then a `stopped` event with `reason: "window_limit"`.
- 5 minutes (4,800,000 samples / 19.2 MB) of PCM. Windows that would exceed
  the budget are still listed with `pcm_truncated: true` and no span.
- Each traced model load creates a new `run-*` subdirectory. A restart or
  a new live session does not replace previous traces. Output files are
  created exclusively, never opened for truncation.
- Windows are speech regions, not a continuous recording: silence between
  chunks is absent and adjacent windows may overlap by the chunker's padding.
  Use `start_s`/`end_s` to place windows on the session timeline when
  comparing against an archive.
- Metadata mode still exposes levels and timings. Treat both modes as
  sensitive; only run them on captures with documented consent.

## Comparing two runs

Compare `trace-header.json` first (same sample rate, format, variant,
provider). With PCM enabled, pair windows by `track` + `seq`, check the
SHA-256 values and compare the `pcm_offset_bytes`/`pcm_samples` spans byte for
byte. Metadata-only runs can only compare counts, timings and levels — the
digest is deliberately absent without the PCM opt-in.

For the offline acceptance scorer, convert the exact PCM spans to a WAV
(16 kHz mono) or align them with `start_s`/`end_s`, then pass the result as
`--asr-input-audio` to `scripts/acceptance_scoring.py`.
