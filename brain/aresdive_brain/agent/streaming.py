# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Incremental JSON scanner for streamed `execute_batch` tool-call payloads.

Ported from Benson's `StreamingActionScanner.cs` (MIT License): emits each action
object inside `"actions": [ {...}, {...} ]` the moment its closing `}` arrives so
the first action can run before the rest of the JSON finishes streaming.
"""
from __future__ import annotations

import json
from enum import Enum
from typing import Any, Callable

MAX_ACTION_BUFFER_CHARS = 2 * 1024 * 1024


class _Phase(Enum):
    SCANNING_ROOT = 1
    READING_KEY = 2
    AWAITING_ACTIONS_COLON = 3
    AWAITING_ACTIONS_ARRAY = 4
    INSIDE_ACTIONS_ARRAY = 5
    CAPTURING_ACTION = 6
    FINISHED_ACTIONS = 7


class StreamingActionScanner:
    def __init__(self) -> None:
        self.reset()

    def reset(self) -> None:
        self._phase = _Phase.SCANNING_ROOT
        self._root_depth = 0
        self._in_string = False
        self._escaped = False
        self._key_buf: list[str] = []
        self._action_buf: list[str] = []
        self._action_depth = 0
        self.emitted_count = 0
        self.failed = False

    def feed(self, delta: str, on_action_ready: Callable[[dict[str, Any]], None]) -> None:
        if not delta or self.failed or self._phase == _Phase.FINISHED_ACTIONS:
            return
        for ch in delta:
            if self.failed or self._phase == _Phase.FINISHED_ACTIONS:
                return
            phase = self._phase
            if phase == _Phase.SCANNING_ROOT:
                if self._in_string:
                    if self._escaped:
                        self._escaped = False
                    elif ch == "\\":
                        self._escaped = True
                    elif ch == '"':
                        self._in_string = False
                elif ch == "{":
                    self._root_depth += 1
                elif ch == "}":
                    self._root_depth = max(0, self._root_depth - 1)
                elif ch == '"':
                    if self._root_depth == 1:
                        self._key_buf.clear()
                        self._escaped = False
                        self._phase = _Phase.READING_KEY
                    else:
                        self._in_string = True
            elif phase == _Phase.READING_KEY:
                if self._escaped:
                    if len(self._key_buf) <= 8:
                        self._key_buf.append(ch)
                    self._escaped = False
                elif ch == "\\":
                    self._escaped = True
                elif ch == '"':
                    key = "".join(self._key_buf)
                    self._phase = _Phase.AWAITING_ACTIONS_COLON if key == "actions" else _Phase.SCANNING_ROOT
                elif len(self._key_buf) <= 8:
                    self._key_buf.append(ch)
            elif phase == _Phase.AWAITING_ACTIONS_COLON:
                if ch.isspace():
                    continue
                if ch == ":":
                    self._phase = _Phase.AWAITING_ACTIONS_ARRAY
                else:
                    self._phase = _Phase.SCANNING_ROOT
            elif phase == _Phase.AWAITING_ACTIONS_ARRAY:
                if ch.isspace():
                    continue
                if ch == "[":
                    self._phase = _Phase.INSIDE_ACTIONS_ARRAY
                else:
                    self._phase = _Phase.SCANNING_ROOT
            elif phase == _Phase.INSIDE_ACTIONS_ARRAY:
                if ch.isspace() or ch == ",":
                    continue
                if ch == "{":
                    self._action_buf = ["{"]
                    self._action_depth = 1
                    self._in_string = False
                    self._escaped = False
                    self._phase = _Phase.CAPTURING_ACTION
                elif ch == "]":
                    self._phase = _Phase.FINISHED_ACTIONS
                else:
                    self.failed = True
                    self._phase = _Phase.FINISHED_ACTIONS
            elif phase == _Phase.CAPTURING_ACTION:
                if len(self._action_buf) >= MAX_ACTION_BUFFER_CHARS:
                    self.failed = True
                    self._phase = _Phase.FINISHED_ACTIONS
                    return
                self._action_buf.append(ch)
                if self._in_string:
                    if self._escaped:
                        self._escaped = False
                    elif ch == "\\":
                        self._escaped = True
                    elif ch == '"':
                        self._in_string = False
                elif ch == '"':
                    self._in_string = True
                elif ch == "{":
                    self._action_depth += 1
                elif ch == "}":
                    self._action_depth -= 1
                    if self._action_depth == 0:
                        raw = "".join(self._action_buf)
                        self._action_buf.clear()
                        try:
                            parsed = json.loads(raw)
                        except ValueError:
                            self.failed = True
                            self._phase = _Phase.FINISHED_ACTIONS
                            return
                        if not isinstance(parsed, dict):
                            self.failed = True
                            self._phase = _Phase.FINISHED_ACTIONS
                            return
                        self.emitted_count += 1
                        self._phase = _Phase.INSIDE_ACTIONS_ARRAY
                        on_action_ready(parsed)
