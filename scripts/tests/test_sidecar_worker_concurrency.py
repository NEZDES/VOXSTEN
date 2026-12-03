#!/usr/bin/env python3
"""Lifecycle/concurrency regression harness for the embedded onnx-asr sidecar.

The worker Python source is extracted from ``src-tauri/src/sidecar_asr.rs`` and
executed against fake ``onnx_asr``/``onnxruntime`` modules. This exercises the
real HTTP server, locking, unload/shutdown and kill-on-cancel behaviour.

SYNTHETIC EVIDENCE: no real ASR model is loaded, so these tests prove the
sidecar lifecycle contract (health responsiveness, serialized inference, safe
unload/shutdown, cancel-by-kill) -- not transcription quality or GPU behaviour.
"""

import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
RUST_SOURCE = ROOT / "src-tauri" / "src" / "sidecar_asr.rs"
TOKEN = "test-token"

FAKE_ONNXRUNTIME = """\
def get_available_providers():
    return ["CPUExecutionProvider"]
"""

FAKE_ONNX_ASR = """\
import os
import time

_LOG = os.environ["FAKE_ASR_LOG"]
_SLEEP = float(os.environ.get("FAKE_ASR_SLEEP", "1.0"))
_LOAD_SLEEP = float(os.environ.get("FAKE_ASR_LOAD_SLEEP", "0"))


def _log(event):
    with open(_LOG, "a") as fh:
        fh.write("%s %.6f\\n" % (event, time.time()))


class Model:
    def recognize(self, path):
        _log("enter")
        try:
            time.sleep(_SLEEP)
            return {"text": "hello world"}
        finally:
            _log("exit")


def load_model(name, **kwargs):
    _log("load")
    time.sleep(_LOAD_SLEEP)
    return Model()
"""


def extract_worker_source() -> str:
    # SIDECAR_WORKER_SOURCE lets the harness run against another revision of the
    # Rust file (e.g. `git show <rev>:src-tauri/src/sidecar_asr.rs`).
    override = os.environ.get("SIDECAR_WORKER_SOURCE")
    path = pathlib.Path(override) if override else RUST_SOURCE
    source = path.read_text(encoding="utf-8")
    match = re.search(r'const WORKER_PY: &str = r#"(.*?)"#;', source, re.S)
    if not match:
        raise AssertionError(f"WORKER_PY not found in {path}")
    return match.group(1)


def max_concurrency(log_path: pathlib.Path) -> int:
    events = []
    for line in log_path.read_text().splitlines():
        name, stamp = line.split()
        if name not in ("enter", "exit"):
            continue
        events.append((float(stamp), 1 if name == "enter" else -1))
    events.sort(key=lambda item: (item[0], -item[1]))
    current = peak = 0
    for _, delta in events:
        current += delta
        peak = max(peak, current)
    return peak


class SidecarWorker:
    """Runs the extracted worker with fake ASR modules."""

    def __init__(self, inference_sleep: float = 0.0, load_sleep: float = 0.0):
        self.root = pathlib.Path(tempfile.mkdtemp(prefix="sidecar-worker-"))
        self.log = self.root / "asr.log"
        self.log.write_text("")
        (self.root / "onnxruntime.py").write_text(FAKE_ONNXRUNTIME)
        (self.root / "onnx_asr.py").write_text(FAKE_ONNX_ASR)
        self.script = self.root / "sidecar_worker.py"
        self.script.write_text(extract_worker_source())
        self.env = dict(os.environ)
        self.env["PYTHONPATH"] = str(self.root)
        self.env["FAKE_ASR_LOG"] = str(self.log)
        self.env["FAKE_ASR_SLEEP"] = str(inference_sleep)
        self.env["FAKE_ASR_LOAD_SLEEP"] = str(load_sleep)
        self.proc = None
        self.base = None

    def __enter__(self):
        self.proc = subprocess.Popen(
            [sys.executable, str(self.script), "--port", "0", "--token", TOKEN],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env=self.env,
        )
        ready = {}
        reader = threading.Thread(target=self._read_ready, args=(ready,), daemon=True)
        reader.start()
        reader.join(15)
        if "port" not in ready:
            stderr = self.proc.stderr.read() if self.proc.poll() is not None else ""
            self.stop()
            raise AssertionError(f"worker did not become ready: {ready} {stderr}")
        self.base = f"http://127.0.0.1:{ready['port']}"
        return self

    def _read_ready(self, out):
        proc = self.proc
        assert proc is not None and proc.stdout is not None
        for line in proc.stdout:
            line = line.strip()
            if line.startswith("READY "):
                out["port"] = int(line.split()[1])
                return

    def __exit__(self, *exc):
        self.stop()
        shutil.rmtree(self.root, ignore_errors=True)

    def stop(self):
        proc = self.proc
        if proc is None:
            return
        if proc.poll() is None:
            proc.kill()
            proc.wait(timeout=10)
        for stream in (proc.stdout, proc.stderr):
            if stream is not None:
                stream.close()

    def _request(self, method, path, body=None, timeout=10):
        data = None if body is None else json.dumps(body).encode()
        req = urllib.request.Request(
            self.base + path,
            data=data,
            method=method,
            headers={
                "Authorization": f"Bearer {TOKEN}",
                "Content-Type": "application/json",
            },
        )
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                return resp.status, json.loads(resp.read() or b"{}")
        except urllib.error.HTTPError as err:
            return err.code, json.loads(err.read() or b"{}")

    def health(self, timeout=5):
        return self._request("GET", "/health", timeout=timeout)

    def transcribe(self, timeout=30):
        return self._request(
            "POST",
            "/transcribe",
            {"model_name": "fake-model", "audio_path": "/tmp/fake.wav"},
            timeout=timeout,
        )

    def wait_busy(self, timeout=5.0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            status, body = self.health(timeout=2)
            if status == 200 and body.get("busy"):
                return body
            time.sleep(0.05)
        raise AssertionError("worker never reported busy=True")


class SidecarWorkerTests(unittest.TestCase):
    def test_health_answers_while_inference_runs(self):
        with SidecarWorker(inference_sleep=2.0) as worker:
            result = {}
            thread = threading.Thread(
                target=lambda: result.update(res=worker.transcribe(timeout=20)),
                daemon=True,
            )
            thread.start()
            worker.wait_busy()

            started = time.time()
            status, body = worker.health(timeout=2)
            elapsed = time.time() - started

            self.assertEqual(status, 200)
            self.assertTrue(body["ok"])
            self.assertTrue(body["busy"])
            self.assertLess(elapsed, 1.0, "health must not wait for inference")

            thread.join(20)
            self.assertEqual(result["res"][0], 200)
            self.assertEqual(result["res"][1]["text"], "hello world")

    def test_health_answers_during_cold_model_load(self):
        """A slow cold load must not make /health unanswerable (the 95s stall)."""
        with SidecarWorker(inference_sleep=0.0, load_sleep=2.0) as worker:
            result = {}
            thread = threading.Thread(
                target=lambda: result.update(res=worker.transcribe(timeout=20)),
                daemon=True,
            )
            thread.start()
            worker.wait_busy()

            started = time.time()
            status, body = worker.health(timeout=2)
            elapsed = time.time() - started

            self.assertEqual(status, 200)
            self.assertTrue(body["busy"])
            self.assertFalse(body["loaded"], "model is still loading")
            self.assertLess(elapsed, 1.0, "health must not wait for the model load")

            thread.join(20)
            self.assertEqual(result["res"][0], 200)

    def test_inference_is_serialized(self):
        with SidecarWorker(inference_sleep=0.6) as worker:
            results = []
            lock = threading.Lock()

            def run():
                res = worker.transcribe(timeout=30)
                with lock:
                    results.append(res)

            threads = [threading.Thread(target=run) for _ in range(2)]
            for thread in threads:
                thread.start()
            for thread in threads:
                thread.join(30)

            self.assertEqual(len(results), 2)
            self.assertTrue(all(status == 200 for status, _ in results))
            self.assertEqual(max_concurrency(worker.log), 1, "recognize must never overlap")

    def test_unload_while_busy_is_deferred_not_destructive(self):
        with SidecarWorker(inference_sleep=1.5) as worker:
            result = {}
            thread = threading.Thread(
                target=lambda: result.update(res=worker.transcribe(timeout=20)),
                daemon=True,
            )
            thread.start()
            worker.wait_busy()

            status, body = worker._request("POST", "/unload", {}, timeout=5)
            self.assertEqual(status, 200)
            self.assertFalse(body["unloaded"])
            self.assertTrue(body["deferred"])

            status, health = worker.health(timeout=2)
            self.assertEqual(status, 200)
            self.assertTrue(health["busy"], "model must stay loaded while busy")

            thread.join(20)
            self.assertEqual(result["res"][0], 200)
            self.assertEqual(result["res"][1]["text"], "hello world")

            _, health = worker.health(timeout=2)
            self.assertFalse(health["loaded"], "deferred unload must drop the model after inference")
            self.assertFalse(health["busy"])

    def test_unload_idle_clears_model(self):
        with SidecarWorker(inference_sleep=0.0) as worker:
            status, _ = worker.transcribe(timeout=10)
            self.assertEqual(status, 200)
            _, health = worker.health()
            self.assertTrue(health["loaded"])

            status, body = worker._request("POST", "/unload", {}, timeout=5)
            self.assertEqual(status, 200)
            self.assertTrue(body["unloaded"])

            _, health = worker.health()
            self.assertFalse(health["loaded"])
            self.assertIsNone(health["loaded_provider"])

    def test_shutdown_responds_then_exits(self):
        with SidecarWorker(inference_sleep=3.0) as worker:
            def run():
                try:
                    worker.transcribe(timeout=20)
                except Exception:  # noqa: BLE001 - shutdown may cut the response
                    pass

            thread = threading.Thread(target=run, daemon=True)
            thread.start()
            worker.wait_busy()

            started = time.time()
            status, body = worker._request("POST", "/shutdown", {}, timeout=5)
            elapsed = time.time() - started
            self.assertEqual(status, 200)
            self.assertTrue(body["shutting_down"])
            self.assertLess(elapsed, 1.5, "shutdown must answer before waiting for inference")

            worker.proc.wait(timeout=10)
            self.assertIsNotNone(worker.proc.returncode)

    def test_kill_during_inference_fails_fast(self):
        """Simulates the Rust cancel path: killing the worker ends the blocked
        HTTP request quickly instead of waiting for recognize() to finish."""
        with SidecarWorker(inference_sleep=30.0) as worker:
            outcome = {}

            def run():
                started = time.time()
                try:
                    worker.transcribe(timeout=30)
                except Exception as exc:  # noqa: BLE001 - any transport error is fine
                    outcome["error"] = exc
                outcome["elapsed"] = time.time() - started

            thread = threading.Thread(target=run, daemon=True)
            thread.start()
            worker.wait_busy()

            worker.proc.kill()
            thread.join(10)

            self.assertIn("error", outcome, "killed worker must not deliver a result")
            self.assertLess(outcome["elapsed"], 5.0, "blocked request must fail fast on kill")


if __name__ == "__main__":
    unittest.main(verbosity=2)
