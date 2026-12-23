# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Provider-independent target binding with no external traffic."""
import json
from types import SimpleNamespace

import pytest
from fastapi.testclient import TestClient

from aresdive_brain import real_provider as rp, server
from aresdive_brain.protocol import CommandResult, ConfirmResponse, Hello, Target, TaskStart, envelope
from auth_helper import TEST_TOKEN, handshake


@pytest.mark.parametrize("provider", [
    name for name in rp.ROUTES if rp.PROVIDER_CATALOG[name].get("supports_text", True)
])
def test_handoff_across_provider_routes(provider, monkeypatch):
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)
    calls = []

    async def complete(**args):
        calls.append(args["messages"][-1]["content"])
        async def chunks():
            line = ('open_app "Bloc de notas"\nclick 1 1\n' if len(calls) == 1
                    else 'type "hola"\ndone "OK"\n')
            yield SimpleNamespace(choices=[SimpleNamespace(delta=SimpleNamespace(content=line))])
        return chunks()

    monkeypatch.setattr(rp, "sdk", lambda: SimpleNamespace(acompletion=complete))
    old = Target(device="local-win", app="source.exe", window="1:2")
    new = Target(device="local-win", app="notepad.exe", window="3:4")
    key = "" if provider in {"Google Vertex AI", "Amazon Bedrock"} else "fixture"
    with TestClient(server.app) as client, client.websocket_connect("/ws") as ws:
        handshake(ws)
        ws.send_json(dict(type="provider_config", provider=provider, model="fixture", key=key,
                          endpoint="https://example.org", api_version="test", project="test", region="test"))
        ws.send_json(Hello(**envelope(), capabilities=["drive"]).model_dump())
        assert ws.receive_json()["state"] == "idle"
        ws.send_json(TaskStart(**envelope(), mode="drive", text="Abre el bloc y escribe hola",
                               frame_epoch=1, target=old, screenshot="data:image/png;base64,YQ==").model_dump())
        assert ws.receive_json()["state"] == "thinking"
        launch = ws.receive_json()
        assert launch["line"] == 'open_app "Bloc de notas"'
        ws.send_json(CommandResult(**envelope(), cmd_id=launch["id"], ok=True, new_target=new,
                                   observation=[], frame_epoch=2).model_dump())
        assert ws.receive_json()["state"] == "working"
        card = ws.receive_json()
        assert card["target"] == new.model_dump() and card["action"] == 'type "hola"'
        assert isinstance(calls[0], list) and isinstance(calls[1], str)
        assert json.loads(calls[1])["previous_actions"][0]["active_app"] == "notepad.exe"
        ws.send_json(ConfirmResponse(**envelope(), request_id=card["id"], accepted=True).model_dump())
        for line in ['type "hola"', 'done "OK"']:
            cmd = ws.receive_json()
            assert (cmd["line"], cmd["target"], cmd["frame_epoch"]) == (line, new.model_dump(), 2)
            ws.send_json(CommandResult(**envelope(), cmd_id=cmd["id"], ok=True).model_dump())
        assert ws.receive_json()["state"] == "done"


def test_reject_stale_unrelated_and_blocked_handoffs():
    old = Target(device="local-win", app="a.exe", window="1:2")
    new = Target(device="local-win", app="b.exe", window="3:4")
    reply = CommandResult(**envelope(), cmd_id="c", ok=True, new_target=new, observation=[], frame_epoch=2)
    assert server.valid_handoff(reply, "open_app", "drive", old, 1, frozenset())
    assert not server.valid_handoff(reply, "open_url", "drive", old, 1, frozenset())
    assert not server.valid_handoff(reply, "open_app", "drive", old, 2, frozenset())
    assert not server.valid_handoff(reply, "open_app", "drive", old, 1, frozenset({"b.exe"}))
    assert not server.valid_handoff(reply, "open_app", "drive", new, 1, frozenset())
