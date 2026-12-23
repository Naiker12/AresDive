# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Isolated local voice worker. Only install mode is allowed to fetch files."""
import hashlib
import io
import json
import os
from pathlib import Path
import sys

REQUIRED_FILES = ("model.bin", "config.json", "tokenizer.json")
MANIFEST_NAME = "checksums.sha256"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def write_manifest(model_dir: Path) -> None:
    manifest = {name: sha256_file(model_dir / name) for name in REQUIRED_FILES}
    (model_dir / MANIFEST_NAME).write_text(json.dumps(manifest, indent=2), encoding="utf-8")


def verify_manifest(model_dir: Path) -> None:
    manifest_path = model_dir / MANIFEST_NAME
    if not manifest_path.is_file():
        raise FileNotFoundError("Missing model checksum manifest")
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    for name in REQUIRED_FILES:
        expected = manifest.get(name)
        if not isinstance(expected, str) or len(expected) != 64:
            raise ValueError(f"Invalid checksum entry for {name}")
        actual = sha256_file(model_dir / name)
        if actual != expected:
            raise ValueError(f"Checksum mismatch for {name}")


def run():
    mode, folder, name = sys.argv[1:]
    if mode not in ("install", "transcribe") or name not in ("tiny", "base", "small", "medium"):
        raise ValueError("Invalid Whisper request")
    path = Path(folder) / name
    if mode == "transcribe":
        os.environ["HF_HUB_OFFLINE"] = "1"
        os.environ["TRANSFORMERS_OFFLINE"] = "1"
        if not (path / ".ready").is_file():
            raise FileNotFoundError("Model not installed")
        verify_manifest(path)
    from faster_whisper import WhisperModel
    if mode == "install":
        import threading
        import time
        from faster_whisper.utils import download_model
        approx_total = {
            "tiny": 78_000_000,
            "base": 148_000_000,
            "small": 490_000_000,
            "medium": 1_550_000_000,
        }.get(name, 150_000_000)
        stop_poll = threading.Event()

        def poll_size():
            while not stop_poll.is_set():
                done = 0
                if path.is_dir():
                    for p in path.rglob("*"):
                        try:
                            if p.is_file():
                                done += p.stat().st_size
                        except OSError:
                            pass
                pct = min(98, int((done * 100) / approx_total)) if approx_total else None
                print(
                    json.dumps({
                        "stage": "Descargando modelo…",
                        "done": done,
                        "total": approx_total,
                        "percent": pct,
                    }),
                    flush=True,
                )
                stop_poll.wait(0.45)

        t = threading.Thread(target=poll_size, daemon=True)
        t.start()
        try:
            download_model(name, output_dir=str(path))
        finally:
            stop_poll.set()
            t.join(timeout=1.5)
        print(json.dumps({"stage": "Verificando integridad…", "percent": 98}), flush=True)
    # Require the local tokenizer too, so no pretrained fallback is necessary.
    for filename in REQUIRED_FILES:
        if not (path / filename).is_file():
            raise FileNotFoundError(filename)
    use_hw = os.environ.get("ARESDIVE_WHISPER_HW", "0") == "1"
    device, compute_type = "cpu", "int8"
    if use_hw:
        try:
            import ctranslate2
            if ctranslate2.get_cuda_device_count() > 0:
                device, compute_type = "cuda", "float16"
        except Exception:
            device, compute_type = "cpu", "int8"
    try:
        model = WhisperModel(str(path), device=device, compute_type=compute_type,
                             local_files_only=True, cpu_threads=min(4, os.cpu_count() or 1))
    except Exception:
        if device != "cpu":
            model = WhisperModel(str(path), device="cpu", compute_type="int8",
                                 local_files_only=True, cpu_threads=min(4, os.cpu_count() or 1))
        else:
            raise
    if mode == "install":
        write_manifest(path)
        (path / ".ready").touch()
        return
    raw = bytearray(sys.stdin.buffer.read())
    try:
        recording = io.BytesIO(raw)
        language = os.environ.get("ARESDIVE_SPEECH_LANGUAGE", "es")
        if language not in ("es", "en", "auto"):
            raise ValueError("Invalid language")
        segments, _ = model.transcribe(recording, language=None if language == "auto" else language, beam_size=3,
                                       vad_filter=True, condition_on_previous_text=False)
        text = " ".join(segment.text.strip() for segment in segments).strip()
        if os.environ.get("ARESDIVE_AUTO_PUNCTUATION", "1") == "0" and text:
            import re
            text = re.sub(r'[.,;:!?¡¿"\'()\[\]{}…]+', " ", text)
            text = re.sub(r"\s+", " ", text).strip()
        sys.stdout.buffer.write(text.encode("utf-8"))
    finally:
        for i in range(len(raw)):
            raw[i] = 0


if __name__ == "__main__":
    run()
