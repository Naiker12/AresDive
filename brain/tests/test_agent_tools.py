# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Tests for Phase 2 agent module, grammar extensions, and tiered risk policy."""
import pytest

from aresdive_brain.agent import (
    AGENT_SYSTEM_PROMPT,
    EXECUTE_BATCH_TOOL,
    SUPPORTED_OPS,
    batch_action_to_line,
    check_expect,
    search_terms,
    validate_url,
)
from aresdive_brain.grammar import InvalidCommand, parse_line
from aresdive_brain.policy import Decision, Risk, evaluate, normalize
from aresdive_brain.protocol import ObservedElement, Target


def test_execute_batch_tool_schema():
    fn = EXECUTE_BATCH_TOOL["function"]
    assert fn["name"] == "execute_batch"
    ops = set(fn["parameters"]["properties"]["actions"]["items"]["properties"]["op"]["enum"])
    assert ops == SUPPORTED_OPS
    assert "open_app" in ops and "open_url" in ops
    assert "execute_batch" in AGENT_SYSTEM_PROMPT


def test_validate_url():
    assert validate_url("https://www.youtube.com/watch?v=123")
    assert validate_url("http://localhost:3000")
    assert not validate_url("file:///C:/Windows/System32/cmd.exe")
    assert not validate_url("javascript:alert(1)")
    assert not validate_url("https://user:pass@example.com")
    assert not validate_url("not a url")


def test_batch_action_to_line():
    assert batch_action_to_line({"op": "open_app", "app": "Notepad"}) == 'open_app "Notepad"'
    assert batch_action_to_line({"op": "open_url", "url": "https://example.com"}) == 'open_url "https://example.com"'
    assert batch_action_to_line({"op": "click", "x": 10, "y": 20}) == "click 10 20"
    assert batch_action_to_line({"op": "double_click", "x": 10, "y": 20}) == "double 10 20"
    assert batch_action_to_line({"op": "right_click", "x": 10, "y": 20}) == "click 10 20 right"
    assert batch_action_to_line({"op": "drag", "x": 1, "y": 2, "x2": 3, "y2": 4}) == "drag 1 2 3 4"
    assert batch_action_to_line({"op": "scroll", "x": 10, "y": 20, "dx": 0, "dy": -5}) == "scroll 10 20 0 -5"
    assert batch_action_to_line({"op": "type_text", "text": "hola"}) == 'type "hola"'
    assert batch_action_to_line({"op": "hotkey", "keys": "alt+tab"}) == "press ALT+TAB"
    assert batch_action_to_line({"op": "ui_press", "id": 7}) == "press #7"
    assert batch_action_to_line({"op": "ui_set_value", "id": 3, "text": "ok"}) == 'type #3 "ok"'
    assert batch_action_to_line({"op": "wait_for", "ms": 250}) == "wait 250"
    with pytest.raises(ValueError):
        batch_action_to_line({"op": "open_url", "url": "file:///etc/passwd"})


def test_grammar_open_app_and_open_url():
    assert parse_line('open_app "Bloc de notas"') == ("open_app", "Bloc de notas")
    assert parse_line('open_url "https://youtube.com"') == ("open_url", "https://youtube.com")
    with pytest.raises(InvalidCommand):
        parse_line('open_url "javascript:alert(1)"')


def test_tiered_risk_policy():
    target = Target(device="local-win", app="notepad.exe", window="Sin título")
    v_read = evaluate(normalize('say "Listo"', target), "hola")
    assert v_read.risk == Risk.R0 and v_read.decision == Decision.ALLOW

    v_rev = evaluate(normalize('open_app "Notepad"', target), "abre el bloc de notas")
    assert v_rev.risk == Risk.R1 and v_rev.decision == Decision.ALLOW

    v_url = evaluate(normalize('open_url "https://youtube.com"', target), "abre youtube")
    assert v_url.risk == Risk.R1 and v_url.decision == Decision.ALLOW

    v_scroll = evaluate(normalize("scroll 100 100 0 -3", target), "baja un poco")
    assert v_scroll.risk == Risk.R1 and v_scroll.decision == Decision.ALLOW

    v_mod = evaluate(normalize("click 100 200", target), "selecciona el menú")
    assert v_mod.risk == Risk.R2 and v_mod.decision == Decision.CONFIRM

    v_sens = evaluate(normalize("click 100 200", target), "envía este correo")
    assert v_sens.risk == Risk.R3 and v_sens.decision == Decision.CONFIRM

    v_deny = evaluate(normalize("run_program cmd", target), "ejecuta cmd")
    assert v_deny.decision == Decision.DENY


def test_check_expect_and_search_terms():
    obs = [ObservedElement(id=1, name="Guardado correctamente - Bloc de notas", control_type=50020)]
    ok, msg = check_expect("Guardado correctamente", obs)
    assert ok and "Guardado correctamente" in msg
    ok2, msg2 = check_expect("Archivo borrado", obs)
    assert not ok2 and "Archivo borrado" in msg2
    assert search_terms("one two three four five six") == [
        "one two three four five six",
        "one two three four",
    ]
