# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Run each streamed planner line once (ported from Freefall `brain/stream_guard.py`).

Deduplicates repeated offset chunks, reassembles out-of-order chunks up to
`MAX_PENDING`, and stops a retried turn (`diverged`) if the model restarts
with lines that conflict with commands already dispatched.
"""
from __future__ import annotations

MAX_PENDING = 256


class Delta(str):
    """A streamed text delta annotated with its byte/char offset and attempt."""

    offset: int
    attempt: int

    def __new__(cls, text: str, offset: int = 0, attempt: int = 0) -> Delta:
        obj = super().__new__(cls, text)
        obj.offset = offset
        obj.attempt = attempt
        return obj


class StreamGuard:
    def __init__(self) -> None:
        self.text = ""
        self.attempt = 0
        self._got = ""
        self._pending: dict[int, str] = {}
        self.repeats = 0
        self.reordered = 0
        self.restarts = 0
        self.diverged: str | None = None

    @property
    def missing(self) -> int:
        return len(self._pending)

    def feed(self, chunk: str) -> str:
        if self.diverged is not None:
            return ""
        if not isinstance(chunk, Delta):
            self._got += chunk
            return self._emit()
        if chunk.attempt < self.attempt:
            self.repeats += 1
            return ""
        if chunk.attempt > self.attempt:
            self.attempt = chunk.attempt
            self.restarts += 1
            self._got = ""
            self._pending.clear()
        o, s = chunk.offset, str(chunk)
        if o < 0:
            return self._stop("chunk with negative offset")
        end = o + len(s)
        have = len(self._got)
        if end <= have:
            if self._got[o:end] != s:
                return self._stop("conflicting text at existing offset")
            self.repeats += 1
            return ""
        if o > have:
            if self._pending.get(o, s) != s:
                return self._stop("conflicting text in pending gap")
            if o in self._pending:
                self.repeats += 1
                return ""
            if len(self._pending) >= MAX_PENDING:
                return self._stop("too many chunks out of order")
            self._pending[o] = s
            self.reordered += 1
            return ""
        if self._got[o:] != s[: have - o]:
            return self._stop("conflicting overlap in chunk")
        self._got += s[have - o :]
        self._drain()
        return self._emit()

    def _drain(self) -> None:
        while self._pending:
            have = len(self._got)
            ready = [o for o in self._pending if o <= have]
            if not ready:
                return
            for o in sorted(ready):
                s = self._pending.pop(o)
                if o + len(s) <= len(self._got):
                    if self._got[o : o + len(s)] != s:
                        self._stop("conflicting drained chunk")
                        return
                    continue
                if self._got[o:] != s[: len(self._got) - o]:
                    self._stop("conflicting drained overlap")
                    return
                self._got += s[len(self._got) - o :]

    def _emit(self) -> str:
        if self.diverged is not None:
            return ""
        n = len(self.text)
        if len(self._got) <= n:
            if self.text[: len(self._got)] != self._got:
                return self._stop("retried reply diverged from executed lines")
            return ""
        if self._got[:n] != self.text:
            return self._stop("retried reply diverged from executed lines")
        new = self._got[n:]
        self.text = self._got
        return new

    def _stop(self, why: str) -> str:
        self.diverged = why
        self._pending.clear()
        return ""
