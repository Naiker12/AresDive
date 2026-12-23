# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Phase 3 tests: find_files and read_file by opaque ID only, with mandatory confirmation."""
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


def test_phase3_grammar_rejects_paths_and_accepts_opaque_ids():
    assert parse_line('find_files "cv"') == ("find_files", "cv")
    assert parse_line('read_file "f1"') == ("read_file", "f1")
    assert parse_line('read_file "f42"') == ("read_file", "f42")
    for bad in [
        "find_files",
        'find_files ""',
        "find_files cv",
        "read_file",
        'read_file ""',
        'read_file "f0"',
        'read_file "1"',
        'read_file "C:\\\\Windows\\\\win.ini"',
        'read_file "../.env"',
        "read_file f1",
    ]:
        with pytest.raises(InvalidCommand):
            parse_line(bad)


def test_phase3_policy_requires_confirmation_for_read_file():
    target = Target(device="local-win", app="notepad.exe", window="1:2")
    v_find = evaluate(normalize('find_files "cv"', target), "busca mi CV")
    assert (v_find.risk, v_find.decision) == (Risk.R0, Decision.ALLOW)

    v_read = evaluate(normalize('read_file "f1"', target), "lee mi CV")
    assert (v_read.risk, v_read.decision) == (Risk.R2, Decision.CONFIRM)
    assert "leer este archivo" in v_read.reason.lower()

    v_no_intent = evaluate(normalize('read_file "f1"', target), " ")
    assert v_no_intent.decision == Decision.DENY


def test_phase3_execute_batch_supports_find_and_read_by_id():
    assert {"find_files", "read_file"} <= SUPPORTED_OPS
    assert batch_action_to_line({"op": "find_files", "query": "cv"}) == 'find_files "cv"'
    assert batch_action_to_line({"op": "read_file", "file_id": "f7"}) == 'read_file "f7"'
    with pytest.raises(ValueError):
        batch_action_to_line({"op": "read_file", "file_id": r"C:\secret.txt"})
    with pytest.raises(ValueError):
        batch_action_to_line({"op": "find_files"})


def test_phase3_ws_returns_find_and_read_results_with_confirmation(monkeypatch):
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)
    calls = []

    async def complete(**args):
        calls.append(args["messages"][-1]["content"])

        async def chunks():
            if len(calls) == 1:
                text = 'find_files "cv"\n'
            elif len(calls) == 2:
                text = 'read_file "f1"\n'
            else:
                text = 'say "Encontré y leí tu CV."\ndone "CV leído"\n'
            yield SimpleNamespace(choices=[SimpleNamespace(delta=SimpleNamespace(content=text))])

        return chunks()

    monkeypatch.setattr(rp, "sdk", lambda: SimpleNamespace(acompletion=complete))
    target = Target(device="local-win", app="notepad.exe", window="1:2")
    files_payload = json.dumps(
        {
            "kind": "files",
            "untrusted_data": True,
            "truncated": False,
            "items": [{"id": "f1", "name": "mi_cv.md", "folder": "Documents", "size_bytes": 120}],
        }
    )
    content_payload = json.dumps(
        {
            "kind": "file_content",
            "untrusted_data": True,
            "id": "f1",
            "name": "mi_cv.md",
            "truncated": False,
            "content": "Perfil profesional...",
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
                text="Busca mi CV y resúmelo",
                frame_epoch=1,
                target=target,
            ).model_dump()
        )
        assert ws.receive_json()["state"] == "thinking"

        # Turn 1: find_files runs automatically (R0)
        cmd_find = ws.receive_json()
        assert cmd_find["line"] == 'find_files "cv"'
        ws.send_json(
            CommandResult(**envelope(), cmd_id=cmd_find["id"], ok=True, result=files_payload).model_dump()
        )

        # Turn 2: read_file MUST request confirmation (R2)
        card = ws.receive_json()
        turn2_payload = json.loads(calls[1])
        assert turn2_payload["previous_actions"][0]["result"] == files_payload
        assert card["type"] == "confirm_request"
        assert card["risk"] == "R2"
        assert card["action"] == 'read_file "f1"'
        ws.send_json(ConfirmResponse(**envelope(), request_id=card["id"], accepted=True).model_dump())

        cmd_read = ws.receive_json()
        assert cmd_read["line"] == 'read_file "f1"'
        ws.send_json(
            CommandResult(**envelope(), cmd_id=cmd_read["id"], ok=True, result=content_payload).model_dump()
        )

        # Turn 3: model receives sanitized file content and finishes honestly
        cmd_say = ws.receive_json()
        turn3_payload = json.loads(calls[2])
        assert turn3_payload["previous_actions"][1]["result"] == content_payload
        assert cmd_say["line"] == 'say "Encontré y leí tu CV."'
        ws.send_json(CommandResult(**envelope(), cmd_id=cmd_say["id"], ok=True).model_dump())

        cmd_done = ws.receive_json()
        assert cmd_done["line"] == 'done "CV leído"'
        ws.send_json(CommandResult(**envelope(), cmd_id=cmd_done["id"], ok=True).model_dump())

        final = ws.receive_json()
        assert final["state"] == "done"
        assert final["outcome"]["verdict"] == "executed"
        # Only read_file counts as executed; find_files is read-only.
        assert final["outcome"]["executed"] == 1
