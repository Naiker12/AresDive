"""Opt-in Live/Realtime session guards and policy-gate bridge (E6 foundation).

Every action proposed by a realtime/live model MUST pass through the exact same
grammar and policy gate as the step-by-step planner. Sessions fail closed without
explicit user consent for audio + screen streaming.
"""
from __future__ import annotations

import time
from typing import Literal

from pydantic import BaseModel, ConfigDict, Field, model_validator

from .grammar import InvalidCommand
from .policy import Decision, evaluate, normalize
from .protocol import Target


class LiveSessionConfig(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True)
    provider: Literal["gemini", "openai"]
    model: str = Field(min_length=1, max_length=200)
    consent_granted: bool = False
    max_fps: float = Field(default=1.0, gt=0.0, le=2.0)

    @model_validator(mode="after")
    def require_explicit_consent(self):
        if not self.consent_granted:
            raise ValueError("Live mode requires explicit user consent for audio and screen streaming.")
        return self


class LiveActionVerdict(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True)
    line: str
    decision: Literal["allow", "confirm", "deny"]
    risk: Literal["R0", "R1", "R2", "R3"] | None = None
    reason: str


class LiveFrameLimiter:
    """Enforces a hard frame-rate ceiling for Live sessions."""

    def __init__(self, max_fps: float = 1.0, clock=time.monotonic):
        if max_fps <= 0.0 or max_fps > 2.0:
            raise ValueError("max_fps must be within (0, 2.0]")
        self.min_interval = 1.0 / max_fps
        self._clock = clock
        self._last_sent: float | None = None

    def allow_frame(self) -> bool:
        now = self._clock()
        if self._last_sent is not None and (now - self._last_sent) < self.min_interval:
            return False
        self._last_sent = now
        return True


def evaluate_live_action(
    line: str,
    user_intent: str,
    target: Target,
    blocked_apps: frozenset[str] = frozenset(),
) -> LiveActionVerdict:
    """Route a live-model action through the exact same grammar and policy gate."""
    try:
        action = normalize(line, target)
    except InvalidCommand:
        return LiveActionVerdict(
            line=line,
            decision="deny",
            risk=None,
            reason="Invalid command discarded by live gate.",
        )
    verdict = evaluate(action, user_intent, blocked_apps)
    decision_map = {
        Decision.ALLOW: "allow",
        Decision.CONFIRM: "confirm",
        Decision.DENY: "deny",
    }
    return LiveActionVerdict(
        line=action.line,
        decision=decision_map[verdict.decision],
        risk=verdict.risk.name,
        reason=verdict.reason,
    )
