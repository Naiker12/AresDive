# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Phase 1 ContextService tests: grammar, policy, execute_batch, context return & focus handoff."""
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


def test_phase1_grammar_valid_and_invalid():
    assert parse_line("list_windows") == ("list_windows", "")
    assert parse_line('find_app "calc"') == ("find_app", "calc")
    assert parse_line('focus_window "navegador"') == ("focus_window", "navegador")
    for bad in [
        "list_windows extra",
        "find_app",
        'find_app ""',
        "find_app calc",
        'find_app "a" "b"',
        "focus_window",
        'focus_window ""',
        "focus_window browser",
        'focus_window "a" extra',
    ]:
        with pytest.raises(InvalidCommand):
            parse_line(bad)


def test_phase1_policy_keeps_confirmations_and_blocks():
    target = Target(device="local-win", app="notepad.exe", window="1:2")
    assert evaluate(normalize("list_windows", target), "qué hay abierto") == evaluate(
        normalize("list_windows", target), "qué hay abierto"
    )
    v_list = evaluate(normalize("list_windows", target), "qué ventanas hay abiertas")
    assert (v_list.risk, v_list.decision) == (Risk.R0, Decision.ALLOW)

    v_find = evaluate(normalize('find_app "calc"', target), "busca la calculadora")
    assert (v_find.risk, v_find.decision) == (Risk.R0, Decision.ALLOW)

    v_focus = evaluate(normalize('focus_window "navegador"', target), "vuelve al navegador")
    assert (v_focus.risk, v_focus.decision) == (Risk.R2, Decision.CONFIRM)

    v_sensitive = evaluate(normalize('focus_window "correo"', target), "envía el correo")
    assert (v_sensitive.risk, v_sensitive.decision) == (Risk.R3, Decision.CONFIRM)

    v_blocked = evaluate(
        normalize('focus_window "keepass"', target),
        "vuelve a keepass",
        blocked_apps=frozenset({"keepass.exe"}),
    )
    assert v_blocked.decision == Decision.DENY

    v_no_intent = evaluate(normalize("list_windows", target), "   ")
    assert v_no_intent.decision == Decision.DENY


def test_phase1_execute_batch_translation():
    assert {"list_windows", "find_app", "focus_window"} <= SUPPORTED_OPS
    assert batch_action_to_line({"op": "list_windows"}) == "list_windows"
    assert batch_action_to_line({"op": "find_app", "query": "calculadora"}) == 'find_app "calculadora"'
    assert batch_action_to_line({"op": "focus_window", "app": "navegador"}) == 'focus_window "navegador"'
    with pytest.raises(ValueError):
        batch_action_to_line({"op": "find_app"})
    with pytest.raises(ValueError):
        batch_action_to_line({"op": "focus_window", "app": "   "})


def test_phase1_valid_handoff_accepts_focus_window_and_rejects_invalid():
    old = Target(device="local-win", app="notepad.exe", window="1:2")
    new = Target(device="local-win", app="chrome.exe", window="3:4")
    reply = CommandResult(**envelope(), cmd_id="c", ok=True, new_target=new, observation=[], frame_epoch=2)
    assert server.valid_handoff(reply, "focus_window", "drive", old, 1, frozenset())
    assert server.valid_handoff(reply, "focus_window", "actuar", old, 1, frozenset())
    assert not server.valid_handoff(reply, "focus_window", "drive", old, 2, frozenset())
    assert not server.valid_handoff(reply, "focus_window", "drive", old, 1, frozenset({"chrome.exe"}))
    assert not server.valid_handoff(reply, "focus_window", "drive", new, 1, frozenset())


def test_phase1_ws_returns_context_result_and_confirms_focus(monkeypatch):
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)
    calls = []

    async def complete(**args):
        calls.append(args["messages"][-1]["content"])

        async def chunks():
            if len(calls) == 1:
                text = "list_windows\n"
            elif len(calls) == 2:
                text = 'focus_window "navegador"\n'
            else:
                text = 'say "Ya volví al navegador."\ndone "Ventana enfocada"\n'
            yield SimpleNamespace(choices=[SimpleNamespace(delta=SimpleNamespace(content=text))])

        return chunks()

    monkeypatch.setattr(rp, "sdk", lambda: SimpleNamespace(acompletion=complete))
    old = Target(device="local-win", app="notepad.exe", window="1:2")
    new = Target(device="local-win", app="chrome.exe", window="3:4")
    windows_payload = json.dumps(
        {
            "kind": "windows",
            "untrusted_data": True,
            "truncated": False,
            "items": [{"app": "chrome.exe", "title": "AresDive"}],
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
                text="Revisa las ventanas abiertas y vuelve al navegador",
                frame_epoch=1,
                target=old,
            ).model_dump()
        )
        assert ws.receive_json()["state"] == "thinking"

        # Turn 1: list_windows runs without confirmation and feeds result into turn 2
        cmd_list = ws.receive_json()
        assert cmd_list["line"] == "list_windows"
        ws.send_json(
            CommandResult(**envelope(), cmd_id=cmd_list["id"], ok=True, result=windows_payload).model_dump()
        )

        # Turn 2: model received list_windows result and requests focus_window (R2 confirmation!)
        card = ws.receive_json()
        turn2_payload = json.loads(calls[1])
        assert turn2_payload["previous_actions"][0]["action"] == "list_windows"
        assert turn2_payload["previous_actions"][0]["result"] == windows_payload

        assert card["type"] == "confirm_request"
        assert card["risk"] == "R2"
        assert card["action"] == 'focus_window "navegador"'
        ws.send_json(ConfirmResponse(**envelope(), request_id=card["id"], accepted=True).model_dump())

        cmd_focus = ws.receive_json()
        assert cmd_focus["line"] == 'focus_window "navegador"'
        ws.send_json(
            CommandResult(
                **envelope(),
                cmd_id=cmd_focus["id"],
                ok=True,
                new_target=new,
                observation=[],
                frame_epoch=2,
            ).model_dump()
        )
        assert ws.receive_json()["state"] == "working"

        # Turn 3: completes on the newly focused target
        for expected in ['say "Ya volví al navegador."', 'done "Ventana enfocada"']:
            cmd = ws.receive_json()
            assert (cmd["line"], cmd["target"], cmd["frame_epoch"]) == (expected, new.model_dump(), 2)
            ws.send_json(CommandResult(**envelope(), cmd_id=cmd["id"], ok=True).model_dump())
        final = ws.receive_json()
        assert final["state"] == "done"
        assert final["outcome"]["verdict"] == "executed"
        assert final["outcome"]["executed"] == 1
