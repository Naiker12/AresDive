"""Tests for ported Benson core helpers: StreamingActionScanner, PausePolicy, TurnBudget."""
from aresdive_brain.agent import (
    BatchStreamProcessor,
    EXPIRY_SECONDS,
    PAUSED_STATUS_LABEL,
    RESUME_NOTE,
    StreamingActionScanner,
    estimated_image_tokens,
    is_pure_non_visual,
    is_resume_command,
    turn_wants_screenshot,
)
from aresdive_brain.budget import BASE_TURNS, HARD_CAP_TURNS, next_turn_limit, should_extend_turns
from aresdive_brain.protocol import ObservedElement


def test_batch_stream_processor_emits_and_verifies_expect():
    proc = BatchStreamProcessor()
    seen: list[str] = []
    assert proc.feed('{"say":"Abriendo","actions":[', seen.append) == []
    emitted = proc.feed('{"op":"open_app","app":"Notepad"},', seen.append)
    assert emitted == ['open_app "Notepad"']
    emitted2 = proc.feed('{"op":"type_text","text":"hola"}],', seen.append)
    assert emitted2 == ['type "hola"']
    proc.feed('"done":true,"expect":"Sin título"}', seen.append)
    assert seen == ['open_app "Notepad"', 'type "hola"']

    obs_ok = [ObservedElement(id=1, name="Sin título - Bloc de notas", control_type=50020)]
    res_ok = proc.finalize(obs_ok)
    assert res_ok.done and res_ok.say == "Abriendo" and res_ok.verified is True

    res_fail = proc.finalize([ObservedElement(id=1, name="Otra ventana", control_type=50020)])
    assert res_fail.verified is False and "Sin título" in res_fail.verify_reason


def test_screenshot_policy():
    assert is_pure_non_visual("hola")
    assert is_pure_non_visual("qué hora es")
    assert not is_pure_non_visual("mira qué hay en pantalla")
    assert not is_pure_non_visual("hola, resume esta imagen")
    assert not turn_wants_screenshot("hola")
    assert turn_wants_screenshot("hola", forced=True)
    assert turn_wants_screenshot("haz clic en aceptar")
    assert estimated_image_tokens(280, 280) == 100
    assert estimated_image_tokens(0, 100) == 0


def test_streaming_action_scanner_emits_each_object_incrementally():
    scanner = StreamingActionScanner()
    emitted: list[dict] = []
    chunks = [
        '{"say":"Voy","actions":[',
        '{"op":"open_app","app":"Notepad"},',
        '{"op":"type_text","text":"hola {mundo}"}',
        '],"done":true}',
    ]
    scanner.feed(chunks[0], emitted.append)
    assert emitted == []
    scanner.feed(chunks[1], emitted.append)
    assert emitted == [{"op": "open_app", "app": "Notepad"}]
    scanner.feed(chunks[2], emitted.append)
    assert len(emitted) == 2
    assert emitted[1] == {"op": "type_text", "text": "hola {mundo}"}
    scanner.feed(chunks[3], emitted.append)
    assert scanner.emitted_count == 2
    assert not scanner.failed


def test_streaming_action_scanner_halts_on_invalid_json():
    scanner = StreamingActionScanner()
    emitted: list[dict] = []
    scanner.feed('{"actions":[{bad json},{"op":"wait_for","ms":10}]}', emitted.append)
    assert scanner.failed
    assert emitted == []


def test_pause_policy_recognizes_spanish_and_english_resume():
    assert EXPIRY_SECONDS == 300.0
    assert PAUSED_STATUS_LABEL
    assert RESUME_NOTE
    for phrase in ("continúa", "ok por favor sigue", "Continue", "hey ares resume", "dale"):
        assert is_resume_command(phrase), f"should match {phrase}"
    for phrase in ("", "borra todo ahora", "abre youtube y busca música relajante para dormir"):
        assert not is_resume_command(phrase), f"should not match {phrase}"


def test_adaptive_turn_budget():
    assert BASE_TURNS == 30 and HARD_CAP_TURNS == 60
    assert should_extend_turns(30, 30, ["step 1", "step 2", "step 3"])
    assert not should_extend_turns(30, 30, ["same", "same", "same"])
    assert not should_extend_turns(30, 30, ["a", "b", "c"], consecutive_failures=2)
    assert not should_extend_turns(60, 60, ["a", "b", "c"])
    assert next_turn_limit(30) == 40
    assert next_turn_limit(55) == 60


def test_real_provider_stream_batch_emits_lines_from_tool_deltas(monkeypatch):
    import asyncio
    from types import SimpleNamespace
    from pydantic import SecretStr
    import aresdive_brain.real_provider as rp

    chunks = [
        '{"say":"Voy","actions":[',
        '{"op":"open_app","app":"Notepad"},',
        '{"op":"type_text","text":"hola"}],',
        '"done":true,"expect":"Sin título"}',
    ]

    async def fake_acompletion(**kwargs):
        assert kwargs["tools"][0]["function"]["name"] == "execute_batch"

        async def gen():
            for delta in chunks:
                tc = SimpleNamespace(function=SimpleNamespace(arguments=delta))
                yield SimpleNamespace(
                    usage=None,
                    choices=[SimpleNamespace(delta=SimpleNamespace(tool_calls=[tc]))],
                )
            yield SimpleNamespace(
                usage=SimpleNamespace(prompt_tokens=12, completion_tokens=8),
                choices=[],
            )

        return gen()

    monkeypatch.setattr(rp, "sdk", lambda: SimpleNamespace(acompletion=fake_acompletion))
    cfg = rp.ProviderConfig(provider="OpenAI", model="gpt-4o-mini", key=SecretStr("sk-test"))
    provider = rp.RealProvider(cfg)
    obs = (ObservedElement(id=1, name="Sin título - Bloc de notas", control_type=50020),)

    async def collect():
        return [line async for line in provider.stream_batch("abre bloc y escribe hola", obs)]

    out = asyncio.run(collect())
    assert out == ['open_app "Notepad"\n', 'type "hola"\n', 'say "Voy"\n', 'done "Voy"\n']
    assert provider.last_usage == {"prompt_tokens": 12, "completion_tokens": 8}
