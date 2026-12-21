from __future__ import annotations

import pytest
from pydantic import ValidationError

from aresdive_brain.live import (
    LiveFrameLimiter,
    LiveSessionConfig,
    evaluate_live_action,
)
from aresdive_brain.protocol import Target


def test_live_config_requires_explicit_consent():
    with pytest.raises(ValidationError):
        LiveSessionConfig(provider="gemini", model="gemini-2.5-flash", consent_granted=False)
    cfg = LiveSessionConfig(provider="gemini", model="gemini-2.5-flash", consent_granted=True, max_fps=1.0)
    assert cfg.max_fps == 1.0


def test_live_frame_limiter_caps_rate():
    now = [10.0]
    limiter = LiveFrameLimiter(max_fps=1.0, clock=lambda: now[0])
    assert limiter.allow_frame() is True
    now[0] = 10.5
    assert limiter.allow_frame() is False
    now[0] = 11.1
    assert limiter.allow_frame() is True


def test_live_gate_bridge_enforces_policy():
    target = Target(device="local-win", app="chrome.exe", window="1:1")

    safe = evaluate_live_action('say "Hola"', "hola", target)
    assert safe.decision == "allow"

    click = evaluate_live_action("click 500 400", "haz clic", target)
    assert click.decision == "confirm"
    assert click.risk == "R3"

    denied = evaluate_live_action('run_program "cmd.exe"', "ejecuta cmd", target)
    assert denied.decision == "deny"
