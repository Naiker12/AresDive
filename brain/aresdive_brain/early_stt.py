"""Early speculative speech-to-text during trailing silence (ported from Freefall `audio/early.py`).

Begins local transcription once the speaker has been quiet for `pause_ms`
before push-to-talk key release or VAD hangover finishes. If the user speaks
again (even softly above the room noise floor), the early transcript is
invalidated and discarded so soft trailing words ("... y ciérralo") are never
cut off.
"""
from __future__ import annotations

import array
import asyncio
import math
import time
from collections.abc import Awaitable, Callable
from dataclasses import dataclass, field

MODES = ("auto", "on", "off")
WINDOW_MS = 30
SILENCE_DBFS = -48.0


def rms_dbfs(pcm16: bytes) -> float:
    """RMS level in dBFS (-100..0) for mono PCM16LE audio."""
    even = pcm16[: (len(pcm16) // 2) * 2]
    if not even:
        return -100.0
    samples = array.array("h")
    samples.frombytes(even)
    mean_sq = sum(s * s for s in samples) / len(samples)
    if mean_sq <= 0.0:
        return -100.0
    rms = math.sqrt(mean_sq) / 32768.0
    return max(-100.0, 20.0 * math.log10(max(rms, 1e-5)))


def check_early_mode(value: str | None) -> str:
    mode = str(value or "auto").strip().lower()
    if mode not in MODES:
        raise ValueError(f"stt_early must be one of {', '.join(MODES)} (got {value!r})")
    return mode


def early_enabled(mode: str | None, *, is_local_stt: bool) -> bool:
    checked = check_early_mode(mode)
    if checked == "off":
        return False
    if checked == "on":
        return True
    return bool(is_local_stt)


@dataclass
class EarlyStats:
    started: int = 0
    used: int = 0
    discarded: int = 0
    wait_ms: float = 0.0


@dataclass
class EarlyTranscriber:
    """Watches PCM16LE audio chunks and starts transcription early on trailing quiet."""

    transcribe_fn: Callable[[bytes, int], Awaitable[str]]
    rate: int = 16_000
    pause_ms: int = 250
    margin_db: float = 12.0
    min_db: float = -45.0
    after_margin_db: float = 6.0
    after_min_db: float = SILENCE_DBFS + 3.0
    noise_db: float = -60.0
    stats: EarlyStats = field(default_factory=EarlyStats)
    _heard: bool = False
    _silent_samples: int = 0
    _snap_len: int | None = None
    _valid: bool = False
    _task: asyncio.Task[str] | None = None
    _rest: bytes = b""

    @property
    def _window_bytes(self) -> int:
        return max(2, int(self.rate * WINDOW_MS / 1000) * 2)

    def _level(self, window: bytes) -> str:
        db = rms_dbfs(window)
        if db > max(self.min_db, self.noise_db + self.margin_db):
            return "voice"
        sound = db > max(self.after_min_db, self.noise_db + self.after_margin_db)
        if not self._heard or not sound:
            self.noise_db = 0.95 * self.noise_db + 0.05 * db
        return "sound" if sound else "quiet"

    def feed(self, chunk: bytes, audio_so_far: bytes | bytearray | Callable[[], bytes]) -> None:
        data = self._rest + chunk
        step = self._window_bytes
        whole = len(data) - (len(data) % step)
        self._rest = data[whole:]
        for i in range(0, whole, step):
            level = self._level(data[i : i + step])
            if level == "quiet" or (level == "sound" and not self._heard):
                self._silent_samples += step // 2
                continue
            if level == "voice":
                self._heard = True
            self._silent_samples = 0
            if self._snap_len is not None and self._valid:
                self._valid = False
                self.stats.discarded += 1
        if (
            self._heard
            and self._silent_samples * 1000 >= self.pause_ms * self.rate
            and not self._valid
            and (self._task is None or self._task.done())
        ):
            pcm = audio_so_far() if callable(audio_so_far) else bytes(audio_so_far)
            self._start(pcm)

    def _start(self, pcm: bytes) -> None:
        try:
            loop = asyncio.get_running_loop()
        except RuntimeError:
            return
        self._snap_len = len(pcm)
        self._valid = True
        self.stats.started += 1
        self._task = loop.create_task(self.transcribe_fn(pcm, self.rate))

    async def take(self) -> str | None:
        task, valid = self._task, self._valid
        self._task, self._valid, self._snap_len = None, False, None
        if task is None:
            return None
        if not valid:
            task.cancel()
            await asyncio.gather(task, return_exceptions=True)
            return None
        t0 = time.perf_counter()
        try:
            text = await task
        except asyncio.CancelledError:
            raise
        except Exception:
            return None
        if not (text or "").strip():
            return None
        self.stats.used += 1
        self.stats.wait_ms = (time.perf_counter() - t0) * 1000.0
        return text

    def cancel(self) -> None:
        task = self._task
        if task is not None:
            if task.done():
                if not task.cancelled():
                    task.exception()
            else:
                task.cancel()
        self._task, self._valid, self._snap_len = None, False, None
