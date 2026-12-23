# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
from __future__ import annotations

import asyncio
import base64

import pytest
from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect

import aresdive_brain.server as server
from aresdive_brain.frame_ring import ScreenFrame
from aresdive_brain.live import LiveEvent, is_stop_utterance
from aresdive_brain.protocol import CommandResult, ConfirmResponse, envelope
from auth_helper import TEST_TOKEN, handshake


class FakeLiveBackend:
    """Deterministic fake Live adapter driven via an asyncio.Queue."""

    def __init__(self, initial_events: list[LiveEvent] | None = None):
        self.connected = False
        self.closed = False
        self.system_instruction = ""
        self.audio_chunks: list[tuple[bytes, int]] = []
        self.intents: list[str] = []
        self.frames: list[ScreenFrame] = []
        self.tool_results: list[tuple[str, str, dict]] = []
        self._queue: asyncio.Queue[LiveEvent] = asyncio.Queue()
        for ev in initial_events or []:
            self._queue.put_nowait(ev)

    async def connect(self, system_instruction: str = "", tools=()) -> None:
        self.connected = True
        self.system_instruction = system_instruction

    async def send_text(self, text: str) -> None:
        self.intents.append(text)

    async def send_audio(self, pcm16: bytes, sample_rate: int = 16_000) -> None:
        self.audio_chunks.append((pcm16, sample_rate))

    async def send_frame(self, frame: ScreenFrame) -> bool:
        self.frames.append(frame)
        return True

    async def send_tool_result(self, call_id: str, name: str, result: dict) -> None:
        self.tool_results.append((call_id, name, result))

    def emit(self, ev: LiveEvent) -> None:
        self._queue.put_nowait(ev)

    async def events(self):
        while True:
            ev = await self._queue.get()
            yield ev
            if ev.kind == "closed":
                return

    async def close(self) -> None:
        self.closed = True


def test_stop_utterance_recognition():
    assert is_stop_utterance("para")
    assert is_stop_utterance("¡Detente AresDive!")
    assert is_stop_utterance("stop")
    assert not is_stop_utterance("para abrir el navegador haz clic aquí")


def test_live_endpoint_rejects_browser_origin_and_missing_consent(monkeypatch):
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)
    created = []
    monkeypatch.setattr(server, "live_adapter_factory", lambda req: created.append(req))

    with TestClient(server.app) as client:
        with pytest.raises(WebSocketDisconnect):
            with client.websocket_connect("/live", headers={"Origin": "https://evil.example"}):
                pass

        with client.websocket_connect("/live") as ws:
            handshake(ws)
            ws.send_json(
                {
                    "type": "live_start",
                    "provider": "gemini",
                    "model": "gemini-2.5-flash",
                    "key": "test-key",
                    "consent_granted": False,
                    "mode": "dry-run",
                    "target": {"device": "local-win"},
                }
            )
            err = ws.receive_json()
            assert err["type"] == "error"
            assert err["code"] == "consent_required"
            assert err["outcome"]["verdict"] == "blocked"
            assert created == []


def test_live_endpoint_gates_tools_confirms_gui_dedups_calls_and_filters_frames(monkeypatch):
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)
    backend = FakeLiveBackend(
        [
            LiveEvent(kind="transcript_in", text="haz clic en aceptar", final=True),
            # 1) Read-only `say` -> allowed immediately without confirmation
            LiveEvent(kind="tool_call", call_id="c_say", name="say", args={"text": "Buscando botón"}),
            # 2) Duplicate delivery of `c_say` -> answered from cache, NOT executed twice!
            LiveEvent(kind="tool_call", call_id="c_say", name="say", args={"text": "Buscando botón"}),
            # 3) Smuggled `click` inside `draw` -> denied, aborts remaining lines in batch
            LiveEvent(
                kind="tool_call",
                call_id="c_smuggle",
                name="draw",
                args={"lines": ["click 10 20", "circle 10 20 30"]},
            ),
            # 4) Real `act` with GUI click -> requires single-use R3 confirmation before Command
            LiveEvent(
                kind="tool_call",
                call_id="c_click",
                name="act",
                args={"lines": ["click 250 300"]},
            ),
        ]
    )
    monkeypatch.setattr(server, "live_adapter_factory", lambda req: backend)

    with TestClient(server.app) as client:
        with client.websocket_connect("/live") as ws:
            handshake(ws)
            ws.send_json(
                {
                    "type": "live_start",
                    "provider": "gemini",
                    "model": "gemini-2.5-flash",
                    "key": "test-key",
                    "consent_granted": True,
                    "mode": "drive",
                    "target": {"device": "local-win", "app": "notepad.exe", "window": "100:200"},
                    "frame_epoch": 1,
                    "user_intent": "ayúdame",
                }
            )
            ready = ws.receive_json()
            assert ready["type"] == "live_ready"

            ws.send_json({"type": "intent", "text": "ayúdame"})
            # Differential frame filtering: identical second frame is skipped by ChangeGate
            frame_a = "data:image/png;base64," + base64.b64encode(bytes([10]) * 512).decode("ascii")
            frame_b = "data:image/png;base64," + base64.b64encode(bytes([200]) * 512).decode("ascii")
            ws.send_json({"type": "frame", "data_url": frame_a})
            ws.send_json({"type": "frame", "data_url": frame_a})
            ws.send_json({"type": "frame", "data_url": frame_b})

            # 0) User transcript event
            tx = ws.receive_json()
            assert tx["type"] == "live_transcript" and tx["role"] == "user"

            # 1) `c_say` command dispatched once (duplicate `c_say` replayed from cache!)
            cmd_say = ws.receive_json()
            assert cmd_say["type"] == "command"
            assert cmd_say["line"] == 'say "Buscando botón"'
            ws.send_json(CommandResult(**envelope(), cmd_id=cmd_say["id"], ok=True).model_dump())

            # 3) Smuggled click inside `draw` blocked; trailing `circle` skipped!
            blocked_msg = ws.receive_json()
            assert blocked_msg["type"] == "live_action_blocked"
            assert blocked_msg["line"] == "click 10 20"

            # 4) GUI `click 250 300` asks for R3 confirmation first
            confirm_req = ws.receive_json()
            assert confirm_req["type"] == "confirm_request"
            assert confirm_req["risk"] == "R2"
            assert confirm_req["action"] == "click 250 300"
            ws.send_json(
                ConfirmResponse(**envelope(), request_id=confirm_req["id"], accepted=True).model_dump()
            )

            cmd_click = ws.receive_json()
            assert cmd_click["type"] == "command"
            assert cmd_click["line"] == "click 250 300"
            ws.send_json(CommandResult(**envelope(), cmd_id=cmd_click["id"], ok=True).model_dump())

            # Stop session cleanly
            ws.send_json({"type": "stop"})
            final = ws.receive_json()
            assert final["type"] == "state"
            assert final["outcome"]["verdict"] == "stopped"
            assert final["outcome"]["executed"] == 1  # say does not count as an executed action
            assert final["outcome"]["blocked"] == 1

    assert backend.closed is True
    # Only frame_a (1st) and frame_b (3rd) were sent; duplicate 2nd frame was dropped!
    assert backend.intents == ["ayúdame"]
    assert len(backend.frames) == 2
    by_id = {cid: res for cid, _, res in backend.tool_results}
    assert by_id["c_smuggle"]["results"][0].startswith("denied:")
    assert by_id["c_smuggle"]["results"][1].startswith("skipped:")
    assert by_id["c_click"]["results"] == ["click 250 300 (ok)"]
    # `c_say` tool result was sent twice (original + cached replay), while Command ran once
    assert sum(1 for cid, _, _ in backend.tool_results if cid == "c_say") == 2


@pytest.mark.parametrize("provider", ["gemini", "openai"])
def test_audio_stream_and_live_handoff(monkeypatch, provider):
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)
    backend = FakeLiveBackend()
    monkeypatch.setattr(server, "live_adapter_factory", lambda req: backend)
    with TestClient(server.app) as client, client.websocket_connect("/live") as ws:
        handshake(ws)
        ws.send_json(dict(type="live_start", provider=provider, model="fixture", mode="drive",
                          target=dict(device="local-win", app="a.exe", window="1:2"), frame_epoch=1,
                          consent_granted=True, speak=True, user_intent="abre el bloc"))
        assert ws.receive_json()["type"] == "live_ready"
        for i in range(5):
            ws.send_bytes(bytes([i]) * 3200)
        backend.emit(LiveEvent("audio_out", audio=b"\0\0" * 2400))
        backend.emit(LiveEvent("tool_call", name="act", call_id="1", args={"lines": ['open_app "Bloc de notas"', "click 1 2"]}))
        backend.emit(LiveEvent("tool_call", name="act", call_id="2", args={"lines": ['type "hola"']}))
        audio = ws.receive_json()
        assert audio["type"] == "live_audio" and audio["sample_rate"] == 24000
        assert len(base64.b64decode(audio["pcm_b64"])) == 4800
        cmd = ws.receive_json()
        assert cmd["line"] == 'open_app "Bloc de notas"'
        new = server.Target(device="local-win", app="notepad.exe", window="3:4")
        ws.send_json(CommandResult(**envelope(), cmd_id=cmd["id"], ok=True, observation=[],
                                   frame_epoch=2, new_target=new).model_dump())
        card = ws.receive_json()
        assert card["action"] == 'type "hola"' and card["target"] == new.model_dump()
        ws.send_json({"type": "stop"})
        assert ws.receive_json()["outcome"]["verdict"] == "stopped"
    assert backend.audio_chunks == [(bytes([i]) * 3200, 16000) for i in range(5)]
