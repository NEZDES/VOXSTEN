#!/usr/bin/env python3
"""Offline archive-to-ASR PCM comparator.

This is a diagnostic, not an acceptance gate.  It reads a public reference WAV,
an archive WAV and one opt-in live ASR input trace run, verifies the trace's
own hashes/lengths, then locates every exact ``windows.f32`` input window in
the reference and in the archive by robust local envelope alignment.

Why an envelope and not a sample-by-sample subtraction: the archive is often a
different sample rate, codec or gain than the model input, so raw waveforms do
not line up.  A 20 ms log-RMS envelope with normalized cross-correlation is
scale/offset invariant and still localizes speech reliably.  The tool reports
the correlation and overlap for every match, so a low score is visible instead
of being rounded into a pass/fail verdict.

When the archive contains unrelated audio, the report still lists the
reference spans whose ASR windows were found in the reference but not in the
archive.  Spans that no ASR window covers stay marked "not observable": this
tool never invents archive coverage from silence between speech windows.

Only the Python standard library is required.  ``ffmpeg``/``ffprobe`` are used
when already installed; otherwise a small RIFF/WAVE reader handles PCM and
IEEE-float WAV files.  No network, model or cloud call is made.

Usage:
    python3 scripts/asr_pcm_compare.py compare \\
        --reference reference.wav --archive archive.wav \\
        --trace-dir /srv/voxsten-profile/diagnostics/asr-input/run-... \\
        --output report.json
    python3 scripts/asr_pcm_compare.py inspect --trace-dir .../run-...
    python3 scripts/asr_pcm_compare.py selftest

Usage caveat: reported coverage spans include silence, so coverage by itself
does not determine whether speech is missing -- read the per-window
correlation and the "not observable" spans too.  ``--output`` requires a
fresh file and refuses to overwrite an existing path.

Exit codes: 0 report produced and trace integrity is valid, 1 trace integrity
failed, 2 invalid input or usage.
"""
from __future__ import annotations

import argparse
import array
import hashlib
import json
import math
import os
import random
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Iterable, Sequence

TOOL_VERSION = 1
TARGET_RATE = 16_000
DEFAULT_FRAME_MS = 20.0
DEFAULT_MIN_CORRELATION = 0.7
DEFAULT_MIN_OVERLAP_SECONDS = 0.5
DEFAULT_MIN_GAP_SECONDS = 0.5
DEFAULT_COARSE_FACTOR = 4
MAX_LISTED_SPANS = 200
TRACE_VERSION = 2
TRACE_RUN_PREFIX = "run-"
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")
DISCLAIMER = (
    "Offline diagnostic of operator-supplied files only. It measures archive "
    "and exact ASR-input audio; it does not identify whether a renderer, "
    "capture path or archive writer dropped audio, and makes no claim about "
    "Telemost or any other service."
)


class InputError(Exception):
    """Invalid user input or an unreadable file."""


class TraceError(Exception):
    """The trace is structurally unusable."""


# ---------------------------------------------------------------------------
# Small helpers
# ---------------------------------------------------------------------------


def _finite_number(value: Any, name: str) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise InputError(f"{name} must be a number")
    number = float(value)
    if not math.isfinite(number):
        raise InputError(f"{name} must be finite")
    return number


def _json_round(value: float | None, digits: int = 6) -> float | None:
    if value is None or not math.isfinite(value):
        return None
    return round(value, digits)


def _median(values: Sequence[float]) -> float | None:
    if not values:
        return None
    ordered = sorted(values)
    middle = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[middle]
    return (ordered[middle - 1] + ordered[middle]) / 2.0


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _file_sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def _write_json(path: Path, payload: dict[str, Any]) -> None:
    path = path.expanduser()
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(
        json.dumps(payload, indent=2, ensure_ascii=False, allow_nan=False) + "\n",
        encoding="utf-8",
    )
    os.replace(temporary, path)


# ---------------------------------------------------------------------------
# Audio decoding (ffmpeg when present, stdlib RIFF reader otherwise)
# ---------------------------------------------------------------------------


@dataclass
class Audio:
    samples: array.array
    sample_rate: int
    duration_s: float
    source: str
    native_sample_rate: int | None
    native_channels: int | None
    native_codec: str | None
    path: str = ""
    warnings: list[str] = field(default_factory=list)


def _probe_audio(path: Path) -> dict[str, Any]:
    executable = shutil.which("ffprobe")
    if not executable:
        return {}
    command = [
        executable,
        "-v", "error",
        "-select_streams", "a:0",
        "-show_entries", "stream=sample_rate,channels,codec_name:format=duration",
        "-of", "json",
        str(path),
    ]
    try:
        result = subprocess.run(
            command, capture_output=True, text=True, timeout=30, check=False
        )
    except (OSError, subprocess.SubprocessError):
        return {}
    if result.returncode != 0:
        return {}
    try:
        payload = json.loads(result.stdout or "{}")
    except json.JSONDecodeError:
        return {}
    streams = payload.get("streams") or []
    if not streams:
        return {}
    stream = streams[0]
    try:
        return {
            "sample_rate": int(stream["sample_rate"]),
            "channels": int(stream["channels"]),
            "codec": str(stream.get("codec_name") or ""),
            "duration_s": float((payload.get("format") or {}).get("duration") or 0.0),
        }
    except (KeyError, TypeError, ValueError):
        return {}


def _sanitize_samples(samples: array.array, warnings: list[str]) -> array.array:
    bad = 0
    for index, value in enumerate(samples):
        if not math.isfinite(value):
            samples[index] = 0.0
            bad += 1
    if bad:
        warnings.append(f"replaced {bad} non-finite sample(s) with silence")
    return samples


def _decode_with_ffmpeg(path: Path) -> tuple[array.array | None, str | None]:
    executable = shutil.which("ffmpeg")
    if not executable:
        return None, None
    command = [
        executable,
        "-nostdin",
        "-v", "error",
        "-i", str(path),
        "-map", "0:a:0",
        "-vn", "-sn", "-dn",
        "-ac", "1",
        "-ar", str(TARGET_RATE),
        "-acodec", "pcm_f32le",
        "-f", "f32le",
        "pipe:1",
    ]
    try:
        result = subprocess.run(
            command, capture_output=True, timeout=300, check=False
        )
    except (OSError, subprocess.SubprocessError) as error:
        return None, str(error)
    if result.returncode != 0 or not result.stdout:
        detail = result.stderr.decode("utf-8", "replace").strip()
        return None, detail or "ffmpeg produced no audio"
    raw = result.stdout
    usable = len(raw) - (len(raw) % 4)
    if usable != len(raw):
        # A partial trailing sample is not audio; ignore it but say so.
        raw = raw[:usable]
    samples = array.array("f")
    samples.frombytes(raw)
    if sys.byteorder != "little":
        samples.byteswap()
    return samples, None


def _resample_linear_box(
    samples: array.array, source_rate: int, target_rate: int
) -> array.array:
    """Small dependency-free resampler used only for envelope diagnostics."""
    if source_rate == target_rate or not samples:
        return samples
    ratio = source_rate / target_rate
    output_length = int(round(len(samples) / ratio))
    if output_length <= 0:
        return array.array("f")
    output = array.array("f")
    if target_rate < source_rate:
        # Boxcar average over one source period, then sample at the target
        # grid.  This is enough to suppress aliasing for a 20 ms RMS envelope.
        width = max(1, int(round(ratio)))
        half = width / 2.0
        prefix = [0.0] * (len(samples) + 1)
        for index, value in enumerate(samples):
            prefix[index + 1] = prefix[index] + value
        for index in range(output_length):
            center = index * ratio
            low = max(0, int(math.floor(center - half)))
            high = min(len(samples), int(math.ceil(center + half)))
            if high <= low:
                high = min(len(samples), low + 1)
            output.append((prefix[high] - prefix[low]) / (high - low))
    else:
        step = source_rate / target_rate
        for index in range(output_length):
            position = index * step
            left = int(position)
            fraction = position - left
            first = samples[left]
            second = samples[left + 1] if left + 1 < len(samples) else first
            output.append(first + (second - first) * fraction)
    return output


def _read_wav_stdlib(path: Path) -> tuple[array.array, int, int, str]:
    """Decode PCM/IEEE-float RIFF/WAVE without third-party modules."""
    data = path.read_bytes()
    if len(data) < 12 or data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        raise InputError(f"{path} is not a RIFF/WAVE file")
    position = 12
    fmt: bytes | None = None
    pcm: bytes | None = None
    fact_samples: int | None = None
    while position + 8 <= len(data):
        chunk_id = data[position:position + 4]
        size = struct.unpack_from("<I", data, position + 4)[0]
        position += 8
        chunk = data[position:position + size]
        if chunk_id == b"fmt ":
            fmt = chunk
        elif chunk_id == b"data":
            pcm = chunk
        elif chunk_id == b"fact" and len(chunk) >= 4:
            fact_samples = struct.unpack_from("<I", chunk, 0)[0]
        position += size + (size & 1)
        if position > len(data):
            break
    if fmt is None or pcm is None:
        raise InputError(f"{path} is missing a fmt or data chunk")
    if len(fmt) < 16:
        raise InputError(f"{path} has a short fmt chunk")
    audio_format, channels, sample_rate, _byte_rate, block_align, bits = (
        struct.unpack_from("<HHIIHH", fmt, 0)
    )
    if audio_format == 0xFFFE and len(fmt) >= 40:
        # WAVE_FORMAT_EXTENSIBLE: the first two GUID bytes are the real format.
        audio_format = struct.unpack_from("<H", fmt, 24)[0]
    if channels <= 0 or sample_rate <= 0:
        raise InputError(f"{path} has invalid channel or sample-rate metadata")
    if block_align <= 0:
        block_align = channels * max(1, bits // 8)
    if block_align <= 0:
        raise InputError(f"{path} has an invalid block alignment")
    usable = len(pcm) - (len(pcm) % block_align)
    pcm = pcm[:usable]
    if not pcm:
        raise InputError(f"{path} contains no audio frames")
    frame_count = len(pcm) // block_align
    if fact_samples is not None and fact_samples > frame_count:
        # Some encoders pad the fact count; the data chunk is authoritative.
        pass

    codec = "pcm"
    if audio_format == 1:  # integer PCM
        if bits == 8:
            values = array.array("f", ((byte - 128) / 128.0 for byte in pcm))
            codec = "pcm_u8"
        elif bits == 16:
            integers = array.array("h")
            integers.frombytes(pcm)
            if sys.byteorder != "little":
                integers.byteswap()
            values = array.array("f", (value / 32768.0 for value in integers))
            codec = "pcm_s16le"
        elif bits == 24:
            values = array.array("f")
            for index in range(0, len(pcm), 3):
                raw = pcm[index] | (pcm[index + 1] << 8) | (pcm[index + 2] << 16)
                if raw & 0x800000:
                    raw -= 0x1000000
                values.append(raw / 8388608.0)
            codec = "pcm_s24le"
        elif bits == 32:
            integers = array.array("i")
            integers.frombytes(pcm)
            if sys.byteorder != "little":
                integers.byteswap()
            values = array.array("f", (value / 2147483648.0 for value in integers))
            codec = "pcm_s32le"
        else:
            raise InputError(f"{path} uses unsupported PCM width {bits}")
    elif audio_format == 3:  # IEEE float
        if bits == 32:
            values = array.array("f")
            values.frombytes(pcm)
            if sys.byteorder != "little":
                values.byteswap()
            codec = "pcm_f32le"
        elif bits == 64:
            doubles = array.array("d")
            doubles.frombytes(pcm)
            if sys.byteorder != "little":
                doubles.byteswap()
            values = array.array("f", doubles)
            codec = "pcm_f64le"
        else:
            raise InputError(f"{path} uses unsupported float width {bits}")
    else:
        raise InputError(f"{path} uses unsupported WAVE format {audio_format}")

    if channels == 1:
        mono = array.array("f", values)
    else:
        mono = array.array("f")
        for index in range(0, len(values) - channels + 1, channels):
            frame = values[index:index + channels]
            mono.append(sum(frame) / channels)
    return mono, sample_rate, channels, codec


def decode_audio(path: str | Path) -> Audio:
    path = Path(path).expanduser()
    if not path.is_file():
        raise InputError(f"audio file not found: {path}")
    probe = _probe_audio(path)
    warnings: list[str] = []
    samples, ffmpeg_error = _decode_with_ffmpeg(path)
    if samples is not None:
        samples = _sanitize_samples(samples, warnings)
        return Audio(
            samples=samples,
            sample_rate=TARGET_RATE,
            duration_s=len(samples) / TARGET_RATE,
            source="ffmpeg",
            native_sample_rate=probe.get("sample_rate"),
            native_channels=probe.get("channels"),
            native_codec=probe.get("codec"),
            path=str(path),
            warnings=warnings,
        )
    try:
        mono, native_rate, native_channels, codec = _read_wav_stdlib(path)
    except Exception as error:  # noqa: BLE001 - report a single actionable error
        detail = ffmpeg_error or str(error)
        raise InputError(f"cannot decode {path}: {detail}") from error
    mono = _sanitize_samples(mono, warnings)
    if native_rate != TARGET_RATE:
        warnings.append(
            f"stdlib decoder resampled {native_rate} Hz to {TARGET_RATE} Hz"
        )
        mono = _resample_linear_box(mono, native_rate, TARGET_RATE)
    return Audio(
        samples=mono,
        sample_rate=TARGET_RATE,
        duration_s=len(mono) / TARGET_RATE,
        source="stdlib-wav",
        native_sample_rate=native_rate,
        native_channels=native_channels,
        native_codec=codec,
        path=str(path),
        warnings=warnings,
    )


# ---------------------------------------------------------------------------
# Trace loading and integrity checks
# ---------------------------------------------------------------------------


@dataclass
class TraceWindow:
    seq: int
    track: str
    session_id: str
    start_s: float
    end_s: float
    samples: int
    duration_s: float
    rms: float
    peak: float
    sha256: str | None
    pcm_offset_bytes: int | None
    pcm_samples: int | None
    pcm_truncated: bool
    pcm: array.array | None
    raw: dict[str, Any]


@dataclass
class TraceData:
    run_dir: Path
    header: dict[str, Any]
    summary: dict[str, Any] | None
    windows: list[TraceWindow]
    stopped: dict[str, Any] | None
    pcm_file: Path | None
    pcm_bytes: bytes | None
    issues: list[dict[str, Any]] = field(default_factory=list)
    hash_checked: int = 0
    hash_mismatches: int = 0
    level_mismatches: int = 0
    span_gaps: int = 0

    @property
    def errors(self) -> list[dict[str, Any]]:
        return [issue for issue in self.issues if issue["severity"] == "error"]

    @property
    def warnings(self) -> list[dict[str, Any]]:
        return [issue for issue in self.issues if issue["severity"] == "warning"]

    @property
    def metadata_only(self) -> bool:
        return self.header.get("sample_format") == "none" or self.pcm_file is None

    @property
    def has_pcm(self) -> bool:
        return bool(self.pcm_bytes) and self.pcm_file is not None


def _add_issue(
    issues: list[dict[str, Any]],
    severity: str,
    code: str,
    detail: str,
    seq: int | None = None,
) -> None:
    issue: dict[str, Any] = {"severity": severity, "code": code, "detail": detail}
    if seq is not None:
        issue["seq"] = seq
    issues.append(issue)


def _resolve_run_dir(path: Path, run_name: str | None, latest: bool) -> Path:
    path = path.expanduser()
    if not path.exists():
        raise InputError(f"trace path not found: {path}")
    if path.is_file():
        if path.name == "windows.jsonl":
            return path.parent
        raise InputError(
            f"{path} is not a trace directory (expected windows.jsonl inside)"
        )
    if run_name:
        candidate = path / run_name
        if not (candidate / "windows.jsonl").is_file():
            raise InputError(f"run directory not found: {candidate}")
        return candidate
    if (path / "windows.jsonl").is_file():
        return path
    runs = sorted(
        (
            entry
            for entry in path.iterdir()
            if entry.is_dir() and entry.name.startswith(TRACE_RUN_PREFIX)
        ),
        key=lambda entry: entry.stat().st_mtime,
    )
    if not runs:
        raise InputError(
            f"{path} contains no windows.jsonl and no {TRACE_RUN_PREFIX}* run directory"
        )
    if len(runs) > 1 and not latest:
        names = ", ".join(entry.name for entry in runs[-5:])
        raise InputError(
            f"{path} contains {len(runs)} run directories ({names}); "
            "pass --run <name> or --latest"
        )
    return runs[-1]


def _parse_manifest(
    manifest_path: Path, issues: list[dict[str, Any]]
) -> tuple[list[dict[str, Any]], dict[str, Any] | None]:
    try:
        text = manifest_path.read_text(encoding="utf-8", errors="replace")
    except OSError as error:
        raise InputError(f"cannot read {manifest_path}: {error}") from error
    raw_lines = text.splitlines()
    events: list[dict[str, Any]] = []
    stopped: dict[str, Any] | None = None
    if text and not text.endswith(("\n", "\r")):
        _add_issue(
            issues,
            "warning",
            "manifest_missing_final_newline",
            "windows.jsonl does not end with a newline; the last line may be a partial write",
        )
    for line_number, line in enumerate(raw_lines, start=1):
        stripped = line.strip()
        if not stripped:
            _add_issue(
                issues,
                "warning",
                "manifest_blank_line",
                f"blank line at windows.jsonl:{line_number}",
            )
            continue
        try:
            event = json.loads(stripped)
        except json.JSONDecodeError as error:
            is_last = line_number == len(raw_lines)
            _add_issue(
                issues,
                "warning" if is_last else "error",
                "manifest_truncated_tail" if is_last else "manifest_malformed_line",
                f"windows.jsonl:{line_number}: {error.msg}",
            )
            continue
        if not isinstance(event, dict):
            _add_issue(
                issues,
                "error",
                "manifest_non_object",
                f"windows.jsonl:{line_number}: event is not a JSON object",
            )
            continue
        kind = event.get("event")
        if kind == "window":
            events.append(event)
        elif kind == "stopped":
            if stopped is not None:
                _add_issue(
                    issues,
                    "error",
                    "multiple_stopped_events",
                    "windows.jsonl contains more than one stopped event",
                )
            stopped = event
        else:
            _add_issue(
                issues,
                "warning",
                "manifest_unknown_event",
                f"windows.jsonl:{line_number}: unknown event {kind!r}",
            )
    return events, stopped


def _span_bytes(
    pcm_bytes: bytes | None, offset: int, samples: int, issues: list[dict[str, Any]], seq: int
) -> bytes | None:
    if pcm_bytes is None:
        _add_issue(
            issues, "error", "pcm_file_missing",
            "window declares a PCM span but windows.f32 is absent", seq,
        )
        return None
    length = samples * 4
    if offset < 0 or length < 0 or offset + length > len(pcm_bytes):
        _add_issue(
            issues,
            "error",
            "pcm_span_out_of_bounds",
            f"span {offset}+{length} exceeds windows.f32 size {len(pcm_bytes)}",
            seq,
        )
        return None
    return pcm_bytes[offset:offset + length]


def _levels(samples: Sequence[float]) -> tuple[float, float]:
    if not samples:
        return 0.0, 0.0
    total = 0.0
    peak = 0.0
    for value in samples:
        numeric = float(value)
        total += numeric * numeric
        peak = max(peak, abs(numeric))
    return math.sqrt(total / len(samples)), peak


def _close(first: float, second: float, tolerance: float = 1e-6) -> bool:
    return abs(first - second) <= tolerance + tolerance * max(abs(first), abs(second))


def load_trace(
    path: str | Path, run_name: str | None = None, latest: bool = False
) -> TraceData:
    run_dir = _resolve_run_dir(Path(path), run_name, latest)
    issues: list[dict[str, Any]] = []

    header_path = run_dir / "trace-header.json"
    header: dict[str, Any] = {}
    if not header_path.is_file():
        _add_issue(
            issues, "error", "header_missing", f"{header_path} is missing"
        )
    else:
        try:
            loaded = json.loads(header_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as error:
            _add_issue(
                issues, "error", "header_unreadable", f"{header_path}: {error}"
            )
        else:
            if isinstance(loaded, dict):
                header = loaded
            else:
                _add_issue(
                    issues, "error", "header_not_object",
                    "trace-header.json is not a JSON object",
                )

    if header:
        if header.get("v") != TRACE_VERSION:
            _add_issue(
                issues, "error", "unsupported_trace_version",
                f"trace version {header.get('v')!r}, expected {TRACE_VERSION}",
            )
        if header.get("kind") != "voxsten.live_asr_input_trace":
            _add_issue(
                issues, "error", "header_kind_mismatch",
                f"unexpected header kind {header.get('kind')!r}",
            )
        if header.get("sample_rate") != TARGET_RATE:
            _add_issue(
                issues, "error", "header_sample_rate",
                f"sample_rate {header.get('sample_rate')!r}, expected {TARGET_RATE}",
            )
        if header.get("channels") != 1:
            _add_issue(
                issues, "error", "header_channels",
                f"channels {header.get('channels')!r}, expected 1",
            )
        sample_format = header.get("sample_format")
        if sample_format not in {"f32le", "none"}:
            _add_issue(
                issues, "error", "header_sample_format",
                f"unsupported sample_format {sample_format!r}",
            )
        if header.get("isolated_profile") is not True:
            _add_issue(
                issues, "warning", "header_not_isolated",
                "header does not assert isolated_profile=true",
            )
        for key in ("variant", "provider", "device", "profile_id"):
            if not isinstance(header.get(key), str):
                _add_issue(
                    issues, "warning", "header_field_missing",
                    f"header field {key!r} is missing or not a string",
                )
        if not isinstance(header.get("max_windows"), int):
            _add_issue(
                issues, "warning", "header_max_windows",
                "max_windows is missing or not an integer",
            )
        if not isinstance(header.get("max_pcm_samples"), int):
            _add_issue(
                issues, "warning", "header_max_pcm_samples",
                "max_pcm_samples is missing or not an integer",
            )

    events, stopped = _parse_manifest(run_dir / "windows.jsonl", issues)

    pcm_path = run_dir / "windows.f32"
    pcm_bytes: bytes | None = None
    sample_format = header.get("sample_format")
    if pcm_path.is_file():
        try:
            pcm_bytes = pcm_path.read_bytes()
        except OSError as error:
            _add_issue(
                issues, "error", "pcm_unreadable", f"{pcm_path}: {error}"
            )
        if sample_format == "none":
            _add_issue(
                issues, "warning", "unexpected_pcm_file",
                "windows.f32 exists although the header says sample_format=none",
            )
    elif sample_format == "f32le":
        _add_issue(
            issues, "error", "pcm_file_missing",
            "header says sample_format=f32le but windows.f32 is absent",
        )

    windows: list[TraceWindow] = []
    seen_seq: set[int] = set()
    previous_seq = 0
    expected_offset = 0
    for index, event in enumerate(events):
        seq_value = event.get("seq")
        if isinstance(seq_value, bool) or not isinstance(seq_value, int) or seq_value <= 0:
            _add_issue(
                issues, "error", "window_seq_invalid",
                f"window {index} has invalid seq {seq_value!r}",
            )
            continue
        seq = seq_value
        if seq in seen_seq:
            _add_issue(
                issues, "error", "window_seq_duplicate",
                f"duplicate window seq {seq}", seq,
            )
            continue
        seen_seq.add(seq)
        if seq <= previous_seq:
            _add_issue(
                issues, "error", "window_seq_order",
                f"window seq {seq} follows {previous_seq}", seq,
            )
        elif seq != previous_seq + 1:
            _add_issue(
                issues, "warning", "window_seq_gap",
                f"window seq jumps from {previous_seq} to {seq}", seq,
            )
        previous_seq = seq

        track = event.get("track")
        if track not in {"microphone", "system"}:
            _add_issue(
                issues, "error", "window_track_invalid",
                f"invalid track {track!r}", seq,
            )
            track = str(track)
        session_id = event.get("session_id")
        if not isinstance(session_id, str):
            _add_issue(
                issues, "warning", "window_session_id",
                "session_id is missing or not a string", seq,
            )
            session_id = ""

        try:
            start_s = _finite_number(event.get("start_s"), f"window {seq} start_s")
            end_s = _finite_number(event.get("end_s"), f"window {seq} end_s")
            duration_s = _finite_number(event.get("duration_s"), f"window {seq} duration_s")
            rms = _finite_number(event.get("rms"), f"window {seq} rms")
            peak = _finite_number(event.get("peak"), f"window {seq} peak")
        except InputError as error:
            _add_issue(issues, "error", "window_number_invalid", str(error), seq)
            continue
        if end_s < start_s:
            _add_issue(
                issues, "error", "window_time_reversed",
                f"end_s {end_s} precedes start_s {start_s}", seq,
            )
        samples_value = event.get("samples")
        if isinstance(samples_value, bool) or not isinstance(samples_value, int) or samples_value <= 0:
            _add_issue(
                issues, "error", "window_samples_invalid",
                f"invalid sample count {samples_value!r}", seq,
            )
            continue
        samples = samples_value
        expected_duration = samples / TARGET_RATE
        if not _close(duration_s, expected_duration, 1e-6):
            _add_issue(
                issues, "error", "window_duration_mismatch",
                f"duration_s {duration_s} != samples/{TARGET_RATE} ({expected_duration})",
                seq,
            )
        if rms < 0 or peak < 0:
            _add_issue(
                issues, "error", "window_level_negative",
                f"negative rms/peak ({rms}, {peak})", seq,
            )

        digest = event.get("sha256")
        if digest is not None and (
            not isinstance(digest, str) or not SHA256_RE.match(digest)
        ):
            _add_issue(
                issues, "error", "window_sha256_format",
                f"sha256 is not 64 lowercase hex characters: {digest!r}", seq,
            )
            digest = None
        if digest is not None and sample_format == "none":
            _add_issue(
                issues, "warning", "window_digest_without_pcm",
                "sha256 is present although the header says sample_format=none", seq,
            )

        offset_value = event.get("pcm_offset_bytes")
        pcm_samples_value = event.get("pcm_samples")
        truncated = event.get("pcm_truncated") is True
        has_offset = offset_value is not None
        has_pcm_samples = pcm_samples_value is not None
        if has_offset != has_pcm_samples:
            _add_issue(
                issues, "error", "window_span_incomplete",
                "pcm_offset_bytes and pcm_samples must appear together", seq,
            )
        offset: int | None = None
        pcm_samples: int | None = None
        if has_offset and has_pcm_samples:
            if (
                isinstance(offset_value, bool)
                or not isinstance(offset_value, int)
                or offset_value < 0
                or isinstance(pcm_samples_value, bool)
                or not isinstance(pcm_samples_value, int)
                or pcm_samples_value <= 0
            ):
                _add_issue(
                    issues, "error", "window_span_invalid",
                    f"invalid span ({offset_value!r}, {pcm_samples_value!r})", seq,
                )
            else:
                offset = offset_value
                pcm_samples = pcm_samples_value
                if offset % 4:
                    _add_issue(
                        issues, "error", "window_span_alignment",
                        f"pcm_offset_bytes {offset} is not a multiple of 4", seq,
                    )
                if pcm_samples != samples:
                    _add_issue(
                        issues, "error", "window_span_length",
                        f"pcm_samples {pcm_samples} != samples {samples}", seq,
                    )
                if offset != expected_offset:
                    _add_issue(
                        issues, "error", "pcm_span_not_contiguous",
                        f"pcm_offset_bytes {offset}, expected {expected_offset}", seq,
                    )
                expected_offset = offset + samples * 4
                if truncated:
                    _add_issue(
                        issues, "warning", "window_span_truncated_flag",
                        "window has both a span and pcm_truncated=true", seq,
                    )
        elif not truncated and sample_format == "f32le":
            _add_issue(
                issues, "error", "window_span_missing",
                "PCM-enabled window has neither a span nor pcm_truncated=true", seq,
            )
        if sample_format == "none" and (has_offset or digest is not None):
            _add_issue(
                issues, "error", "span_with_metadata_only_header",
                "window carries PCM span/digest although the header says "
                "sample_format=none", seq,
            )
        if truncated and not has_offset:
            _add_issue(
                issues, "warning", "window_pcm_truncated",
                "window exceeded the PCM budget and was not stored", seq,
            )

        pcm: array.array | None = None
        if offset is not None and pcm_samples is not None:
            span = _span_bytes(pcm_bytes, offset, pcm_samples, issues, seq)
            if span is not None:
                if digest is not None:
                    actual_digest = _sha256_bytes(span)
                    if actual_digest != digest:
                        _add_issue(
                            issues, "error", "pcm_hash_mismatch",
                            f"sha256 {actual_digest} != manifest {digest}", seq,
                        )
                    else:
                        # Counted after the loop through TraceData; keep local.
                        pass
                pcm = array.array("f")
                pcm.frombytes(span)
                if sys.byteorder != "little":
                    pcm.byteswap()
                actual_rms, actual_peak = _levels(pcm)
                if not _close(actual_rms, rms, 1e-5) or not _close(actual_peak, peak, 1e-5):
                    _add_issue(
                        issues, "error", "window_level_mismatch",
                        f"declared rms/peak ({rms:.6f}, {peak:.6f}) != "
                        f"PCM ({actual_rms:.6f}, {actual_peak:.6f})", seq,
                    )

        windows.append(
            TraceWindow(
                seq=seq,
                track=track,
                session_id=session_id,
                start_s=start_s,
                end_s=end_s,
                samples=samples,
                duration_s=duration_s,
                rms=rms,
                peak=peak,
                sha256=digest,
                pcm_offset_bytes=offset,
                pcm_samples=pcm_samples,
                pcm_truncated=truncated,
                pcm=pcm,
                raw=event,
            )
        )

    # Counters for the report.  They are derived from the issues above so the
    # report and the validation cannot drift apart.
    hash_mismatches = sum(1 for issue in issues if issue["code"] == "pcm_hash_mismatch")
    level_mismatches = sum(1 for issue in issues if issue["code"] == "window_level_mismatch")
    span_gaps = sum(1 for issue in issues if issue["code"] == "pcm_span_not_contiguous")
    hash_checked = sum(
        1 for window in windows
        if window.sha256 is not None and window.pcm is not None
    )

    if pcm_bytes is not None:
        if expected_offset != len(pcm_bytes):
            if expected_offset < len(pcm_bytes):
                code = "pcm_trailing_bytes"
                detail = (
                    f"windows.f32 has {len(pcm_bytes) - expected_offset} byte(s) "
                    f"after the last declared span"
                )
            else:
                code = "pcm_missing_bytes"
                detail = (
                    f"windows.f32 is {expected_offset - len(pcm_bytes)} byte(s) "
                    f"shorter than the declared spans"
                )
            _add_issue(issues, "error", code, detail)
        if len(pcm_bytes) % 4:
            _add_issue(
                issues, "error", "pcm_size_not_f32",
                f"windows.f32 size {len(pcm_bytes)} is not a multiple of 4",
            )

    declared_pcm_samples = sum(
        window.pcm_samples for window in windows if window.pcm_samples is not None
    )
    if windows:
        max_windows = header.get("max_windows")
        if isinstance(max_windows, int) and len(windows) > max_windows:
            _add_issue(
                issues, "error", "window_cap_exceeded",
                f"{len(windows)} windows exceed max_windows {max_windows}",
            )
        max_pcm = header.get("max_pcm_samples")
        if isinstance(max_pcm, int) and declared_pcm_samples > max_pcm:
            _add_issue(
                issues, "error", "pcm_cap_exceeded",
                f"{declared_pcm_samples} PCM samples exceed max_pcm_samples {max_pcm}",
            )
        if isinstance(max_windows, int) and len(windows) == max_windows and stopped is None:
            _add_issue(
                issues, "warning", "window_cap_without_stop",
                "window count equals max_windows but no stopped event is present",
            )

    summary: dict[str, Any] | None = None
    summary_path = run_dir / "trace-summary.json"
    if summary_path.is_file():
        try:
            loaded_summary = json.loads(summary_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as error:
            _add_issue(
                issues, "error", "summary_unreadable", f"{summary_path}: {error}"
            )
        else:
            if isinstance(loaded_summary, dict):
                summary = loaded_summary
            else:
                _add_issue(
                    issues, "error", "summary_not_object",
                    "trace-summary.json is not a JSON object",
                )
    else:
        _add_issue(
            issues, "warning", "summary_missing",
            "trace-summary.json is missing (the trace may not have closed cleanly)",
        )

    if summary is not None:
        if summary.get("v") != TRACE_VERSION:
            _add_issue(
                issues, "error", "summary_version",
                f"summary version {summary.get('v')!r}, expected {TRACE_VERSION}",
            )
        if summary.get("kind") != "voxsten.live_asr_input_trace_summary":
            _add_issue(
                issues, "warning", "summary_kind",
                f"unexpected summary kind {summary.get('kind')!r}",
            )
        if summary.get("windows") != len(windows):
            _add_issue(
                issues, "error", "summary_window_count",
                f"summary windows {summary.get('windows')!r} != parsed {len(windows)}",
            )
        if summary.get("pcm_samples") != declared_pcm_samples:
            _add_issue(
                issues, "error", "summary_pcm_samples",
                f"summary pcm_samples {summary.get('pcm_samples')!r} "
                f"!= parsed {declared_pcm_samples}",
            )
        actual_pcm_bytes = len(pcm_bytes) if pcm_bytes is not None else 0
        if summary.get("pcm_bytes") != actual_pcm_bytes:
            _add_issue(
                issues, "error", "summary_pcm_bytes",
                f"summary pcm_bytes {summary.get('pcm_bytes')!r} "
                f"!= file size {actual_pcm_bytes}",
            )
        if summary.get("disabled") is True:
            _add_issue(
                issues, "warning", "summary_disabled",
                "summary says the trace disabled itself",
            )
        if stopped is not None:
            if summary.get("stopped") != stopped.get("reason"):
                _add_issue(
                    issues, "error", "summary_stop_reason",
                    f"summary stopped {summary.get('stopped')!r} "
                    f"!= stopped event {stopped.get('reason')!r}",
                )
            if stopped.get("windows") != len(windows):
                _add_issue(
                    issues, "error", "stop_window_count",
                    f"stopped event windows {stopped.get('windows')!r} "
                    f"!= parsed {len(windows)}",
                )
            if stopped.get("pcm_samples") != declared_pcm_samples:
                _add_issue(
                    issues, "error", "stop_pcm_samples",
                    f"stopped event pcm_samples {stopped.get('pcm_samples')!r} "
                    f"!= parsed {declared_pcm_samples}",
                )
            if stopped.get("reason") != "window_limit":
                _add_issue(
                    issues, "warning", "stop_reason_unknown",
                    f"unexpected stop reason {stopped.get('reason')!r}",
                )
        elif summary.get("stopped") is not None:
            _add_issue(
                issues, "warning", "summary_stop_without_event",
                "summary records a stop reason but windows.jsonl has no stopped event",
            )

    return TraceData(
        run_dir=run_dir,
        header=header,
        summary=summary,
        windows=windows,
        stopped=stopped,
        pcm_file=pcm_path if pcm_bytes is not None else None,
        pcm_bytes=pcm_bytes,
        issues=issues,
        hash_checked=hash_checked,
        hash_mismatches=hash_mismatches,
        level_mismatches=level_mismatches,
        span_gaps=span_gaps,
    )


def trace_report(trace: TraceData) -> dict[str, Any]:
    tracks: dict[str, int] = {}
    for window in trace.windows:
        tracks[window.track] = tracks.get(window.track, 0) + 1
    pcm_info: dict[str, Any] = {
        "present": trace.has_pcm,
        "path": str(trace.pcm_file) if trace.pcm_file else None,
        "file_bytes": len(trace.pcm_bytes) if trace.pcm_bytes is not None else 0,
        "declared_samples": sum(
            window.pcm_samples or 0 for window in trace.windows
        ),
        "declared_bytes": sum(
            (window.pcm_samples or 0) * 4 for window in trace.windows
        ),
        "hash_checked": trace.hash_checked,
        "hash_verified": trace.hash_checked - trace.hash_mismatches,
        "hash_mismatches": trace.hash_mismatches,
        "level_mismatches": trace.level_mismatches,
        "span_gaps": trace.span_gaps,
    }
    if trace.pcm_file:
        pcm_info["file_sha256"] = _file_sha256(trace.pcm_file)
    return {
        "status": (
            "fail" if trace.errors
            else ("metadata_only" if trace.metadata_only else "pass")
        ),
        "run_dir": str(trace.run_dir),
        "header": trace.header,
        "summary": trace.summary,
        "stopped": trace.stopped,
        "window_count": len(trace.windows),
        "tracks": tracks,
        "pcm": pcm_info,
        "errors": trace.errors,
        "warnings": trace.warnings,
        "issues": trace.issues,
    }


# ---------------------------------------------------------------------------
# Envelope alignment
# ---------------------------------------------------------------------------


@dataclass
class Alignment:
    found: bool
    score: float | None
    offset_s: float | None
    overlap_s: float
    lag_frames: int | None
    second_score: float | None
    note: str | None = None

    def as_dict(self, min_correlation: float, min_overlap_s: float) -> dict[str, Any]:
        return {
            "found": self.found,
            "score": _json_round(self.score, 4),
            "offset_s": _json_round(self.offset_s, 4),
            "overlap_s": _json_round(self.overlap_s, 4),
            "lag_frames": self.lag_frames,
            "second_score": _json_round(self.second_score, 4),
            "min_correlation": min_correlation,
            "min_overlap_seconds": min_overlap_s,
            "note": self.note,
        }


def _envelope(samples: Sequence[float], frame_samples: int) -> list[float]:
    count = len(samples) // frame_samples
    envelope: list[float] = [0.0] * count
    for frame in range(count):
        base = frame * frame_samples
        total = 0.0
        for index in range(base, base + frame_samples):
            value = float(samples[index])
            total += value * value
        rms = math.sqrt(total / frame_samples)
        envelope[frame] = 20.0 * math.log10(rms + 1e-9)
    return envelope


def _pool_envelope(envelope: Sequence[float], factor: int) -> list[float]:
    if factor <= 1:
        return list(envelope)
    pooled: list[float] = []
    for start in range(0, len(envelope) - factor + 1, factor):
        pooled.append(sum(envelope[start:start + factor]) / factor)
    if not pooled and envelope:
        pooled.append(sum(envelope) / len(envelope))
    return pooled


def _prefix(values: Sequence[float]) -> tuple[list[float], list[float]]:
    sums = [0.0] * (len(values) + 1)
    squares = [0.0] * (len(values) + 1)
    for index, value in enumerate(values):
        sums[index + 1] = sums[index] + value
        squares[index + 1] = squares[index] + value * value
    return sums, squares


def _ncc_at(
    x: Sequence[float],
    y: Sequence[float],
    x_sums: Sequence[float],
    x_squares: Sequence[float],
    y_sums: Sequence[float],
    y_squares: Sequence[float],
    lag: int,
) -> float | None:
    overlap = min(len(x), len(y) - lag)
    if overlap <= 1:
        return None
    sum_x = x_sums[overlap]
    sum_x2 = x_squares[overlap]
    sum_y = y_sums[lag + overlap] - y_sums[lag]
    sum_y2 = y_squares[lag + overlap] - y_squares[lag]
    variance_x = sum_x2 - sum_x * sum_x / overlap
    variance_y = sum_y2 - sum_y * sum_y / overlap
    if variance_x <= 1e-12 or variance_y <= 1e-12:
        return 0.0
    cross = 0.0
    for index in range(overlap):
        cross += x[index] * y[lag + index]
    covariance = cross - sum_x * sum_y / overlap
    score = covariance / math.sqrt(variance_x * variance_y)
    if score > 1.0:
        return 1.0
    if score < -1.0:
        return -1.0
    return score


def _required_overlap(
    x_length: int, y_length: int, frame_seconds: float, min_overlap_s: float
) -> int:
    full = min(x_length, y_length)
    minimum_seconds = max(1, int(math.ceil(min_overlap_s / frame_seconds)))
    return min(full, max(minimum_seconds, int(math.ceil(0.6 * full))))


def _best_lag(
    x: Sequence[float],
    y: Sequence[float],
    frame_seconds: float,
    min_overlap_s: float,
    coarse_factor: int,
) -> tuple[int | None, float | None, int, float | None]:
    if len(x) < 2 or len(y) < 2:
        return None, None, 0, None
    x_sums, x_squares = _prefix(x)
    y_sums, y_squares = _prefix(y)
    minimum_overlap = _required_overlap(
        len(x), len(y), frame_seconds, min_overlap_s
    )
    max_lag = max(0, len(y) - len(x))
    coarse_x = _pool_envelope(x, coarse_factor)
    coarse_y = _pool_envelope(y, coarse_factor)
    if len(coarse_x) < 2 or len(coarse_y) < 2:
        coarse_x, coarse_y = list(x), list(y)
        coarse_factor = 1
    coarse_x_sums, coarse_x_squares = _prefix(coarse_x)
    coarse_y_sums, coarse_y_squares = _prefix(coarse_y)
    coarse_max_lag = max(0, len(coarse_y) - len(coarse_x))
    coarse_scores: list[tuple[float, int]] = []
    for lag in range(coarse_max_lag + 1):
        score = _ncc_at(
            coarse_x, coarse_y, coarse_x_sums, coarse_x_squares,
            coarse_y_sums, coarse_y_squares, lag,
        )
        if score is not None:
            coarse_scores.append((score, lag))
    if not coarse_scores:
        return None, None, 0, None
    coarse_scores.sort(key=lambda item: item[0], reverse=True)
    separation = max(1, len(coarse_x) // 2)
    candidates: list[tuple[float, int]] = []
    for score, lag in coarse_scores:
        if all(abs(lag - other) >= separation for _, other in candidates):
            candidates.append((score, lag))
        if len(candidates) >= 6:
            break

    best_lag: int | None = None
    best_score: float | None = None
    evaluated: dict[int, float | None] = {}
    for _coarse_score, coarse_lag in candidates:
        center = coarse_lag * coarse_factor
        low = max(0, center - coarse_factor)
        high = min(max_lag, center + coarse_factor)
        for lag in range(low, high + 1):
            if lag in evaluated:
                continue
            score = _ncc_at(
                x, y, x_sums, x_squares, y_sums, y_squares, lag
            )
            evaluated[lag] = score
            if score is not None and (best_score is None or score > best_score):
                best_score = score
                best_lag = lag
    if best_lag is None or best_score is None:
        return None, None, 0, None

    # The coarse pass may have missed a peak just outside its ±factor window.
    # Widen once around the winner, then stop.
    for lag in range(max(0, best_lag - 2 * coarse_factor),
                     min(max_lag, best_lag + 2 * coarse_factor) + 1):
        if lag in evaluated:
            continue
        score = _ncc_at(x, y, x_sums, x_squares, y_sums, y_squares, lag)
        evaluated[lag] = score
        if score is not None and score > best_score:
            best_score = score
            best_lag = lag

    overlap = min(len(x), len(y) - best_lag)
    if overlap < minimum_overlap:
        return None, None, overlap, None
    second = max(
        (
            score
            for lag, score in evaluated.items()
            if score is not None and abs(lag - best_lag) > max(2, len(x) // 4)
        ),
        default=None,
    )
    return best_lag, best_score, overlap, second


def align_window(
    window: Sequence[float],
    target: Sequence[float],
    frame_ms: float = DEFAULT_FRAME_MS,
    min_overlap_s: float = DEFAULT_MIN_OVERLAP_SECONDS,
    coarse_factor: int = DEFAULT_COARSE_FACTOR,
) -> Alignment:
    frame_samples = max(1, int(round(TARGET_RATE * frame_ms / 1000.0)))
    frame_seconds = frame_samples / TARGET_RATE
    window_envelope = _envelope(window, frame_samples)
    target_envelope = _envelope(target, frame_samples)
    if len(window_envelope) < 2:
        return Alignment(False, None, None, 0.0, None, None, "window shorter than two frames")
    if len(target_envelope) < 2:
        return Alignment(False, None, None, 0.0, None, None, "target shorter than two frames")
    lag, score, overlap, second = _best_lag(
        window_envelope, target_envelope, frame_seconds, min_overlap_s, coarse_factor
    )
    if lag is None or score is None:
        return Alignment(
            False, score, None, overlap * frame_seconds, lag, second,
            "insufficient overlap or no stable envelope peak",
        )
    # Parabolic interpolation around the winning 20 ms frame.
    refined_lag = float(lag)
    x_sums, x_squares = _prefix(window_envelope)
    y_sums, y_squares = _prefix(target_envelope)
    if 0 < lag < len(target_envelope) - len(window_envelope):
        scores = {}
        for offset in (-1, 0, 1):
            neighbor = lag + offset
            scores[neighbor] = _ncc_at(
                window_envelope, target_envelope, x_sums, x_squares,
                y_sums, y_squares, neighbor,
            )
        left, middle, right = scores[lag - 1], scores[lag], scores[lag + 1]
        if left is not None and middle is not None and right is not None:
            denominator = left - 2.0 * middle + right
            if abs(denominator) > 1e-9:
                delta = 0.5 * (left - right) / denominator
                if -0.5 <= delta <= 0.5:
                    refined_lag = lag + delta
                    score = middle - 0.25 * (left - right) * delta
    offset_s = refined_lag * frame_seconds
    return Alignment(
        True,
        max(-1.0, min(1.0, float(score))),
        offset_s,
        overlap * frame_seconds,
        lag,
        second,
    )


# ---------------------------------------------------------------------------
# Interval coverage
# ---------------------------------------------------------------------------


def _merge_intervals(
    intervals: Iterable[tuple[float, float]], total: float
) -> list[tuple[float, float]]:
    cleaned: list[tuple[float, float]] = []
    for start, end in intervals:
        start = max(0.0, float(start))
        end = min(float(total), float(end))
        if end > start:
            cleaned.append((start, end))
    cleaned.sort()
    merged: list[tuple[float, float]] = []
    for start, end in cleaned:
        if merged and start <= merged[-1][1] + 1e-6:
            merged[-1] = (merged[-1][0], max(merged[-1][1], end))
        else:
            merged.append((start, end))
    return merged


def _gaps(
    total: float,
    intervals: Iterable[tuple[float, float]],
    min_gap_s: float,
) -> list[dict[str, Any]]:
    merged = _merge_intervals(intervals, total)
    gaps: list[dict[str, Any]] = []
    cursor = 0.0
    for start, end in merged:
        if start - cursor >= min_gap_s:
            gaps.append({
                "start_s": _json_round(cursor, 4),
                "end_s": _json_round(start, 4),
                "duration_s": _json_round(start - cursor, 4),
            })
        cursor = max(cursor, end)
    if total - cursor >= min_gap_s:
        gaps.append({
            "start_s": _json_round(cursor, 4),
            "end_s": _json_round(total, 4),
            "duration_s": _json_round(total - cursor, 4),
        })
    return gaps


def _covered_seconds(intervals: Iterable[tuple[float, float]], total: float) -> float:
    return sum(end - start for start, end in _merge_intervals(intervals, total))


def _span_list(
    intervals: Iterable[tuple[float, float]], total: float, min_gap_s: float
) -> list[dict[str, Any]]:
    """Merge intervals and expose them as spans (not gaps)."""
    merged = _merge_intervals(intervals, total)
    return [
        {
            "start_s": _json_round(start, 4),
            "end_s": _json_round(end, 4),
            "duration_s": _json_round(end - start, 4),
        }
        for start, end in merged
        if end - start >= min_gap_s
    ]


# ---------------------------------------------------------------------------
# Comparison report
# ---------------------------------------------------------------------------


def _segment_rms(
    samples: Sequence[float], offset_s: float | None, duration_s: float
) -> float | None:
    if offset_s is None:
        return None
    start = max(0, int(round(offset_s * TARGET_RATE)))
    end = min(len(samples), start + int(round(duration_s * TARGET_RATE)))
    if end <= start:
        return None
    return _levels(samples[start:end])[0]


def _level_delta_db(window_rms: float, target_rms: float | None) -> float | None:
    if target_rms is None or target_rms <= 0 or window_rms <= 0:
        return None
    return 20.0 * math.log10(window_rms / target_rms)


def _pearson(first: Sequence[float], second: Sequence[float]) -> float | None:
    count = min(len(first), len(second))
    if count < 2:
        return None
    sum_x = 0.0
    sum_y = 0.0
    sum_x2 = 0.0
    sum_y2 = 0.0
    sum_xy = 0.0
    for index in range(count):
        x = float(first[index])
        y = float(second[index])
        sum_x += x
        sum_y += y
        sum_x2 += x * x
        sum_y2 += y * y
        sum_xy += x * y
    variance_x = sum_x2 - sum_x * sum_x / count
    variance_y = sum_y2 - sum_y * sum_y / count
    if variance_x <= 1e-12 or variance_y <= 1e-12:
        return 0.0
    covariance = sum_xy - sum_x * sum_y / count
    score = covariance / math.sqrt(variance_x * variance_y)
    return max(-1.0, min(1.0, score))


def _estimate_global_shift(
    entries: Sequence[tuple[int, int, float]],
    reference_env: Sequence[float],
    archive_env: Sequence[float],
    frame_seconds: float,
    min_correlation: float,
    coarse_factor: int,
) -> dict[str, Any]:
    """Find the one archive shift that explains the most windows.

    Independent per-window correlation is not enough: repetitive speech can
    produce a 0.7-0.8 score at the wrong place.  A real archive is a single
    timeline, so the true shift makes several windows line up at once.  Rank
    candidate shifts by how many windows clear the correlation threshold, then
    by mean score.  A single very strong anchor is accepted when there is only
    one window to use.
    """
    if not entries or len(reference_env) < 2 or len(archive_env) < 2:
        return {
            "accepted": False, "shift_s": None, "support": 0,
            "mean_score": None, "top_score": None, "evaluated": 0,
        }
    minimum_shift = -max(start + length for start, length, _ in entries)
    maximum_shift = len(archive_env) - min(start for start, _, _ in entries)
    if maximum_shift < minimum_shift:
        return {
            "accepted": False, "shift_s": None, "support": 0,
            "mean_score": None, "top_score": None, "evaluated": 0,
        }
    step = max(1, coarse_factor)

    def evaluate(shift: int) -> dict[str, Any]:
        scores: list[float] = []
        weights: list[float] = []
        support = 0
        top: float | None = None
        for start, length, weight in entries:
            lag = start + shift
            if lag < 0 or lag + length > len(archive_env):
                continue
            score = _pearson(
                reference_env[start:start + length],
                archive_env[lag:lag + length],
            )
            if score is None:
                continue
            scores.append(score)
            weights.append(weight)
            if score >= min_correlation:
                support += 1
            top = score if top is None else max(top, score)
        if not scores:
            return {"support": 0, "mean": None, "top": None, "count": 0}
        mean = sum(score * weight for score, weight in zip(scores, weights)) / sum(weights)
        return {"support": support, "mean": mean, "top": top, "count": len(scores)}

    candidates: list[tuple[int, float, float, int, dict[str, Any]]] = []
    for shift in range(minimum_shift, maximum_shift + 1, step):
        result = evaluate(shift)
        if result["count"]:
            candidates.append((
                int(result["support"]), float(result["mean"] or 0.0),
                float(result["top"] or 0.0), shift, result,
            ))
    if not candidates:
        return {
            "accepted": False, "shift_s": None, "support": 0,
            "mean_score": None, "top_score": None, "evaluated": 0,
        }
    candidates.sort(reverse=True)
    best_shift = candidates[0][3]
    refined: list[tuple[int, float, float, int, dict[str, Any]]] = []
    for shift in range(best_shift - step, best_shift + step + 1):
        result = evaluate(shift)
        if result["count"]:
            refined.append((
                int(result["support"]), float(result["mean"] or 0.0),
                float(result["top"] or 0.0), shift, result,
            ))
    refined.sort(reverse=True)
    support, mean, top, shift, _result = refined[0]
    minimum_support = 1 if len(entries) == 1 else 2
    accepted = (
        (support >= minimum_support and mean >= 0.5)
        or (support >= 1 and top >= 0.9)
    )
    return {
        "accepted": accepted,
        "shift_s": shift * frame_seconds,
        "support": support,
        "mean_score": mean,
        "top_score": top,
        "evaluated": len(refined),
    }


def _local_coverage(
    window_env: Sequence[float],
    archive_env: Sequence[float],
    lag0: int,
    frame_seconds: float,
    threshold: float,
) -> tuple[list[tuple[float, float]], float]:
    """Find which parts of one window are present at a fixed archive lag.

    Each 20 ms frame is scored using a 0.5 s envelope window centred on it.
    This catches a window that is only half present at the archive boundary
    instead of collapsing it to one all-or-nothing correlation.
    """
    count = len(window_env)
    if count <= 0:
        return [], 0.0
    half = max(1, int(round(0.25 / frame_seconds)))
    covered = [False] * count
    for index in range(count):
        low = max(0, index - half)
        high = min(count, index + half + 1)
        archive_low = lag0 + low
        archive_high = lag0 + high
        if archive_low < 0 or archive_high > len(archive_env):
            continue
        score = _pearson(
            window_env[low:high],
            archive_env[archive_low:archive_high],
        )
        if score is not None and score >= threshold:
            covered[index] = True
    spans: list[tuple[float, float]] = []
    start: int | None = None
    for index, flag in enumerate(covered):
        if flag and start is None:
            start = index
        elif not flag and start is not None:
            spans.append((start * frame_seconds, index * frame_seconds))
            start = None
    if start is not None:
        spans.append((start * frame_seconds, count * frame_seconds))
    return spans, sum(covered) / count


def _subtract_spans(
    start: float, end: float, covered: Sequence[tuple[float, float]]
) -> list[tuple[float, float]]:
    missing: list[tuple[float, float]] = []
    cursor = start
    for covered_start, covered_end in sorted(covered):
        if covered_end <= cursor:
            continue
        if covered_start > cursor:
            missing.append((cursor, min(covered_start, end)))
        cursor = max(cursor, covered_end)
        if cursor >= end:
            break
    if cursor < end:
        missing.append((cursor, end))
    return [(left, right) for left, right in missing if right > left]


def compare(
    trace: TraceData,
    reference: Audio,
    archive: Audio,
    *,
    min_correlation: float = DEFAULT_MIN_CORRELATION,
    min_overlap_s: float = DEFAULT_MIN_OVERLAP_SECONDS,
    min_gap_s: float = DEFAULT_MIN_GAP_SECONDS,
    frame_ms: float = DEFAULT_FRAME_MS,
    coarse_factor: int = DEFAULT_COARSE_FACTOR,
) -> dict[str, Any]:
    frame_samples = max(1, int(round(TARGET_RATE * frame_ms / 1000.0)))
    frame_seconds = frame_samples / TARGET_RATE
    reference_env = _envelope(reference.samples, frame_samples)
    archive_env = _envelope(archive.samples, frame_samples)
    probe_threshold = min(0.95, max(min_correlation, 0.75))

    # 1. Locate every exact ASR window in the public reference.  The reference
    # is the content that was played, so a per-window local alignment is both
    # reliable and independent of the archive's timeline.
    reference_matches: dict[int, Alignment] = {}
    reference_offsets: dict[int, float] = {}
    for window in trace.windows:
        if window.pcm is None:
            continue
        match = align_window(
            window.pcm, reference.samples, frame_ms, min_overlap_s, coarse_factor
        )
        reference_matches[window.seq] = match
        if (
            match.score is not None
            and match.score >= min_correlation
            and match.overlap_s >= min_overlap_s
            and match.offset_s is not None
        ):
            reference_offsets[window.seq] = match.offset_s

    # 2. Estimate one archive timeline shift from all reference-localized
    # windows.  Repetitive speech can score 0.7-0.8 at the wrong place; a real
    # archive makes several windows line up at the same shift.
    shift_entries: list[tuple[int, int, float]] = []
    for window in trace.windows:
        offset = reference_offsets.get(window.seq)
        if offset is None:
            continue
        start_frame = int(round(offset / frame_seconds))
        length = max(1, int(round(window.duration_s / frame_seconds)))
        if start_frame < 0 or start_frame >= len(reference_env):
            continue
        length = min(length, len(reference_env) - start_frame)
        if length < 2:
            continue
        shift_entries.append((start_frame, length, float(length)))
    # Bound the global-shift search on very long traces.  Sample across the
    # timeline rather than taking only the first N windows, so a present
    # region late in the session still anchors the shift.
    if len(shift_entries) > 64:
        stride = int(math.ceil(len(shift_entries) / 64))
        shift_entries = shift_entries[::stride]
    shift_info = _estimate_global_shift(
        shift_entries,
        reference_env,
        archive_env,
        frame_seconds,
        min_correlation,
        coarse_factor,
    )
    use_global = bool(shift_info["accepted"]) and shift_info["shift_s"] is not None
    global_shift = float(shift_info["shift_s"]) if use_global else None
    independent_threshold = max(min_correlation, 0.85)

    window_reports: list[dict[str, Any]] = []
    reference_intervals: list[tuple[float, float]] = []
    archive_intervals: list[tuple[float, float]] = []
    both_intervals: list[tuple[float, float]] = []
    reference_only: list[tuple[float, float]] = []
    archive_only: list[tuple[float, float]] = []
    reference_drifts: list[float] = []
    full_offsets: list[float] = []
    missing_from_archive: list[dict[str, Any]] = []
    partial_in_archive: list[dict[str, Any]] = []
    missing_from_reference: list[dict[str, Any]] = []
    unlocalized: list[dict[str, Any]] = []
    archive_full_count = 0
    archive_partial_count = 0
    both_count = 0

    for window in trace.windows:
        if window.pcm is None:
            continue
        ref_match = reference_matches[window.seq]
        ref_offset = reference_offsets.get(window.seq)
        ref_found = ref_offset is not None
        window_env = _envelope(window.pcm, frame_samples)

        archive_full = False
        archive_partial = False
        archive_found = False
        archive_offset: float | None = None
        archive_score: float | None = None
        coverage_relative: list[tuple[float, float]] = []
        coverage_ratio = 0.0

        if use_global and ref_found and global_shift is not None:
            archive_offset = ref_offset + global_shift
            lag0 = int(round(archive_offset / frame_seconds))
            if 0 <= lag0 and lag0 + len(window_env) <= len(archive_env):
                archive_score = _pearson(
                    window_env, archive_env[lag0:lag0 + len(window_env)]
                )
            if 0 <= lag0 < len(archive_env):
                coverage_relative, coverage_ratio = _local_coverage(
                    window_env, archive_env, lag0, frame_seconds, probe_threshold
                )
            archive_full = bool(
                archive_score is not None
                and archive_score >= min_correlation
                and archive_offset >= 0
                and archive_offset + window.duration_s <= archive.duration_s + 1e-6
            )
            if archive_full:
                coverage_relative = [(0.0, window.duration_s)]
                coverage_ratio = 1.0
            else:
                archive_partial = coverage_ratio >= 0.25
            archive_found = archive_full or archive_partial
        else:
            # No consistent archive shift (or no reference anchor for this
            # window): use a stricter independent match so a repetitive
            # wrong-place correlation is not reported as present.
            arc_match = align_window(
                window.pcm, archive.samples, frame_ms, min_overlap_s, coarse_factor
            )
            archive_score = arc_match.score
            archive_offset = arc_match.offset_s
            if (
                archive_score is not None
                and archive_score >= independent_threshold
                and arc_match.overlap_s >= min_overlap_s
                and archive_offset is not None
            ):
                archive_full = True
                archive_found = True
                coverage_relative = [(0.0, window.duration_s)]
                coverage_ratio = 1.0
            elif (
                archive_score is not None
                and archive_score >= min_correlation
                and archive_offset is not None
            ):
                lag0 = int(round(archive_offset / frame_seconds))
                if 0 <= lag0 < len(archive_env):
                    coverage_relative, coverage_ratio = _local_coverage(
                        window_env, archive_env, lag0, frame_seconds, probe_threshold
                    )
                archive_partial = coverage_ratio >= 0.25
                archive_found = archive_partial

        if archive_full:
            archive_full_count += 1
        elif archive_partial:
            archive_partial_count += 1

        archive_coverage_absolute = (
            [
                (archive_offset + start, archive_offset + end)
                for start, end in coverage_relative
            ]
            if archive_offset is not None
            else []
        )
        if archive_found and archive_offset is not None:
            archive_intervals.extend(archive_coverage_absolute)

        if ref_found and ref_offset is not None:
            ref_span = (ref_offset, ref_offset + window.duration_s)
            reference_intervals.append(ref_span)
            reference_drifts.append(ref_offset - window.start_s)
            covered_ref = (
                [
                    (ref_offset + start, ref_offset + end)
                    for start, end in coverage_relative
                ]
                if archive_found
                else []
            )
            both_intervals.extend(covered_ref)
            missing_spans = _subtract_spans(ref_span[0], ref_span[1], covered_ref)
            reference_only.extend(missing_spans)
            if archive_full and archive_offset is not None:
                full_offsets.append(archive_offset - ref_offset)
            if archive_full:
                verdict = "matched"
                both_count += 1
            elif archive_partial:
                verdict = "partial"
                both_count += 1
                partial_in_archive.append({
                    "seq": window.seq,
                    "track": window.track,
                    "reference_start_s": _json_round(ref_offset, 4),
                    "reference_end_s": _json_round(
                        ref_offset + window.duration_s, 4
                    ),
                    "covered_s": _json_round(
                        sum(end - start for start, end in coverage_relative), 4
                    ),
                    "missing_spans": _span_list(
                        missing_spans, reference.duration_s, min_gap_s
                    ),
                })
            else:
                verdict = "missing_from_archive"
                missing_from_archive.append({
                    "seq": window.seq,
                    "track": window.track,
                    "start_s": _json_round(ref_offset, 4),
                    "end_s": _json_round(ref_offset + window.duration_s, 4),
                    "score": _json_round(ref_match.score, 4),
                })
        elif archive_found and archive_offset is not None:
            verdict = "not_in_reference"
            archive_only.extend(archive_coverage_absolute)
            missing_from_reference.append({
                "seq": window.seq,
                "track": window.track,
                "start_s": _json_round(archive_offset, 4),
                "end_s": _json_round(archive_offset + window.duration_s, 4),
                "score": _json_round(archive_score, 4),
            })
        else:
            verdict = "unlocalized"
            unlocalized.append({
                "seq": window.seq,
                "track": window.track,
                "reference_score": _json_round(ref_match.score, 4),
                "archive_score": _json_round(archive_score, 4),
            })

        archive_rms = _segment_rms(
            archive.samples,
            archive_offset if archive_found else None,
            window.duration_s,
        )
        coverage_spans = [
            {
                "start_s": _json_round(start, 4),
                "end_s": _json_round(end, 4),
                "duration_s": _json_round(end - start, 4),
            }
            for start, end in coverage_relative
        ]
        coverage_absolute = [
            {
                "start_s": _json_round(start, 4),
                "end_s": _json_round(end, 4),
                "duration_s": _json_round(end - start, 4),
            }
            for start, end in archive_coverage_absolute
        ]
        window_reports.append({
            "seq": window.seq,
            "track": window.track,
            "session_id": window.session_id,
            "declared": {
                "start_s": _json_round(window.start_s, 4),
                "end_s": _json_round(window.end_s, 4),
                "duration_s": _json_round(window.duration_s, 4),
                "samples": window.samples,
                "rms": _json_round(window.rms, 6),
                "peak": _json_round(window.peak, 6),
                "pcm_offset_bytes": window.pcm_offset_bytes,
                "pcm_samples": window.pcm_samples,
                "pcm_truncated": window.pcm_truncated,
            },
            "reference": {
                **ref_match.as_dict(min_correlation, min_overlap_s),
                "found": ref_found,
                "drift_s": _json_round(
                    ref_offset - window.start_s, 4
                ) if ref_found and ref_offset is not None else None,
            },
            "archive": {
                "mode": (
                    "global_shift"
                    if use_global and ref_found and global_shift is not None
                    else "independent"
                ),
                "found": archive_found,
                "full": archive_full,
                "partial": archive_partial,
                "score": _json_round(archive_score, 4),
                "offset_s": _json_round(archive_offset, 4),
                "coverage_s": _json_round(
                    sum(end - start for start, end in coverage_relative), 4
                ),
                "coverage_ratio": _json_round(coverage_ratio, 4),
                "coverage_spans": coverage_spans,
                "coverage_spans_absolute": coverage_absolute,
                "level_delta_db": _json_round(
                    _level_delta_db(window.rms, archive_rms), 2
                ),
            },
            "verdict": verdict,
        })

    median_drift = _median(reference_drifts)
    drift_spread = (
        max(reference_drifts) - min(reference_drifts)
        if reference_drifts else None
    )
    mapped_declared: list[tuple[float, float]] = []
    for window in trace.windows:
        shift = median_drift if median_drift is not None else 0.0
        mapped_declared.append((
            window.start_s + shift,
            window.end_s + shift,
        ))
    declared_intervals = mapped_declared

    reference_total = reference.duration_s
    archive_total = archive.duration_s
    declared_covered = _covered_seconds(declared_intervals, reference_total)
    confirmed_covered = _covered_seconds(both_intervals, reference_total)
    reference_window_covered = _covered_seconds(
        reference_intervals, reference_total
    )
    archive_window_covered = _covered_seconds(archive_intervals, archive_total)

    ref_not_asr = _gaps(reference_total, declared_intervals, min_gap_s)
    ref_not_archive = _span_list(reference_only, reference_total, min_gap_s)
    arc_not_asr = _gaps(archive_total, archive_intervals, min_gap_s)
    arc_not_reference = _span_list(archive_only, archive_total, min_gap_s)

    def _total(spans: list[dict[str, Any]]) -> float:
        return float(sum(float(item["duration_s"] or 0.0) for item in spans))

    offset_median = _median(full_offsets)
    offset_spread = (
        max(full_offsets) - min(full_offsets) if full_offsets else None
    )
    window_count = len(trace.windows)
    reference_found_count = len(reference_intervals)
    archive_found_count = archive_full_count + archive_partial_count
    archive_missing_count = window_count - archive_found_count

    findings: list[str] = []
    if trace.errors:
        findings.append(
            "trace integrity failed; alignment results are not trustworthy"
        )
    if use_global and global_shift is not None:
        findings.append(
            f"archive timeline shift {global_shift:+.3f} s supported by "
            f"{shift_info['support']} of {len(shift_entries)} reference-localized "
            "window(s)"
        )
    elif archive_found_count:
        findings.append(
            "no consistent archive shift; archive matches use independent "
            "high-confidence alignment"
        )
    elif window_count:
        findings.append("no ASR window was confirmed in the archive")
    if reference_found_count < window_count:
        findings.append(
            f"{window_count - reference_found_count} ASR window(s) were not "
            "localized in the public reference"
        )
    if archive_missing_count:
        findings.append(
            f"{archive_missing_count} ASR window(s) were not found in the archive"
        )
    if archive_partial_count:
        findings.append(
            f"{archive_partial_count} ASR window(s) are only partially present "
            "in the archive"
        )
    if ref_not_archive:
        findings.append(
            f"{len(ref_not_archive)} reference span(s), {_total(ref_not_archive)} s, "
            "are confirmed in ASR input but absent from the archive"
        )
    if arc_not_reference:
        findings.append(
            f"{len(arc_not_reference)} archive span(s), {_total(arc_not_reference)} s, "
            "matched ASR input but not the public reference"
        )
    if offset_spread is not None and offset_spread > 0.5:
        findings.append(
            "archive-minus-reference offset is not a stable shift "
            f"(spread {offset_spread:.3f} s)"
        )
    if archive_total + 0.25 < reference_total:
        findings.append(
            f"archive is {reference_total - archive_total:.3f} s shorter than "
            "the reference"
        )

    return {
        "tool": "asr-pcm-compare",
        "version": TOOL_VERSION,
        "generated_unix_ms": int(time.time() * 1000),
        "disclaimer": DISCLAIMER,
        "config": {
            "sample_rate": TARGET_RATE,
            "frame_ms": frame_ms,
            "coarse_factor": coarse_factor,
            "min_correlation": min_correlation,
            "min_overlap_seconds": min_overlap_s,
            "min_gap_seconds": min_gap_s,
        },
        "trace": trace_report(trace),
        "inputs": {
            "reference": {
                "path": reference.path,
                "duration_s": _json_round(reference.duration_s, 6),
                "source": reference.source,
                "native_sample_rate": reference.native_sample_rate,
                "native_channels": reference.native_channels,
                "native_codec": reference.native_codec,
                "warnings": reference.warnings,
            },
            "archive": {
                "path": archive.path,
                "duration_s": _json_round(archive.duration_s, 6),
                "source": archive.source,
                "native_sample_rate": archive.native_sample_rate,
                "native_channels": archive.native_channels,
                "native_codec": archive.native_codec,
                "warnings": archive.warnings,
            },
        },
        "summary": {
            "windows": window_count,
            "reference_found": reference_found_count,
            "archive_found": archive_found_count,
            "archive_full": archive_full_count,
            "archive_partial": archive_partial_count,
            "archive_missing": archive_missing_count,
            "both_found": both_count,
            "reference_only": len(missing_from_archive),
            "archive_only": len(missing_from_reference),
            "unlocalized": len(unlocalized),
            "archive_mode": (
                "global_shift" if use_global
                else ("independent" if archive_found_count else "none")
            ),
            "global_shift_s": _json_round(global_shift, 4),
            "global_support": int(shift_info["support"]),
            "global_mean_score": _json_round(shift_info["mean_score"], 4),
            "global_top_score": _json_round(shift_info["top_score"], 4),
            "reference_drift_median_s": _json_round(median_drift, 4),
            "reference_drift_spread_s": _json_round(drift_spread, 4),
            "archive_minus_reference_median_s": _json_round(offset_median, 4),
            "archive_minus_reference_spread_s": _json_round(offset_spread, 4),
        },
        "coverage": {
            "reference": {
                "duration_s": _json_round(reference_total, 4),
                "declared_window_coverage_s": _json_round(declared_covered, 4),
                "declared_window_coverage_ratio": _json_round(
                    declared_covered / reference_total, 4
                ) if reference_total else None,
                "window_coverage_s": _json_round(reference_window_covered, 4),
                "window_coverage_ratio": _json_round(
                    reference_window_covered / reference_total, 4
                ) if reference_total else None,
                "confirmed_in_archive_s": _json_round(confirmed_covered, 4),
                "confirmed_in_archive_ratio": _json_round(
                    confirmed_covered / reference_total, 4
                ) if reference_total else None,
                "spans_not_in_asr": ref_not_asr,
                "spans_not_in_archive": ref_not_archive,
            },
            "archive": {
                "duration_s": _json_round(archive_total, 4),
                "window_coverage_s": _json_round(archive_window_covered, 4),
                "window_coverage_ratio": _json_round(
                    archive_window_covered / archive_total, 4
                ) if archive_total else None,
                "spans_not_in_asr": arc_not_asr,
                "spans_not_in_reference": arc_not_reference,
            },
        },
        "windows": window_reports,
        "missing": {
            "reference_spans_not_in_archive": ref_not_archive,
            "reference_spans_not_in_asr": ref_not_asr,
            "archive_spans_not_in_reference": arc_not_reference,
            "archive_spans_not_in_asr": arc_not_asr,
            "asr_windows_not_in_archive": missing_from_archive,
            "asr_windows_partially_in_archive": partial_in_archive,
            "asr_windows_not_in_reference": missing_from_reference,
            "unlocalized_windows": unlocalized,
        },
        "findings": findings,
    }


# ---------------------------------------------------------------------------
# Text output
# ---------------------------------------------------------------------------


def _format_span_list(spans: list[dict[str, Any]], limit: int = 5) -> str:
    if not spans:
        return "none"
    parts = [
        f"{item['start_s']:.3f}-{item['end_s']:.3f}s"
        for item in spans[:limit]
    ]
    if len(spans) > limit:
        parts.append(f"+{len(spans) - limit} more")
    return ", ".join(parts)


def print_trace_summary(trace: TraceData) -> None:
    status = "FAIL" if trace.errors else (
        "METADATA-ONLY" if trace.metadata_only else "PASS"
    )
    print(f"trace: {status}")
    print(f"  run: {trace.run_dir}")
    tracks = {}
    for window in trace.windows:
        tracks[window.track] = tracks.get(window.track, 0) + 1
    track_text = ", ".join(f"{key}={value}" for key, value in sorted(tracks.items()))
    print(
        f"  windows: {len(trace.windows)}"
        + (f" ({track_text})" if track_text else "")
        + f", hashes checked: {trace.hash_checked}"
        + f", mismatches: {trace.hash_mismatches}"
        + f", errors: {len(trace.errors)}, warnings: {len(trace.warnings)}"
    )
    if trace.pcm_bytes is not None:
        print(
            f"  pcm: {len(trace.pcm_bytes)} bytes, "
            f"{len(trace.pcm_bytes) // 4} samples, "
            f"{len(trace.pcm_bytes) / (TARGET_RATE * 4):.3f} s"
        )
    for issue in trace.errors[:5]:
        print(f"  ERROR {issue['code']}: {issue['detail']}")
    for issue in trace.warnings[:5]:
        print(f"  WARN  {issue['code']}: {issue['detail']}")
    if len(trace.errors) > 5:
        print(f"  ... {len(trace.errors) - 5} more error(s)")
    if len(trace.warnings) > 5:
        print(f"  ... {len(trace.warnings) - 5} more warning(s)")


def print_compare_summary(report: dict[str, Any]) -> None:
    trace = report["trace"]
    print(
        f"reference: {report['inputs']['reference']['duration_s']} s; "
        f"archive: {report['inputs']['archive']['duration_s']} s"
    )
    summary = report["summary"]
    print(
        f"windows: {summary['windows']}; matched reference "
        f"{summary['reference_found']}; archive full {summary['archive_full']}, "
        f"partial {summary['archive_partial']}, missing {summary['archive_missing']}"
    )
    if summary["archive_mode"] == "global_shift":
        print(
            "archive mode: global shift "
            f"{summary['global_shift_s']:+.3f} s "
            f"(support {summary['global_support']}, "
            f"mean {summary['global_mean_score']})"
        )
    else:
        print(f"archive mode: {summary['archive_mode']}")
    if summary["archive_minus_reference_median_s"] is not None:
        print(
            "archive-minus-reference offset (full matches): "
            f"median {summary['archive_minus_reference_median_s']:+.3f} s, "
            f"spread {summary['archive_minus_reference_spread_s']:.3f} s"
        )
    if summary["reference_drift_median_s"] is not None:
        print(
            "reference vs declared start: "
            f"median {summary['reference_drift_median_s']:+.3f} s, "
            f"spread {summary['reference_drift_spread_s']:.3f} s"
        )
    reference = report["coverage"]["reference"]
    archive = report["coverage"]["archive"]
    print(
        "reference coverage: "
        f"windows {reference['declared_window_coverage_s']} s "
        f"({reference['declared_window_coverage_ratio']}), "
        f"confirmed in archive {reference['confirmed_in_archive_s']} s"
    )
    print(
        "reference spans not in archive: "
        f"{len(reference['spans_not_in_archive'])} "
        f"({_format_span_list(reference['spans_not_in_archive'])})"
    )
    print(
        "reference spans not in ASR: "
        f"{len(reference['spans_not_in_asr'])} "
        f"({_format_span_list(reference['spans_not_in_asr'])})"
    )
    print(
        "archive spans not in ASR: "
        f"{len(archive['spans_not_in_asr'])} "
        f"({_format_span_list(archive['spans_not_in_asr'])})"
    )
    print(
        "archive spans not in reference: "
        f"{len(archive['spans_not_in_reference'])} "
        f"({_format_span_list(archive['spans_not_in_reference'])})"
    )
    for finding in report["findings"]:
        print(f"finding: {finding}")
    if trace["errors"]:
        print(f"trace errors: {len(trace['errors'])} (see JSON report)")
    print("note: diagnostic only; this does not attribute a dropped span to a component")


# ---------------------------------------------------------------------------
# Self-test
# ---------------------------------------------------------------------------


def _selftest_signal(seconds: float, seed: int, rate: int = TARGET_RATE) -> array.array:
    """Deterministic speech-like tone bursts; never uses real user audio."""
    rng = random.Random(seed)
    samples = array.array("f")
    block = int(0.25 * rate)
    total = int(seconds * rate)
    frequency = 220.0
    while len(samples) < total:
        if len(samples) % block == 0:
            frequency = rng.choice([180.0, 240.0, 320.0, 440.0, 620.0])
            amplitude = rng.uniform(0.08, 0.35)
            phase = rng.random() * math.tau
        index = len(samples)
        envelope = 0.5 + 0.5 * math.sin(math.tau * 2.5 * index / rate + phase)
        value = amplitude * envelope * math.sin(math.tau * frequency * index / rate + phase)
        value += rng.uniform(-0.01, 0.01)
        samples.append(max(-1.0, min(1.0, value)))
    return samples


def _selftest_write_wav(path: Path, samples: Sequence[float], rate: int = TARGET_RATE) -> None:
    import wave

    with wave.open(str(path), "wb") as handle:
        handle.setnchannels(1)
        handle.setsampwidth(2)
        handle.setframerate(rate)
        frames = bytearray()
        for value in samples:
            integer = int(max(-1.0, min(1.0, float(value))) * 32767)
            frames.extend(struct.pack("<h", integer))
        handle.writeframes(bytes(frames))


def _selftest_write_trace(
    run_dir: Path,
    reference: Sequence[float],
    slices: Sequence[tuple[str, float, float]],
    *,
    pcm_enabled: bool = True,
) -> None:
    run_dir.mkdir(parents=True, exist_ok=True)
    header = {
        "v": TRACE_VERSION,
        "kind": "voxsten.live_asr_input_trace",
        "created_unix_ms": int(time.time() * 1000),
        "sample_rate": TARGET_RATE,
        "channels": 1,
        "sample_format": "f32le" if pcm_enabled else "none",
        "variant": "selftest",
        "provider": "CPU",
        "device": "cpu",
        "profile_id": "selftest-profile",
        "isolated_profile": True,
        "max_windows": 512,
        "max_pcm_samples": TARGET_RATE * 300,
    }
    (run_dir / "trace-header.json").write_text(
        json.dumps(header, indent=2), encoding="utf-8"
    )
    pcm = bytearray()
    lines: list[str] = []
    for seq, (track, start, end) in enumerate(slices, start=1):
        first = int(round(start * TARGET_RATE))
        last = int(round(end * TARGET_RATE))
        window = reference[first:last]
        raw = b"".join(struct.pack("<f", float(value)) for value in window)
        event = {
            "v": TRACE_VERSION,
            "event": "window",
            "seq": seq,
            "track": track,
            "session_id": "selftest-session",
            "start_s": start,
            "end_s": end,
            "samples": len(window),
            "duration_s": len(window) / TARGET_RATE,
            "rms": _levels(window)[0],
            "peak": _levels(window)[1],
        }
        if pcm_enabled:
            event["sha256"] = _sha256_bytes(raw)
            event["pcm_offset_bytes"] = len(pcm)
            event["pcm_samples"] = len(window)
            pcm.extend(raw)
        lines.append(json.dumps(event))
    (run_dir / "windows.jsonl").write_text(
        "\n".join(lines) + "\n", encoding="utf-8"
    )
    if pcm_enabled:
        (run_dir / "windows.f32").write_bytes(bytes(pcm))
    summary = {
        "v": TRACE_VERSION,
        "kind": "voxsten.live_asr_input_trace_summary",
        "variant": "selftest",
        "provider": "CPU",
        "device": "cpu",
        "profile_id": "selftest-profile",
        "windows": len(slices),
        "pcm_samples": len(pcm) // 4,
        "pcm_bytes": len(pcm),
        "stopped": None,
        "disabled": False,
    }
    (run_dir / "trace-summary.json").write_text(
        json.dumps(summary, indent=2), encoding="utf-8"
    )


def run_selftest() -> int:
    checks = 0

    def check(condition: bool, message: str) -> None:
        nonlocal checks
        if not condition:
            raise AssertionError(message)
        checks += 1

    with tempfile.TemporaryDirectory(prefix="asr-pcm-compare-selftest-") as raw_dir:
        root = Path(raw_dir)
        reference_samples = _selftest_signal(6.0, seed=7)
        # Archive = 1 s silence, then the same content at lower gain, then 0.5 s.
        archive_samples = array.array("f")
        archive_samples.extend([0.0] * TARGET_RATE)
        archive_samples.extend(value * 0.55 for value in reference_samples)
        archive_samples.extend([0.0] * (TARGET_RATE // 2))
        reference_path = root / "reference.wav"
        archive_path = root / "archive.wav"
        _selftest_write_wav(reference_path, reference_samples)
        _selftest_write_wav(archive_path, archive_samples)
        reference = decode_audio(reference_path)
        archive = decode_audio(archive_path)

        slices = [
            ("system", 0.5, 1.5),
            ("system", 2.0, 3.2),
            ("system", 4.2, 5.2),
        ]
        run_dir = root / "run-selftest"
        _selftest_write_trace(run_dir, reference_samples, slices)
        trace = load_trace(run_dir)
        check(not trace.errors, f"valid trace should pass: {trace.errors}")
        check(trace.hash_checked == 3, "all three hashes verified")
        check(trace.hash_mismatches == 0, "no hash mismatch")

        report = compare(trace, reference, archive)
        check(report["summary"]["reference_found"] == 3, "all windows found in reference")
        check(report["summary"]["archive_found"] == 3, "all windows found in archive")
        check(
            report["summary"]["archive_minus_reference_median_s"] is not None
            and abs(report["summary"]["archive_minus_reference_median_s"] - 1.0) < 0.08,
            "archive offset recovered",
        )
        check(
            not report["missing"]["reference_spans_not_in_archive"],
            "no reference span missing from the matching archive",
        )
        for window in report["windows"]:
            check(window["verdict"] == "matched", "each window verdict is matched")

        # An archive with unrelated audio must still expose the reference
        # spans that are present in ASR input but absent from the archive.
        rng = random.Random(99)
        other_samples = array.array(
            "f", (rng.uniform(-0.2, 0.2) for _ in range(6 * TARGET_RATE))
        )
        other_path = root / "other.wav"
        _selftest_write_wav(other_path, other_samples)
        other = decode_audio(other_path)
        other_report = compare(trace, reference, other)
        check(other_report["summary"]["archive_found"] == 0, "other audio matches nothing")
        missing_spans = other_report["missing"]["reference_spans_not_in_archive"]
        check(len(missing_spans) == 3, "three observable missing reference spans")
        check(
            abs(sum(item["duration_s"] for item in missing_spans) - 3.2) < 0.05,
            "missing span duration matches the windows",
        )
        check(
            len(other_report["missing"]["asr_windows_not_in_archive"]) == 3,
            "each unmatched window is listed",
        )

        # Tampering with one PCM byte must be caught by the per-window hash.
        pcm_path = run_dir / "windows.f32"
        tampered = bytearray(pcm_path.read_bytes())
        tampered[10] ^= 0x01
        pcm_path.write_bytes(bytes(tampered))
        broken = load_trace(run_dir)
        check(
            any(issue["code"] == "pcm_hash_mismatch" for issue in broken.errors),
            "tampered PCM hash is detected",
        )

        # Metadata-only traces validate but have no PCM to compare.
        metadata_dir = root / "run-metadata"
        _selftest_write_trace(metadata_dir, reference_samples, slices, pcm_enabled=False)
        metadata = load_trace(metadata_dir)
        check(not metadata.errors, "metadata-only trace is structurally valid")
        check(metadata.metadata_only, "metadata-only trace is marked as such")

    print(f"selftest: {checks} checks passed (synthetic audio, no user data)")
    return 0


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _trace_args(parser: argparse.ArgumentParser) -> None:
    parser.add_argument(
        "--trace-dir", required=True,
        help="trace run directory, or a trace root containing run-* directories",
    )
    parser.add_argument("--run", help="specific run-* directory name")
    parser.add_argument(
        "--latest", action="store_true",
        help="with multiple run-* directories, choose the newest by mtime",
    )


def _common_compare_args(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--min-correlation", type=float, default=DEFAULT_MIN_CORRELATION,
                        help="minimum normalized envelope correlation for a match")
    parser.add_argument("--min-overlap-seconds", type=float,
                        default=DEFAULT_MIN_OVERLAP_SECONDS,
                        help="minimum compared overlap for a match")
    parser.add_argument("--min-gap-seconds", type=float, default=DEFAULT_MIN_GAP_SECONDS,
                        help="ignore reported gaps shorter than this")
    parser.add_argument("--frame-ms", type=float, default=DEFAULT_FRAME_MS,
                        help="RMS envelope frame/hop in milliseconds")
    parser.add_argument("--coarse-factor", type=int, default=DEFAULT_COARSE_FACTOR,
                        help="envelope decimation for the coarse alignment pass")
    parser.add_argument("--output", help="write the full JSON report here")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Offline archive-to-ASR PCM comparator"
    )
    commands = parser.add_subparsers(dest="command", required=True)

    compare_parser = commands.add_parser(
        "compare", help="validate a trace and align its windows to reference/archive audio"
    )
    compare_parser.add_argument("--reference", required=True, help="public reference WAV")
    compare_parser.add_argument("--archive", required=True, help="archive WAV")
    _trace_args(compare_parser)
    _common_compare_args(compare_parser)

    inspect_parser = commands.add_parser(
        "inspect", help="validate trace hashes, spans and lengths without audio"
    )
    _trace_args(inspect_parser)
    inspect_parser.add_argument("--output", help="write the validation JSON here")

    commands.add_parser("selftest", help="run synthetic in-memory checks")

    args = parser.parse_args(argv)

    if args.command == "selftest":
        try:
            return run_selftest()
        except AssertionError as error:
            print(f"selftest failed: {error}", file=sys.stderr)
            return 1

    if args.output:
        # Reports are evidence: never silently replace an earlier run.
        output_path = Path(args.output).expanduser()
        if output_path.exists():
            print(
                f"error: {output_path} already exists; --output requires a fresh file",
                file=sys.stderr,
            )
            return 2

    if args.command == "compare":
        if args.min_correlation < -1.0 or args.min_correlation > 1.0:
            print("--min-correlation must be between -1 and 1", file=sys.stderr)
            return 2
        if args.min_overlap_seconds <= 0 or args.min_gap_seconds < 0:
            print("overlap must be positive and gap must be non-negative", file=sys.stderr)
            return 2
        if args.frame_ms <= 0 or args.frame_ms > 200:
            print("--frame-ms must be in (0, 200]", file=sys.stderr)
            return 2
        if args.coarse_factor < 1 or args.coarse_factor > 16:
            print("--coarse-factor must be in [1, 16]", file=sys.stderr)
            return 2

    try:
        trace = load_trace(args.trace_dir, args.run, args.latest)
    except InputError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2

    if args.command == "inspect":
        report = {
            "tool": "asr-pcm-compare",
            "version": TOOL_VERSION,
            "generated_unix_ms": int(time.time() * 1000),
            "disclaimer": DISCLAIMER,
            "trace": trace_report(trace),
        }
        print_trace_summary(trace)
        if args.output:
            try:
                _write_json(Path(args.output), report)
            except OSError as error:
                print(f"error: cannot write {args.output}: {error}", file=sys.stderr)
                return 2
            print(f"report: {Path(args.output).expanduser()}")
        return 1 if trace.errors else 0

    try:
        reference = decode_audio(args.reference)
        archive = decode_audio(args.archive)
    except InputError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    # Keep the source path for the report without changing the Audio dataclass
    # contract used by the self-test.
    reference.path = str(Path(args.reference).expanduser())  # type: ignore[attr-defined]
    archive.path = str(Path(args.archive).expanduser())  # type: ignore[attr-defined]

    if trace.errors:
        report = {
            "tool": "asr-pcm-compare",
            "version": TOOL_VERSION,
            "generated_unix_ms": int(time.time() * 1000),
            "disclaimer": DISCLAIMER,
            "config": {
                "sample_rate": TARGET_RATE,
                "frame_ms": args.frame_ms,
                "coarse_factor": args.coarse_factor,
                "min_correlation": args.min_correlation,
                "min_overlap_seconds": args.min_overlap_seconds,
                "min_gap_seconds": args.min_gap_seconds,
            },
            "trace": trace_report(trace),
            "inputs": {
                "reference": {"path": str(Path(args.reference).expanduser())},
                "archive": {"path": str(Path(args.archive).expanduser())},
            },
            "summary": {},
            "coverage": {},
            "windows": [],
            "missing": {},
            "findings": [
                "trace integrity failed; alignment was not attempted"
            ],
        }
        print_trace_summary(trace)
        if args.output:
            try:
                _write_json(Path(args.output), report)
            except OSError as error:
                print(f"error: cannot write {args.output}: {error}", file=sys.stderr)
                return 2
            print(f"report: {Path(args.output).expanduser()}")
        print("alignment skipped: fix the trace errors first", file=sys.stderr)
        return 1

    if not trace.has_pcm:
        print(
            "error: this trace has no PCM; rerun the capture with "
            "VOXSTEN_ASR_INPUT_TRACE_PCM=1 to compare audio",
            file=sys.stderr,
        )
        return 2

    report = compare(
        trace, reference, archive,
        min_correlation=args.min_correlation,
        min_overlap_s=args.min_overlap_seconds,
        min_gap_s=args.min_gap_seconds,
        frame_ms=args.frame_ms,
        coarse_factor=args.coarse_factor,
    )
    print_trace_summary(trace)
    print_compare_summary(report)
    if args.output:
        try:
            _write_json(Path(args.output), report)
        except OSError as error:
            print(f"error: cannot write {args.output}: {error}", file=sys.stderr)
            return 2
        print(f"report: {Path(args.output).expanduser()}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
