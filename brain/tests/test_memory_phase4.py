# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Phase 4 tests: persistent memory commands (`remember`/`forget`) and task context."""
from __future__ import annotations

import json
from types import SimpleNamespace

import pytest
from fastapi.testclient import TestClient

from aresdive_brain import real_provider as rp, server
from aresdive_brain.agent import SUPPORTED_OPS, batch_action_to_line
from aresdive_brain.protocol import CommandResult, ConfirmResponse, Hello, Target, TaskStart, envelope
from aresdive_brain.safety.grammar import InvalidCommand, parse_line
from aresdive_brain.safety.policy import Decision, Risk, evaluate, normalize
from auth_helper import TEST_TOKEN, handshake


def test_phase4_grammar_and_policy():
    assert parse_line('remember "Prefiero respuestas breves"') == (
        "remember",
        "Prefiero respuestas breves",
    )
    assert parse_line('forget "breves"') == ("forget", "breves")
    for bad in [
        "remember",
        'remember ""',
        "remember texto",
        f'remember "{"a" * 241}"',
        "forget",
        'forget ""',
        "forget texto",
    ]:
        with pytest.raises(InvalidCommand):
            parse_line(bad)

    target = Target(device="local-win", app="notepad.exe", window="1:2")
    v_rem = evaluate(normalize('remember "prefiero español"', target), "recuerda que prefiero español")
    assert (v_rem.risk, v_rem.decision) == (Risk.R2, Decision.CONFIRM)
    v_fgt = evaluate(normalize('forget "español"', target), "olvida eso")
    assert (v_fgt.risk, v_fgt.decision) == (Risk.R2, Decision.CONFIRM)
    assert evaluate(normalize('remember "nota"', target), "  ").decision == Decision.DENY


def test_phase4_execute_batch_translation():
    assert {"remember", "forget"} <= SUPPORTED_OPS
    assert batch_action_to_line({"op": "remember", "text": "trabajo en AresDive"}) == 'remember "trabajo en AresDive"'
    assert batch_action_to_line({"op": "forget", "query": "AresDive"}) == 'forget "AresDive"'
    with pytest.raises(ValueError):
        batch_action_to_line({"op": "remember", "text": "x" * 241})
    with pytest.raises(ValueError):
        batch_action_to_line({"op": "forget"})


def test_phase4_ws_passes_untrusted_context_and_confirms_remember(monkeypatch):
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)
    calls = []

    async def complete(**args):
        calls.append(json.loads(args["messages"][-1]["content"]))

        async def chunks():
            if len(calls) == 1:
                text = 'remember "Prefiero modo oscuro"\n'
            else:
                text = 'say "Guardado."\ndone "Recuerdo guardado"\n'
            yield SimpleNamespace(choices=[SimpleNamespace(delta=SimpleNamespace(content=text))])

        return chunks()

    monkeypatch.setattr(rp, "sdk", lambda: SimpleNamespace(acompletion=complete))
    target = Target(device="local-win", app="notepad.exe", window="1:2")
    ctx_payload = json.dumps(
        {
            "untrusted_data": True,
            "memory": ["Uso Windows 11"],
            "related_history": ["Abre el bloc de notas"],
        }
    )
    remember_result = json.dumps(
        {
            "kind": "memory",
            "action": "remember",
            "untrusted_data": True,
            "id": "m1-1",
            "fact": "Prefiero modo oscuro",
        }
    )

    with TestClient(server.app) as client, client.websocket_connect("/ws") as ws:
        handshake(ws)
        ws.send_json(
            dict(
                type="provider_config",
                provider="OpenAI",
                model="fixture",
                key="fixture",
                endpoint="https://example.org",
            )
        )
        ws.send_json(Hello(**envelope(), capabilities=["drive"]).model_dump())
        assert ws.receive_json()["state"] == "idle"
        ws.send_json(
            TaskStart(
                **envelope(),
                mode="drive",
                text="Recuerda que prefiero modo oscuro",
                frame_epoch=1,
                target=target,
                context=ctx_payload,
            ).model_dump()
        )
        assert ws.receive_json()["state"] == "thinking"

        card = ws.receive_json()
        assert calls[0]["untrusted_context"] == ctx_payload
        assert card["type"] == "confirm_request"
        assert card["risk"] == "R2"
        assert card["action"] == 'remember "Prefiero modo oscuro"'
        ws.send_json(ConfirmResponse(**envelope(), request_id=card["id"], accepted=True).model_dump())

        cmd = ws.receive_json()
        assert cmd["line"] == 'remember "Prefiero modo oscuro"'
        ws.send_json(
            CommandResult(**envelope(), cmd_id=cmd["id"], ok=True, result=remember_result).model_dump()
        )

        cmd_say = ws.receive_json()
        assert calls[1]["previous_actions"][0]["result"] == remember_result
        ws.send_json(CommandResult(**envelope(), cmd_id=cmd_say["id"], ok=True).model_dump())

        cmd_done = ws.receive_json()
        ws.send_json(CommandResult(**envelope(), cmd_id=cmd_done["id"], ok=True).model_dump())

        final = ws.receive_json()
        assert final["state"] == "done"
        assert final["outcome"]["verdict"] == "executed"
        assert final["outcome"]["executed"] == 1
