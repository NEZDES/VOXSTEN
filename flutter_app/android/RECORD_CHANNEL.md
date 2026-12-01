# `voxsten/record` — foreground microphone channel

Android-only native channel that records one take from the device microphone
into an app-private WAV. It complements `voxsten/host` (sandbox paths) and
`voxsten/picker` (SAF import, shared-audio drain); it does not replace either.

The channel is deliberately narrow: microphone in, one WAV path out. It never
starts a service, never records while the app is not visible, and never
enqueues anything itself. The Dart queue (`enqueueFilePaths`) is a separate
slice that consumes the path returned by `stop`.

## Methods

| Method | Answers | Errors |
| --- | --- | --- |
| `start` | `{sampleRate: 16000, channels: 1, bitsPerSample: 16, maxDurationMillis: 600000}` | `record_busy`, `record_backgrounded`, `microphone_permission_denied`, `microphone_unavailable`, `record_unavailable`, `record_failed` |
| `stop` | `{path, bytes, durationMillis, sampleRate, channels, bitsPerSample, truncated, finalizedBy}` | `record_idle`, `record_empty`, `record_failed`, `record_stop_timeout`, `record_commit_failed` |
| `cancel` | `true` (idempotent) | — |

`start` asks for `android.permission.RECORD_AUDIO` at runtime when it is not
granted yet and begins the take after the grant. A refusal answers
`microphone_permission_denied`; a `start` while the app is off screen answers
`record_backgrounded` — recording is never moved to the background.

`stop` finalises the RIFF sizes before it answers, so `path` is always a
readable, complete WAV. `durationMillis` is computed from PCM frames at 16 kHz,
in whole milliseconds, not from wall-clock time. `truncated` is
`true` when the ten-minute cap stopped capture, and `finalizedBy` is one of
`user`, `lifecycle` or `limit`.

`cancel` discards the current take (and any take the lifecycle already
finalised). It is safe to call when nothing is running.

## Storage and format

- Scratch: `cacheDir/recording-temp/take-<epoch>-<token>.part.wav`
- Committed: `filesDir/recorded-audio/take-<epoch>-<token>.wav`

Both are app-private; no storage permission is requested. A take is written
with a zeroed 44-byte header and patched on finalisation. Cancellation discards
the take. If moving a complete WAV requires a copy, the copy is staged in the
destination directory and published only after validation. On `record_commit_failed`,
the complete scratch take stays available for another `stop` or for `cancel`.

Format: mono, 16 kHz, 16-bit PCM (`AudioRecord` source `VOICE_RECOGNITION`),
the rate the recognition pipeline consumes.

## Lifecycle

| Event | Behaviour |
| --- | --- |
| `start` | Begins capture in cache storage. |
| `stop` | Stops capture, patches the header, commits and answers with the path. |
| `cancel` | Stops capture and deletes the take. |
| Activity `onStop` | Stops the microphone and finalises the take into scratch storage; the next `stop` returns it, `cancel` deletes it. |
| Activity `onDestroy` | Aborts and deletes any unfinished take; the channel is detached. |
| 10-minute cap | Capture stops itself; `stop` reports `truncated: true`. |

A lifecycle-finalised take that is never collected is deleted when the next
`start` replaces it, so scratch storage cannot grow without bound. Starting a
new take while one is running answers `record_busy`; there is no implicit
restart.

## Contract for the Dart queue

```text
final take = await MethodChannel('voxsten/record').invokeMapMethod<String, Object?>('stop')
final path = take?['path']
if (path is String) await controller.enqueueFilePaths([path])
```

`stop` succeeds exactly once per take. Calling it again answers `record_idle`
rather than returning the same path twice. Import-only startup is unchanged:
the channel is only touched by an explicit user action.

## Tests

- `WavFormatTest` — header bytes and sizes, duration/limit math and rejection
  of malformed payload sizes (plain JVM).
- `RecordFilesTest` — private take naming, commit, and failed-copy cleanup (JVM).
- `WavRecorderTest` — setup errors, microphone release, stop timeout, and
  finalised WAV bytes using a scripted PCM source (JVM).

JVM tests do not verify device permissions, real microphone capture, or the
Android activity lifecycle. Those require device testing.