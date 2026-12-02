#!/usr/bin/env python3
"""Objective, offline scoring for consented Telemost manual acceptance.

Reads two timestamped transcript JSON files (a human reference and an ASR
hypothesis), scores corpus WER/CER with the same normalization as the desktop
app, measures per-speaker turn coverage from timestamps, and compares archive
audio duration with the duration of the audio actually supplied to ASR.

No network, no model inference, no cloud calls. The tool reads only files the
operator passes on the command line. It does not verify consent, does not know
which engine produced a transcript, and makes no claim that native or Telemost
capture was tested: the bundled fixture is entirely synthetic.

Usage:
    python3 scripts/acceptance_scoring.py score \
        --reference ref.json --hypothesis hyp.json \
        --archive-audio archive.wav --asr-input-audio asr.wav \
        --speaker-map map.json --output report.json
    python3 scripts/acceptance_scoring.py selftest

Exit codes: 0 report produced and no configured gate failed, 1 a gate failed,
2 invalid input or usage.
"""
from __future__ import annotations

import argparse
import json
import math
import shutil
import subprocess
import sys
from collections import defaultdict
from pathlib import Path
from typing import Any

TOOL_VERSION = 1
DISCLAIMER = (
    "Offline scoring of operator-supplied files only. Consent and engine provenance "
    "are not verified here; no claim about native or Telemost testing is made."
)
UNASSIGNED = "(unassigned)"
DEFAULT_TURN_GAP_SECONDS = 2.0
DEFAULT_OVERLAP_THRESHOLD = 0.5
DEFAULT_DURATION_TOLERANCE_SECONDS = 0.25
MAX_REFERENCE_TOKENS = 20_000


# --- Text normalization: mirrors src-tauri/src/asr_compare.rs -----------------

def normalized_words(text: str) -> list[str]:
    """Lowercase word tokens; punctuation and symbols separate words."""
    tokens: list[str] = []
    current: list[str] = []
    for char in text.lower():
        if char.isalnum():
            current.append(char)
        elif current:
            tokens.append("".join(current))
            current = []
    if current:
        tokens.append("".join(current))
    return tokens


def normalized_chars(text: str) -> list[str]:
    """Lowercase alphanumeric characters only (case and punctuation ignored)."""
    return [char for char in text.lower() if char.isalnum()]


def edit_distance(source: list[Any], target: list[Any]) -> int:
    """Levenshtein distance with rolling rows."""
    previous = list(range(len(target) + 1))
    for source_index, item in enumerate(source, start=1):
        current = [source_index] + [0] * len(target)
        for target_index, other in enumerate(target, start=1):
            current[target_index] = min(
                previous[target_index] + 1,
                current[target_index - 1] + 1,
                previous[target_index - 1] + (item != other),
            )
        previous = current
    return previous[-1]


def rate(reference: list[Any], hypothesis: list[Any]) -> dict[str, float | int]:
    """Distance / reference length; empty reference is 0.0 vs empty, else 1.0."""
    if len(reference) > MAX_REFERENCE_TOKENS:
        raise ValueError(f"reference exceeds {MAX_REFERENCE_TOKENS} tokens")
    distance = 0.0 if not reference and not hypothesis else (
        1.0 if not reference else edit_distance(reference, hypothesis) / len(reference)
    )
    return {
        "distance": edit_distance(reference, hypothesis) if reference else int(distance),
        "reference_units": len(reference),
        "hypothesis_units": len(hypothesis),
        "value": round(distance, 6),
    }


def word_error_rate(reference: str, hypothesis: str) -> dict[str, float | int]:
    return rate(normalized_words(reference), normalized_words(hypothesis))


def character_error_rate(reference: str, hypothesis: str) -> dict[str, float | int]:
    return rate(normalized_chars(reference), normalized_chars(hypothesis))


# --- Segment loading ---------------------------------------------------------

def _number(value: Any, name: str) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValueError(f"{name} must be a number")
    number = float(value)
    if not math.isfinite(number) or number < 0:
        raise ValueError(f"{name} must be finite and non-negative")
    return number


def load_segments(path: str | Path) -> list[dict[str, Any]]:
    """Accept a bare segment list or an object with 'segments'/'transcript'."""
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    if isinstance(data, dict):
        data = data.get("segments", data.get("transcript"))
    if not isinstance(data, list):
        raise ValueError("transcript JSON must be a list or contain a 'segments' list")
    segments: list[dict[str, Any]] = []
    for index, raw in enumerate(data):
        if not isinstance(raw, dict):
            raise ValueError(f"segment {index} must be an object")
        start = _number(raw.get("start_seconds", raw.get("start")), f"segment {index} start")
        end = _number(raw.get("end_seconds", raw.get("end")), f"segment {index} end")
        if end < start:
            raise ValueError(f"segment {index} ends before it starts")
        text = raw.get("text", "")
        if not isinstance(text, str):
            raise ValueError(f"segment {index} text must be a string")
        speaker = raw.get("speaker_id")
        if speaker is not None and not isinstance(speaker, str):
            raise ValueError(f"segment {index} speaker_id must be a string or null")
        segments.append({
            "index": raw.get("index", index),
            "start": start,
            "end": end,
            "text": text,
            "speaker": speaker.strip() if isinstance(speaker, str) else None,
        })
    return segments


def concatenated_text(segments: list[dict[str, Any]]) -> str:
    """Separate segments with a non-alphanumeric boundary before tokenizing."""
    ordered = sorted(segments, key=lambda s: (s["start"], s["end"], s["index"]))
    return "\n".join(segment["text"] for segment in ordered)


# --- Speaker turns -----------------------------------------------------------

def build_turns(segments: list[dict[str, Any]], gap_seconds: float) -> list[dict[str, Any]]:
    """Group same-speaker segments into turns; a speaker change always splits."""
    turns: list[dict[str, Any]] = []
    for segment in sorted(segments, key=lambda s: (s["start"], s["end"], s["index"])):
        speaker = segment["speaker"]
        if turns and turns[-1]["speaker"] == speaker and segment["start"] <= turns[-1]["end"] + gap_seconds:
            turns[-1]["end"] = max(turns[-1]["end"], segment["end"])
            turns[-1]["segments"] += 1
        else:
            turns.append({
                "speaker": speaker,
                "start": segment["start"],
                "end": segment["end"],
                "segments": 1,
            })
    return turns


def _speaker_key(speaker: str | None) -> str | None:
    return speaker.strip().casefold() if speaker else None


def apply_speaker_map(segments: list[dict[str, Any]], mapping: dict[str, str]) -> list[dict[str, Any]]:
    mapped = []
    for segment in segments:
        copy = dict(segment)
        if copy["speaker"] is not None:
            copy["speaker"] = mapping.get(copy["speaker"], copy["speaker"])
        mapped.append(copy)
    return mapped


def turn_coverage(
    reference: list[dict[str, Any]],
    hypothesis: list[dict[str, Any]],
    *,
    gap_seconds: float,
    overlap_threshold: float,
) -> dict[str, Any]:
    reference_turns = [t for t in build_turns(reference, gap_seconds) if t["speaker"]]
    hypothesis_turns = [t for t in build_turns(hypothesis, gap_seconds) if t["speaker"]]
    by_speaker: dict[str | None, list[int]] = defaultdict(list)
    for index, turn in enumerate(hypothesis_turns):
        by_speaker[_speaker_key(turn["speaker"])].append(index)
    claimed: set[int] = set()

    per_speaker: dict[str, dict[str, Any]] = {}
    labels: dict[str, str] = {}
    for turn in reference_turns:
        label = turn["speaker"]
        key = _speaker_key(label) or UNASSIGNED
        labels.setdefault(key, label)
        stats = per_speaker.setdefault(key, {
            "speaker": label,
            "reference_turns": 0,
            "covered_turns": 0,
            "reference_speech_seconds": 0.0,
            "covered_speech_seconds": 0.0,
        })
        stats["reference_turns"] += 1
        duration = max(turn["end"] - turn["start"], 0.0)
        stats["reference_speech_seconds"] += duration

        best: tuple[float, float, int] | None = None
        for index in by_speaker[_speaker_key(turn["speaker"])]:
            if index in claimed:
                continue
            other = hypothesis_turns[index]
            overlap = min(turn["end"], other["end"]) - max(turn["start"], other["start"])
            if overlap <= 0:
                continue
            fraction = overlap / duration if duration > 0 else 0.0
            if fraction >= overlap_threshold and (best is None or fraction > best[0]):
                best = (fraction, overlap, index)
        if best is not None:
            claimed.add(best[2])
            stats["covered_turns"] += 1
            stats["covered_speech_seconds"] += best[1]

    for stats in per_speaker.values():
        count = stats["reference_turns"]
        stats["coverage"] = round(stats["covered_turns"] / count, 6) if count else 0.0
        stats["reference_speech_seconds"] = round(stats["reference_speech_seconds"], 3)
        stats["covered_speech_seconds"] = round(stats["covered_speech_seconds"], 3)

    total_reference = sum(s["reference_turns"] for s in per_speaker.values())
    total_covered = sum(s["covered_turns"] for s in per_speaker.values())
    hypothesis_only = sorted({
        turn["speaker"] for turn in hypothesis_turns
        if _speaker_key(turn["speaker"]) not in {_speaker_key(t["speaker"]) for t in reference_turns}
    })
    return {
        "turn_gap_seconds": gap_seconds,
        "overlap_threshold": overlap_threshold,
        "speakers": [per_speaker[key] for key in sorted(per_speaker, key=lambda k: labels[k].casefold())],
        "overall": {
            "reference_turns": total_reference,
            "covered_turns": total_covered,
            "coverage": round(total_covered / total_reference, 6) if total_reference else 0.0,
        },
        "hypothesis_only_speakers": hypothesis_only,
    }


# --- Duration comparison -----------------------------------------------------

def probe_duration(audio_path: str | Path | None) -> float | None:
    if not audio_path:
        return None
    executable = shutil.which("ffprobe")
    if not executable:
        return None
    try:
        result = subprocess.run(
            [executable, "-v", "error", "-show_entries", "format=duration",
             "-of", "default=noprint_wrappers=1:nokey=1", str(audio_path)],
            capture_output=True, text=True, timeout=30, check=False,
        )
        if result.returncode != 0:
            return None
        seconds = float(result.stdout.strip())
    except (OSError, ValueError, subprocess.SubprocessError):
        return None
    return seconds if math.isfinite(seconds) and seconds >= 0 else None


def resolve_duration(declared: Any, audio_path: str | Path | None) -> dict[str, Any]:
    probed = probe_duration(audio_path)
    if probed is not None:
        seconds, source = probed, "ffprobe"
    elif declared is not None:
        seconds, source = _number(declared, "declared duration"), "declared"
    else:
        seconds, source = None, None
    return {"seconds": seconds, "source": source, "declared_seconds": declared}


# --- Report ------------------------------------------------------------------

def build_report(
    reference: list[dict[str, Any]],
    hypothesis: list[dict[str, Any]],
    *,
    speaker_map: dict[str, str] | None = None,
    turn_gap_seconds: float = DEFAULT_TURN_GAP_SECONDS,
    overlap_threshold: float = DEFAULT_OVERLAP_THRESHOLD,
    archive_declared: Any = None,
    asr_declared: Any = None,
    archive_audio: str | Path | None = None,
    asr_audio: str | Path | None = None,
    tolerance_seconds: float = DEFAULT_DURATION_TOLERANCE_SECONDS,
    require_duration: bool = False,
    max_wer: float | None = None,
    max_cer: float | None = None,
    min_turn_coverage: float | None = None,
) -> dict[str, Any]:
    warnings: list[str] = []
    if speaker_map:
        hypothesis = apply_speaker_map(hypothesis, speaker_map)
    if any(segment["speaker"] is None for segment in reference + hypothesis):
        warnings.append("segments without speaker_id are excluded from turn coverage")

    reference_text = concatenated_text(reference)
    hypothesis_text = concatenated_text(hypothesis)
    wer = word_error_rate(reference_text, hypothesis_text)
    cer = character_error_rate(reference_text, hypothesis_text)
    coverage = turn_coverage(
        reference, hypothesis,
        gap_seconds=turn_gap_seconds, overlap_threshold=overlap_threshold,
    )

    archive = resolve_duration(archive_declared, archive_audio)
    asr_input = resolve_duration(asr_declared, asr_audio)
    if archive["seconds"] is None or asr_input["seconds"] is None:
        duration_status = "fail" if require_duration else "unavailable"
        if duration_status == "unavailable":
            warnings.append("durations unavailable: pass audio files or declare both durations in JSON")
    else:
        delta = asr_input["seconds"] - archive["seconds"]
        for side, value in (("archive", archive), ("asr_input", asr_input)):
            if value["source"] == "ffprobe" and value["declared_seconds"] is not None:
                difference = abs(value["seconds"] - float(value["declared_seconds"]))
                if difference > tolerance_seconds:
                    warnings.append(f"{side} ffprobe duration disagrees with declared value by {difference:.3f}s")
        duration_status = "pass" if abs(delta) <= tolerance_seconds else "fail"
        archive["delta_seconds"] = round(delta, 3)
        archive["ratio"] = round(asr_input["seconds"] / archive["seconds"], 6) if archive["seconds"] else None

    def threshold_gate(value: float, limit: float | None, lower_is_better: bool) -> str:
        if limit is None:
            return "not_configured"
        return "pass" if (value >= limit if lower_is_better else value <= limit) else "fail"

    gates = {
        "duration": duration_status,
        "wer": threshold_gate(wer["value"], max_wer, False),
        "cer": threshold_gate(cer["value"], max_cer, False),
        "turn_coverage": threshold_gate(coverage["overall"]["coverage"], min_turn_coverage, True),
    }
    return {
        "tool": "acceptance-scoring",
        "version": TOOL_VERSION,
        "disclaimer": DISCLAIMER,
        "wer": wer,
        "cer": cer,
        "turn_coverage": coverage,
        "durations": {
            "archive": archive,
            "asr_input": asr_input,
            "tolerance_seconds": tolerance_seconds,
            "status": duration_status,
        },
        "gates": gates,
        "status": "fail" if "fail" in gates.values() else "pass",
        "warnings": warnings,
    }


# --- Self-test ---------------------------------------------------------------

def run_selftest() -> int:
    fixture_path = Path(__file__).resolve().parent / "tests" / "fixtures" / "acceptance-scoring.json"
    fixture = json.loads(fixture_path.read_text(encoding="utf-8"))
    reference = load_segments_from_data(fixture["reference"])
    hypothesis = load_segments_from_data(fixture["hypothesis"])
    checks = 0

    def check(condition: bool, message: str) -> None:
        nonlocal checks
        if not condition:
            raise AssertionError(message)
        checks += 1

    report = build_report(
        reference, hypothesis,
        speaker_map=fixture["speaker_map"],
        archive_declared=fixture["archive_duration_seconds"],
        asr_declared=fixture["asr_input_duration_seconds"],
        tolerance_seconds=fixture["tolerance_seconds"],
    )
    check(report["wer"]["distance"] == 3 and report["wer"]["reference_units"] == 6, "WER counts")
    check(report["wer"]["value"] == 0.5, "WER value")
    check(report["cer"]["distance"] == 14 and report["cer"]["reference_units"] == 34, "CER counts")
    check(report["cer"]["value"] == round(14 / 34, 6), "CER value")
    speakers = {item["speaker"]: item for item in report["turn_coverage"]["speakers"]}
    check(speakers["Анна"]["coverage"] == 1.0, "Анна turn covered")
    check(speakers["Борис"]["coverage"] == 1.0, "explicit speaker map applied")
    check(speakers["Виктор"]["coverage"] == 0.0, "missing turn stays uncovered")
    check(report["turn_coverage"]["overall"]["covered_turns"] == 2, "two of three turns covered")
    check(report["turn_coverage"]["overall"]["coverage"] == round(2 / 3, 6), "overall coverage")
    check(report["durations"]["archive"]["delta_seconds"] == 0.0, "equal durations")
    check(report["durations"]["status"] == "pass" and report["status"] == "pass", "passing gates")

    unmapped = build_report(
        reference, hypothesis,
        archive_declared=fixture["archive_duration_seconds"],
        asr_declared=fixture["asr_input_duration_seconds"],
    )
    check(unmapped["gates"]["wer"] == "not_configured", "unset gate is not a failure")
    check({s["speaker"]: s["coverage"] for s in unmapped["turn_coverage"]["speakers"]}["Борис"] == 0.0,
          "labels are never guessed")

    truncated = build_report(
        reference, hypothesis,
        speaker_map=fixture["speaker_map"],
        archive_declared=fixture["archive_duration_seconds"],
        asr_declared=7.5,
        tolerance_seconds=fixture["tolerance_seconds"],
    )
    check(truncated["durations"]["status"] == "fail" and truncated["status"] == "fail", "truncation detected")
    check(truncated["durations"]["archive"]["delta_seconds"] == -4.5, "truncation delta")

    missing = build_report(reference, hypothesis)
    check(missing["durations"]["status"] == "unavailable", "missing durations are reported, not invented")
    check(build_report(reference, hypothesis, require_duration=True)["gates"]["duration"] == "fail",
          "require_duration gate")

    check(normalized_words("Привет, мир! 42") == ["привет", "мир", "42"], "word normalization")
    check(normalized_chars("a-b!") == ["a", "b"], "character normalization")
    check(word_error_rate("", "")["value"] == 0.0, "empty vs empty")
    check(word_error_rate("", "лишнее")["value"] == 1.0, "empty reference convention")
    check(build_report(reference, hypothesis, max_wer=0.4)["gates"]["wer"] == "fail", "WER gate")

    print(f"selftest: {checks} checks passed (synthetic fixture, no real user data)")
    return 0


def load_segments_from_data(data: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Validate fixture segments with the same rules as load_segments."""
    segments: list[dict[str, Any]] = []
    for index, raw in enumerate(data):
        start = _number(raw["start_seconds"], f"segment {index} start")
        end = _number(raw["end_seconds"], f"segment {index} end")
        if end < start:
            raise ValueError(f"segment {index} ends before it starts")
        speaker = raw.get("speaker_id")
        segments.append({
            "index": raw.get("index", index), "start": start, "end": end,
            "text": raw.get("text", ""),
            "speaker": speaker.strip() if isinstance(speaker, str) else None,
        })
    return segments


# --- CLI ---------------------------------------------------------------------

def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Offline acceptance scoring for consented Telemost captures")
    commands = parser.add_subparsers(dest="command", required=True)
    score = commands.add_parser("score", help="score two transcript JSON files")
    score.add_argument("--reference", required=True, help="human reference transcript JSON")
    score.add_argument("--hypothesis", required=True, help="ASR transcript JSON")
    score.add_argument("--archive-audio", help="archive audio file probed with ffprobe")
    score.add_argument("--asr-input-audio", help="audio actually supplied to ASR, probed with ffprobe")
    score.add_argument("--speaker-map", help="JSON object mapping hypothesis speaker labels to reference labels")
    score.add_argument("--turn-gap-seconds", type=float, default=DEFAULT_TURN_GAP_SECONDS)
    score.add_argument("--overlap-threshold", type=float, default=DEFAULT_OVERLAP_THRESHOLD)
    score.add_argument("--duration-tolerance-seconds", type=float, default=DEFAULT_DURATION_TOLERANCE_SECONDS)
    score.add_argument("--require-duration", action="store_true", help="treat unavailable durations as failure")
    score.add_argument("--max-wer", type=float, help="fail if corpus WER exceeds this value")
    score.add_argument("--max-cer", type=float, help="fail if corpus CER exceeds this value")
    score.add_argument("--min-turn-coverage", type=float, help="fail if overall turn coverage is below this value")
    score.add_argument("--output", help="write JSON report to a file instead of stdout")
    commands.add_parser("selftest", help="run the synthetic fixture self-test")
    args = parser.parse_args(argv)

    try:
        if args.command == "selftest":
            return run_selftest()
        reference = load_segments(args.reference)
        hypothesis = load_segments(args.hypothesis)
        mapping = None
        if args.speaker_map:
            raw = json.loads(Path(args.speaker_map).read_text(encoding="utf-8"))
            if not isinstance(raw, dict) or not all(
                isinstance(k, str) and isinstance(v, str) for k, v in raw.items()
            ):
                raise ValueError("speaker map must be a JSON object of string to string")
            mapping = {k.strip(): v.strip() for k, v in raw.items()}
        report = build_report(
            reference, hypothesis,
            speaker_map=mapping,
            turn_gap_seconds=args.turn_gap_seconds,
            overlap_threshold=args.overlap_threshold,
            archive_audio=args.archive_audio,
            asr_audio=args.asr_input_audio,
            tolerance_seconds=args.duration_tolerance_seconds,
            require_duration=args.require_duration,
            max_wer=args.max_wer,
            max_cer=args.max_cer,
            min_turn_coverage=args.min_turn_coverage,
        )
    except (OSError, ValueError, json.JSONDecodeError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 2

    payload = json.dumps(report, ensure_ascii=False, indent=2) + "\n"
    if args.output:
        Path(args.output).write_text(payload, encoding="utf-8")
    else:
        sys.stdout.write(payload)
    return 0 if report["status"] == "pass" else 1


if __name__ == "__main__":
    sys.exit(main())
