# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
from __future__ import annotations

import asyncio
import base64
import json

import pytest
from pydantic import ValidationError
from websockets.exceptions import ConnectionClosed

from aresdive_brain.frame_ring import ScreenFrame
from aresdive_brain.live import (
    GeminiLiveAdapter,
    LiveEvent,
    LiveFrameLimiter,
    LiveSessionConfig,
    OpenAIRealtimeAdapter,
    build_gemini_ws_url,
    evaluate_live_action,
    gate_tool_call,
    resample_pcm16,
)
from aresdive_brain.protocol import Target


class FakeWS:
    def __init__(self, incoming: list[dict]):
        self.sent: list[dict] = []
        self._incoming = [json.dumps(m) for m in incoming]

    async def __aenter__(self):
        return self

    async def __aexit__(self, exc_type, exc, tb):
        return False

    async def send(self, raw: str):
        self.sent.append(json.loads(raw))

    async def recv(self) -> str:
        if not self._incoming:
            raise ConnectionClosed(None, None)
        return self._incoming.pop(0)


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


def test_live_gate_bridge_and_tool_calls_enforce_policy():
    target = Target(device="local-win", app="chrome.exe", window="1:1")

    safe = evaluate_live_action('say "Hola"', "hola", target)
    assert safe.decision == "allow"

    click = evaluate_live_action("click 500 400", "haz clic", target)
    assert click.decision == "confirm"
    assert click.risk == "R2"

    denied = evaluate_live_action('run_program "cmd.exe"', "ejecuta cmd", target)
    assert denied.decision == "deny"

    # Tool calls from Gemini Live / OpenAI Realtime cannot smuggle GUI actions inside `draw`
    smuggled = LiveEvent(
        kind="tool_call",
        call_id="c1",
        name="draw",
        args={"lines": ["arrow 10 10 100 100", "click 50 50", 'open_app "notepad"', "move 2 3"]},
    )
    verdicts = gate_tool_call(smuggled, "muestra dónde", target)
    assert [v.decision for v in verdicts] == ["allow", "deny", "deny", "deny"]

    unknown = LiveEvent(kind="tool_call", call_id="c2", name="shell_exec", args={"cmd": "dir"})
    assert gate_tool_call(unknown, "haz algo", target)[0].decision == "deny"


def test_resample_pcm16_scales_length():
    # 160 samples (320 bytes) at 16 kHz -> 240 samples (480 bytes) at 24 kHz
    pcm16 = b"\x10\x00" * 160
    out = resample_pcm16(pcm16, 16_000, 24_000)
    assert len(out) == 480


def test_gemini_live_adapter_handshake_barge_in_and_fps_cap():
    async def scenario():
        assert "BidiGenerateContent" in build_gemini_ws_url()
        fake_ws = FakeWS(
            [
                {"sessionResumptionUpdate": {"resumable": True, "newHandle": "h_123"}},
                {"setupComplete": {}},
                {
                    "toolCall": {
                        "functionCalls": [{"id": "fc1", "name": "act", "args": {"lines": ["click 100 200"]}}]
                    }
                },
                {"serverContent": {"interrupted": True, "turnComplete": True}},
            ]
        )
        now = [1.0]
        cfg = LiveSessionConfig(provider="gemini", model="gemini-2.5-flash", consent_granted=True, max_fps=1.0)
        adapter = GeminiLiveAdapter(cfg, api_key="test-key", connect_fn=lambda *a, **kw: fake_ws, clock=lambda: now[0])
        await adapter.connect(system_instruction="Test")
        assert adapter.valid_handle() == "h_123"
        assert fake_ws.sent[0]["setup"]["realtimeInputConfig"]["activityHandling"] == "START_OF_ACTIVITY_INTERRUPTS"

        frame = ScreenFrame.from_data_url("data:image/png;base64," + base64.b64encode(b"abc").decode("ascii"))
        assert await adapter.send_frame(frame) is True
        now[0] = 1.3
        assert await adapter.send_frame(frame) is False

        received = [ev async for ev in adapter.events()]
        kinds = [ev.kind for ev in received]
        assert "tool_call" in kinds
        assert "interrupted" in kinds
        await adapter.close()

    asyncio.run(scenario())


def test_openai_realtime_adapter_evicts_old_images():
    async def scenario():
        fake_ws = FakeWS(
            [
                {"type": "session.created"},
                {"type": "session.updated"},
                {
                    "type": "response.output_item.done",
                    "item": {
                        "type": "function_call",
                        "status": "completed",
                        "call_id": "call_1",
                        "name": "say",
                        "arguments": json.dumps({"text": "Listo"}),
                    },
                }
            ]
        )
        now = [0.0]
        cfg = LiveSessionConfig(provider="openai", model="gpt-4o-realtime-preview", consent_granted=True, max_fps=2.0)
        adapter = OpenAIRealtimeAdapter(
            cfg, api_key="sk-test", connect_fn=lambda *a, **kw: fake_ws, clock=lambda: now[0]
        )
        await adapter.connect("System")
        frame = ScreenFrame.from_data_url("data:image/png;base64," + base64.b64encode(b"xyz").decode("ascii"))
        for step in (1.0, 2.0, 3.0):
            now[0] = step
            assert await adapter.send_frame(frame) is True

        delete_msgs = [m for m in fake_ws.sent if m.get("type") == "conversation.item.delete"]
        assert len(delete_msgs) == 1
        assert delete_msgs[0]["item_id"] == "img_000001"

        events = [ev async for ev in adapter.events()]
        assert events[0].kind == "tool_call" and events[0].name == "say"
        await adapter.close()

    asyncio.run(scenario())
