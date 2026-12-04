# Objective acceptance scoring

`scripts/acceptance_scoring.py` is a standalone, offline scorer for **consented**
Telemost manual acceptance. It uses only the Python standard library; `ffprobe`
is optional and used only to measure audio durations. It starts no models,
makes no network calls, and reads only the files passed on the command line.

It reports:

- corpus WER/CER using the same normalization as the desktop app (lowercase,
  punctuation and symbols separate words; CER keeps only alphanumeric
  characters). Distance is divided by the reference length and may exceed 1.
- per-speaker turn coverage: reference same-speaker turns are matched to
  hypothesis turns with ≥50% temporal overlap, each hypothesis turn claimed
  once, with labels compared case-insensitively and never guessed.
- archive vs. ASR-input duration (ffprobe-probed or declared), delta and ratio,
  with a configurable tolerance to catch truncated or substituted input.

Optional gates (`--max-wer`, `--max-cer`, `--min-turn-coverage`,
`--require-duration`) turn the report into a pass/fail check; unset gates are
reported as `not_configured`. Exit codes: 0 pass, 1 gate failed, 2 invalid input.

```sh
python3 scripts/acceptance_scoring.py selftest
python3 scripts/acceptance_scoring.py score \
  --reference reference.json --hypothesis hypothesis.json \
  --archive-audio archive.wav --asr-input-audio asr-input.wav \
  --speaker-map speaker-map.json --max-wer 0.3 --min-turn-coverage 0.8 \
  --output report.json
```

Transcript input is a JSON list of segments (or an object with a `segments`
key) with `start_seconds`, `end_seconds`, `text` and optional `speaker_id`;
`start`/`end` are also accepted. Speakers without `speaker_id` are excluded
from coverage and produce a warning. The speaker map is a JSON object of
hypothesis label → reference label, needed when diarization labels differ.

The self-test uses `scripts/tests/fixtures/acceptance-scoring.json`, a purely
synthetic fixture. Consent and engine provenance must be checked separately by
the operator. This tool does not verify them and makes no claim that native
capture or Telemost itself was tested.
