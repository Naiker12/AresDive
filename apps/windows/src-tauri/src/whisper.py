"""Isolated local voice worker. Only install mode is allowed to fetch files."""
import io
import os
from pathlib import Path
import sys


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
    from faster_whisper import WhisperModel
    if mode == "install":
        from faster_whisper.utils import download_model
        download_model(name, output_dir=str(path))
    # Require the local tokenizer too, so no pretrained fallback is necessary.
    for filename in ("model.bin", "config.json", "tokenizer.json"):
        if not (path / filename).is_file():
            raise FileNotFoundError(filename)
    model = WhisperModel(str(path), device="cpu", compute_type="int8",
                         local_files_only=True, cpu_threads=min(4, os.cpu_count() or 1))
    if mode == "install":
        (path / ".ready").touch()
        return
    recording = io.BytesIO(sys.stdin.buffer.read())
    language = os.environ.get("ARESDIVE_SPEECH_LANGUAGE", "es")
    if language not in ("es", "en", "auto"):
        raise ValueError("Invalid language")
    segments, _ = model.transcribe(recording, language=None if language == "auto" else language, beam_size=3,
                                   vad_filter=True, condition_on_previous_text=False)
    text = " ".join(segment.text.strip() for segment in segments).strip()
    sys.stdout.buffer.write(text.encode("utf-8"))


if __name__ == "__main__":
    run()
