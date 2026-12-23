# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Streaming `execute_batch` tool-call processor combining scanner, translation, and verify."""
from __future__ import annotations

import json
from dataclasses import dataclass, field
from typing import Any, Callable, Sequence

from ..protocol import ObservedElement
from .streaming import StreamingActionScanner
from .tools import batch_action_to_line
from .verify import check_expect


@dataclass
class BatchStreamResult:
    lines: list[str] = field(default_factory=list)
    errors: list[str] = field(default_factory=list)
    say: str | None = None
    done: bool = False
    expect: str | None = None
    verified: bool | None = None
    verify_reason: str = ""


class BatchStreamProcessor:
    """Consumes JSON deltas from a tool call, emitting AresDive command lines immediately."""

    def __init__(self) -> None:
        self._scanner = StreamingActionScanner()
        self._chunks: list[str] = []
        self.lines: list[str] = []
        self.errors: list[str] = []

    def feed(self, delta: str, on_line: Callable[[str], None] | None = None) -> list[str]:
        if not delta:
            return []
        self._chunks.append(delta)
        newly_emitted: list[str] = []

        def _handle(action: dict[str, Any]) -> None:
            try:
                line = batch_action_to_line(action)
            except (KeyError, TypeError, ValueError) as exc:
                self.errors.append(str(exc))
                return
            self.lines.append(line)
            newly_emitted.append(line)
            if on_line is not None:
                on_line(line)

        self._scanner.feed(delta, _handle)
        return newly_emitted

    def finalize(self, observation: Sequence[ObservedElement] | None = None) -> BatchStreamResult:
        raw = "".join(self._chunks).strip()
        say: str | None = None
        done = False
        expect: str | None = None
        if raw:
            try:
                payload = json.loads(raw)
                if isinstance(payload, dict):
                    raw_say = payload.get("say")
                    say = raw_say.strip() if isinstance(raw_say, str) and raw_say.strip() else None
                    done = bool(payload.get("done", False))
                    raw_expect = payload.get("expect")
                    expect = raw_expect.strip() if isinstance(raw_expect, str) and raw_expect.strip() else None
            except ValueError as exc:
                self.errors.append(f"invalid_json: {exc}")
        verified: bool | None = None
        verify_reason = ""
        if done and expect and observation is not None:
            verified, verify_reason = check_expect(expect, observation)
        return BatchStreamResult(
            lines=list(self.lines),
            errors=list(self.errors),
            say=say,
            done=done,
            expect=expect,
            verified=verified,
            verify_reason=verify_reason,
        )
