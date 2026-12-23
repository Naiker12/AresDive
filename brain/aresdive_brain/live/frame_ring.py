# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Thread-safe ring buffer of timestamped screen frames and perceptual change gate.

Adapted for Windows/AresDive from Freefall's `capture/ring.py` and `capture/gate.py`
using pure Python stdlib (zero Pillow requirement):
- `ChangeGate` drops identical frames while sending a heartbeat frame after
  `heartbeat_s` so live/planner models never operate on a stale view.
- `FrameRing` tracks monotonic sequence numbers and a `changes` counter (which
  never ties with coarse Windows clocks) and wakes async readers without polling.
"""
from __future__ import annotations

import asyncio
import base64
import threading
import time
from collections import deque
from dataclasses import dataclass, field
from typing import Any, Callable

SIG_LEN = 256
META_GRACE_S = 0.05


def signature_from_bytes(raw: bytes) -> bytes:
    """Deterministic 256-byte subsampled signature from raw image bytes."""
    if not raw:
        return bytes(SIG_LEN)
    n = len(raw)
    step = max(1, n // SIG_LEN)
    out = bytearray(SIG_LEN)
    for i in range(SIG_LEN):
        idx = min(n - 1, (i * n) // SIG_LEN if n >= SIG_LEN else i * step)
        out[i] = raw[idx]
    return bytes(out)


def diff_score(a: bytes | None, b: bytes) -> float:
    """Mean absolute byte difference between two 256-byte signatures (0..255)."""
    if a is None or len(a) != len(b) or not b:
        return 255.0
    total = sum(abs(x - y) for x, y in zip(a, b))
    return total / len(b)


@dataclass
class ScreenFrame:
    data_b64: str
    mime: str = "image/png"
    t: float = field(default_factory=time.monotonic)
    changed: bool = True
    seq: int = 0
    signature: bytes = field(default_factory=bytes)
    meta: dict[str, Any] = field(default_factory=dict)

    def __post_init__(self) -> None:
        if not self.signature:
            try:
                raw = base64.b64decode(self.data_b64, validate=False)
            except Exception:
                raw = self.data_b64.encode("ascii", "ignore")
            self.signature = signature_from_bytes(raw)

    @classmethod
    def from_data_url(
        cls,
        data_url: str,
        *,
        t: float | None = None,
        meta: dict[str, Any] | None = None,
    ) -> ScreenFrame:
        if not data_url.startswith("data:") or ";base64," not in data_url:
            raise ValueError("ScreenFrame requires a base64 data URL")
        header, b64 = data_url.split(";base64,", 1)
        mime = header.removeprefix("data:") or "image/png"
        if mime not in {"image/png", "image/jpeg", "image/webp"}:
            raise ValueError(f"Unsupported frame MIME type: {mime}")
        return cls(
            data_b64=b64,
            mime=mime,
            t=time.monotonic() if t is None else t,
            meta=dict(meta or {}),
        )

    def data_url(self) -> str:
        return f"data:{self.mime};base64,{self.data_b64}"


class ChangeGate:
    """Keep a frame when its signature differs by >= `threshold`, or when
    `heartbeat_s` has elapsed so the model never works from a stale view.
    """

    def __init__(self, threshold: float = 1.5, heartbeat_s: float = 2.0):
        self.threshold = threshold
        self.heartbeat_s = heartbeat_s
        self.last_sig: bytes | None = None
        self.last_kept_t: float | None = None

    def check(self, frame: ScreenFrame, t: float | None = None) -> tuple[bool, bool, float]:
        ts = frame.t if t is None else t
        score = diff_score(self.last_sig, frame.signature)
        changed = score >= self.threshold
        heartbeat = self.last_kept_t is None or (ts - self.last_kept_t) >= self.heartbeat_s
        keep = changed or heartbeat
        if keep:
            self.last_sig = frame.signature
            self.last_kept_t = ts
        frame.changed = changed
        return keep, changed, score


def shows_after(frame: ScreenFrame, t: float, client_t: float | None = None) -> bool:
    captured = frame.meta.get("captured")
    if client_t is not None and isinstance(captured, (int, float)) and not isinstance(captured, bool):
        return float(captured) > client_t
    return frame.t > t


class FrameRing:
    """Thread-safe bounded ring of recent frames with event-driven async waiting."""

    def __init__(self, size: int = 8):
        if size < 1:
            raise ValueError("FrameRing size must be >= 1")
        self._frames: deque[ScreenFrame] = deque(maxlen=size)
        self._lock = threading.Lock()
        self._waiters: set[tuple[asyncio.AbstractEventLoop, asyncio.Event]] = set()
        self._seq = 0
        self.last_changed_t: float | None = None
        self.changes = 0

    @property
    def seq(self) -> int:
        return self._seq

    def push(self, frame: ScreenFrame, *, seq: int | None = None) -> ScreenFrame:
        with self._lock:
            self._seq = self._seq + 1 if seq is None else seq
            frame.seq = self._seq
            self._frames.append(frame)
            if frame.changed:
                self.last_changed_t = frame.t
                self.changes += 1
            waiters = self._take_waiters()
        self._wake(waiters)
        return frame

    def notify(self) -> None:
        with self._lock:
            waiters = self._take_waiters()
        self._wake(waiters)

    def _take_waiters(self) -> set[tuple[asyncio.AbstractEventLoop, asyncio.Event]]:
        waiters, self._waiters = self._waiters, set()
        return waiters

    @staticmethod
    def _wake(waiters: set[tuple[asyncio.AbstractEventLoop, asyncio.Event]]) -> None:
        for loop, ready in waiters:
            try:
                loop.call_soon_threadsafe(ready.set)
            except RuntimeError:
                if not loop.is_closed():
                    raise

    def latest(self, n: int = 1) -> list[ScreenFrame]:
        with self._lock:
            return list(self._frames)[-n:] if n > 0 else []

    def newest(self) -> ScreenFrame | None:
        with self._lock:
            return self._frames[-1] if self._frames else None

    def changed_after(self, t: float) -> ScreenFrame | None:
        with self._lock:
            for f in self._frames:
                if f.changed and f.t > t:
                    return f
        return None

    async def wait_for(
        self,
        predicate: Callable[[ScreenFrame], bool],
        timeout: float,
        poll: float | None = None,
    ) -> ScreenFrame | None:
        loop = asyncio.get_running_loop()
        deadline = loop.time() + timeout
        while True:
            with self._lock:
                for f in self._frames:
                    if predicate(f):
                        return f
                remaining = deadline - loop.time()
                if remaining <= 0:
                    return None
                if poll is None:
                    ready = asyncio.Event()
                    self._waiters.add((loop, ready))
            if poll is not None:
                await asyncio.sleep(min(poll, remaining))
                continue
            try:
                async with asyncio.timeout_at(deadline):
                    await ready.wait()
            except TimeoutError:
                continue
            finally:
                with self._lock:
                    self._waiters.discard((loop, ready))

    async def wait_first(self, timeout: float = 5.0) -> ScreenFrame | None:
        return await self.wait_for(lambda _f: True, timeout)

    async def wait_change_after(
        self,
        t: float,
        timeout: float,
        client_t: float | None = None,
    ) -> ScreenFrame | None:
        loop = asyncio.get_running_loop()
        seen: dict[int, float] = {}
        timers: dict[int, asyncio.TimerHandle] = {}

        def wake(key: int) -> None:
            timers.pop(key, None)
            self.notify()

        def shows(f: ScreenFrame) -> bool:
            if not (f.changed and shows_after(f, t, client_t)):
                return False
            if client_t is None or "captured" in f.meta or f.meta.get("meta_received"):
                return True
            now = loop.time()
            end = seen.setdefault(id(f), now) + META_GRACE_S
            if now >= end:
                return True
            if id(f) not in timers:
                timers[id(f)] = loop.call_at(end, wake, id(f))
            return False

        try:
            return await self.wait_for(shows, timeout)
        finally:
            for h in timers.values():
                h.cancel()
