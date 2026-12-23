# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
from __future__ import annotations

import time
import uuid
from typing import Literal
from pydantic import BaseModel, ConfigDict, Field, TypeAdapter, model_validator

class Base(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True)
    v: Literal[1] = 1
    id: str = Field(min_length=1)
    ts: int = Field(ge=0)

class Target(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True)
    device: str = Field(min_length=1)
    app: str | None = None
    window: str | None = None

class Hello(Base):
    type: Literal["hello"] = "hello"
    platform: Literal["windows"] = "windows"
    capabilities: list[str] = []

class ElementRect(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True, frozen=True)
    x: int = Field(ge=-16384, le=16384)
    y: int = Field(ge=-16384, le=16384)
    w: int = Field(gt=0, le=16384)
    h: int = Field(gt=0, le=16384)

class ObservedElement(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True, frozen=True)
    id: int = Field(gt=0)
    name: str = Field(max_length=256)
    control_type: int
    rect: ElementRect | None = None
    dialog: bool = False

class TaskStart(Base):
    type: Literal["task_start"] = "task_start"
    text: str = Field(min_length=1, max_length=4096)
    mode: Literal["dry-run", "background", "drive", "actuar", "live"] = "dry-run"
    target: Target
    frame_epoch: int = Field(default=0, ge=0)
    observation: list[ObservedElement] = Field(default_factory=list, max_length=100)
    screenshot: str | None = Field(default=None, max_length=2_000_000)
    context: str | None = Field(default=None, max_length=2048)

    @model_validator(mode="after")
    def require_bound_target_for_active_mode(self):
        if self.mode in {"background", "drive", "actuar", "live"} and (not self.target.app or not self.target.app.strip() or not self.target.window or not self.target.window.strip() or self.frame_epoch < 1):
            raise ValueError("Active mode requires an application, window and observation epoch")
        ids = [element.id for element in self.observation]
        if len(ids) != len(set(ids)):
            raise ValueError("Observation element IDs must be unique")
        if self.observation and self.frame_epoch < 1:
            raise ValueError("Observations require a positive epoch")
        if self.screenshot is not None and not self.screenshot.startswith(("data:image/png;base64,", "data:image/jpeg;base64,")):
            raise ValueError("Screenshot must be a base64 PNG or JPEG data URL")
        return self

class Command(Base):
    type: Literal["command"] = "command"
    task: str
    target: Target
    line: str
    frame_epoch: int = Field(default=0, ge=0)

class CommandResult(Base):
    type: Literal["command_result"] = "command_result"
    cmd_id: str
    ok: bool
    new_target: Target | None = None
    error: str | None = None
    result: str | None = Field(default=None, max_length=8192)
    app_response_ms: float | None = None
    frame_epoch: int | None = Field(default=None, ge=0)
    observation: list[ObservedElement] | None = Field(default=None, max_length=100)
    screenshot: str | None = Field(default=None, max_length=2_000_000)

    @model_validator(mode="after")
    def validate_screenshot(self):
        if self.screenshot is not None and not self.screenshot.startswith(("data:image/png;base64,", "data:image/jpeg;base64,")):
            raise ValueError("Screenshot must be a base64 PNG or JPEG data URL")
        return self

class ConfirmRequest(Base):
    type: Literal["confirm_request"] = "confirm_request"
    task: str
    action: str
    target: Target
    reason: str
    risk: Literal["R1", "R2", "R3"]
    timeout_s: int = Field(gt=0)

class ConfirmResponse(Base):
    type: Literal["confirm_response"] = "confirm_response"
    request_id: str
    accepted: bool

Verdict = Literal[
    "executed",
    "answered",
    "simulated",
    "needs_confirmation",
    "blocked",
    "no_safe_action",
    "incomplete",
    "stopped",
    "error",
]

class TaskOutcome(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True)
    task: str
    verdict: Verdict
    executed: int = Field(ge=0, default=0)
    simulated: int = Field(ge=0, default=0)
    blocked: int = Field(ge=0, default=0)
    reason: str | None = Field(default=None, max_length=200)
    answer: str | None = Field(default=None, max_length=32768)

    @model_validator(mode="after")
    def coherent(self):
        if self.verdict == "executed" and self.executed == 0:
            raise ValueError("executed requiere al menos una acción ejecutada")
        if self.verdict == "simulated" and (self.simulated == 0 or self.executed):
            raise ValueError("simulated: solo acciones simuladas")
        if self.verdict in {"blocked", "no_safe_action", "incomplete", "error"} and not self.reason:
            raise ValueError("este veredicto exige una razón")
        return self

class State(Base):
    type: Literal["state"] = "state"
    state: Literal["idle", "thinking", "working", "done", "error"]
    task: str | None = None
    timings_ms: dict[str, float | None] | None = None
    usage: dict[str, int] | None = None
    outcome: TaskOutcome | None = None

class Error(Base):
    type: Literal["error"] = "error"
    code: str
    message: str
    recoverable: bool = True
    outcome: TaskOutcome | None = None

class Stop(Base):
    type: Literal["stop"] = "stop"

Message = Hello | TaskStart | Command | CommandResult | ConfirmRequest | ConfirmResponse | State | Error | Stop
adapter = TypeAdapter(Message)

def new_id() -> str:
    return uuid.uuid4().hex

def now_ms() -> int:
    return time.monotonic_ns() // 1_000_000

def envelope() -> dict:
    return {"id": new_id(), "ts": now_ms()}




