# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Phase 2 tests: local intents (`intent.py`), session references, ambiguity & zero-LLM fast path."""
from __future__ import annotations

import json
from types import SimpleNamespace

from fastapi.testclient import TestClient

from aresdive_brain import real_provider as rp, server
from aresdive_brain.intent import SessionReferences, classify_intent, has_reference_hint
from aresdive_brain.protocol import CommandResult, ConfirmResponse, Hello, Target, TaskStart, envelope
from auth_helper import TEST_TOKEN, handshake


def test_classify_local_intents_and_fallthroughs():
    assert classify_intent("Abre la calculadora").kind == "open_app"
    assert classify_intent("Abre la calculadora").commands == ('open_app "Calculadora"',)
    assert classify_intent("abrir bloc de notas").commands == ('open_app "Bloc de notas"',)
    assert classify_intent("open browser").commands == ('open_app "Navegador"',)
    assert classify_intent("Para").kind == "stop"
    assert classify_intent("detén").kind == "stop"
    assert classify_intent("stop").kind == "stop"
    assert classify_intent("cópialo").commands == ("press CTRL+C",)
    assert classify_intent("Vuelve al navegador").commands == ('focus_window "navegador"',)

    # Doubtful, compound, blocked, or URL requests MUST pass through to the model
    for pass_through in [
        "Abre la calculadora y calcula 5 por 5",
        "Abre el bloc de notas y escribe hola",
        "Abre cmd",
        "Abre powershell",
        "Vuelve a youtube.com",
        "Para qué sirve Python",
        "Copia el informe y mándalo por correo",
    ]:
        assert classify_intent(pass_through).kind == "none", pass_through


def test_classify_ambiguity_and_references():
    refs = SessionReferences()
    # Without prior file or window, ask for clarification instead of guessing
    assert classify_intent("ábrelo", refs).kind == "clarify"
    assert classify_intent("vuelve ahí", refs).kind == "clarify"

    # Ambiguous known apps must ask which one
    amb = classify_intent("abre adobe", refs, known_apps=("Adobe Reader", "Adobe Photoshop"))
    assert amb.kind == "clarify"
    assert "Adobe Reader" in (amb.message or "") and "Adobe Photoshop" in (amb.message or "")

    # Unique known app resolves cleanly
    uniq = classify_intent("abre reader", refs, known_apps=("Adobe Reader", "Adobe Photoshop"))
    assert uniq.kind == "open_app"
    assert uniq.commands == ('open_app "Adobe Reader"',)

    # Once a file and app are recorded, references resolve automatically
    refs.update_from_command("create_file", '"resumen.html" "<h1>Hola</h1>"')
    refs.update_from_command("open_app", '"Bloc de notas"', new_app="notepad.exe", new_window="5:6")
    assert classify_intent("ábrelo", refs).commands == ('open_file "resumen.html"',)
    assert classify_intent("vuelve ahí", refs).commands == ('focus_window "notepad.exe"',)
    assert has_reference_hint("escribe hola ahí")
    assert refs.snapshot() == {
        "last_app": "notepad.exe",
        "last_window": "5:6",
        "last_file": "resumen.html",
    }


def test_open_calculator_does_not_call_model_even_without_provider(monkeypatch):
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)
    monkeypatch.setattr(server, "provider", None)
    model_called = False

    async def fail_if_called(**_args):
        nonlocal model_called
        model_called = True
        raise AssertionError("No debe llamarse al modelo para 'Abre la calculadora'")

    monkeypatch.setattr(rp, "sdk", lambda: SimpleNamespace(acompletion=fail_if_called))
    old = Target(device="local-win", app="explorer.exe", window="1:2")
    calc = Target(device="local-win", app="calculatorapp.exe", window="3:4")

    with TestClient(server.app) as client, client.websocket_connect("/ws") as ws:
        handshake(ws)
        ws.send_json(Hello(**envelope(), capabilities=["drive"]).model_dump())
        assert ws.receive_json()["state"] == "idle"
        ws.send_json(
            TaskStart(
                **envelope(),
                mode="drive",
                text="Abre la calculadora",
                frame_epoch=1,
                target=old,
            ).model_dump()
        )
        assert ws.receive_json()["state"] == "thinking"
        cmd = ws.receive_json()
        assert cmd["line"] == 'open_app "Calculadora"'
        ws.send_json(
            CommandResult(
                **envelope(),
                cmd_id=cmd["id"],
                ok=True,
                new_target=calc,
                observation=[],
                frame_epoch=2,
            ).model_dump()
        )
        assert ws.receive_json()["state"] == "working"
        final = ws.receive_json()
        assert final["state"] == "done"
        assert final["outcome"]["verdict"] == "executed"
        assert final["outcome"]["executed"] == 1
        assert not model_called


def test_local_stop_and_copy_keep_safety_rules(monkeypatch):
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)
    monkeypatch.setattr(server, "provider", None)
    target = Target(device="local-win", app="notepad.exe", window="1:2")

    with TestClient(server.app) as client, client.websocket_connect("/ws") as ws:
        handshake(ws)
        ws.send_json(Hello(**envelope(), capabilities=["drive"]).model_dump())
        assert ws.receive_json()["state"] == "idle"

        # Local stop works immediately with zero commands
        ws.send_json(TaskStart(**envelope(), mode="drive", text="Para", frame_epoch=1, target=target).model_dump())
        stopped = ws.receive_json()
        assert stopped["state"] == "idle"
        assert stopped["outcome"]["verdict"] == "stopped"

        # Local copy STILL requires R2 confirmation
        ws.send_json(TaskStart(**envelope(), mode="drive", text="Cópialo", frame_epoch=1, target=target).model_dump())
        assert ws.receive_json()["state"] == "thinking"
        card = ws.receive_json()
        assert card["type"] == "confirm_request"
        assert card["risk"] == "R2"
        assert card["action"] == "press CTRL+C"
        ws.send_json(ConfirmResponse(**envelope(), request_id=card["id"], accepted=True).model_dump())
        cmd = ws.receive_json()
        assert cmd["line"] == "press CTRL+C"
        ws.send_json(CommandResult(**envelope(), cmd_id=cmd["id"], ok=True).model_dump())
        done = ws.receive_json()
        assert done["state"] == "done"
        assert done["outcome"]["verdict"] == "executed"


def test_references_persist_across_tasks_and_feed_planner(monkeypatch):
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)
    seen_payloads = []

    async def complete(**args):
        seen_payloads.append(json.loads(args["messages"][-1]["content"]))

        async def chunks():
            if len(seen_payloads) == 1:
                text = 'create_file "nota.md" "# Hola"\ndone "Archivo creado"\n'
            else:
                text = 'say "Listo."\ndone "OK"\n'
            yield SimpleNamespace(choices=[SimpleNamespace(delta=SimpleNamespace(content=text))])

        return chunks()

    monkeypatch.setattr(rp, "sdk", lambda: SimpleNamespace(acompletion=complete))
    target = Target(device="local-win", app="notepad.exe", window="1:2")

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

        # Task 1: planner creates nota.md (with confirmation)
        ws.send_json(
            TaskStart(
                **envelope(),
                mode="drive",
                text="Crea nota.md con un saludo",
                frame_epoch=1,
                target=target,
            ).model_dump()
        )
        assert ws.receive_json()["state"] == "thinking"
        card = ws.receive_json()
        assert card["action"] == 'create_file "nota.md" "# Hola"'
        ws.send_json(ConfirmResponse(**envelope(), request_id=card["id"], accepted=True).model_dump())
        cmd = ws.receive_json()
        ws.send_json(CommandResult(**envelope(), cmd_id=cmd["id"], ok=True).model_dump())
        cmd_done = ws.receive_json()
        ws.send_json(CommandResult(**envelope(), cmd_id=cmd_done["id"], ok=True).model_dump())
        assert ws.receive_json()["state"] == "done"

        # Task 2: "Ábrelo" resolves locally using last_file without calling the model!
        ws.send_json(
            TaskStart(
                **envelope(),
                mode="drive",
                text="Ábrelo",
                frame_epoch=1,
                target=target,
            ).model_dump()
        )
        assert ws.receive_json()["state"] == "thinking"
        open_card = ws.receive_json()
        assert open_card["type"] == "confirm_request"
        assert open_card["action"] == 'open_file "nota.md"'
        ws.send_json(ConfirmResponse(**envelope(), request_id=open_card["id"], accepted=True).model_dump())
        open_cmd = ws.receive_json()
        assert open_cmd["line"] == 'open_file "nota.md"'
        ws.send_json(CommandResult(**envelope(), cmd_id=open_cmd["id"], ok=True).model_dump())
        assert ws.receive_json()["state"] == "done"
        assert len(seen_payloads) == 1

        # Task 3: complex request still passes session_references to the model
        ws.send_json(
            TaskStart(
                **envelope(),
                mode="drive",
                text="Resume el texto que hay ahí",
                frame_epoch=1,
                target=target,
            ).model_dump()
        )
        assert ws.receive_json()["state"] == "thinking"
        for _ in range(2):
            c = ws.receive_json()
            ws.send_json(CommandResult(**envelope(), cmd_id=c["id"], ok=True).model_dump())
        assert ws.receive_json()["state"] == "done"
        assert len(seen_payloads) == 2
        assert seen_payloads[1]["session_references"]["last_file"] == "nota.md"
