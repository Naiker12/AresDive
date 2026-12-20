import asyncio
from types import SimpleNamespace

from fastapi.testclient import TestClient

from aresdive_brain import real_provider, server, speech
from aresdive_brain.server import app


def voice_config(**updates):
    return {
        "type": "provider_config",
        "provider": "OpenAI",
        "model": "whisper-1",
        "key": "fixture-secret",
        **updates,
    }


def test_audio_is_bounded_and_uses_a_supported_extension():
    for signature, extension in ((b"\x1a\x45\xdf\xa3", "webm"), (b"OggS", "ogg"),
                                 (b"RIFF\x00\x00\x00\x00WAVE", "wav"),
                                 (b"\x00\x00\x00\x18ftyp", "m4a")):
        recording = speech.audio_file(signature + b"\x00" * 40)
        assert recording.name == f"voice.{extension}"
        recording.close()
    for audio in (b"", b"short", b"unsupported-format" * 3):
        try:
            speech.audio_file(audio)
        except real_provider.ProviderError:
            pass
        else:
            raise AssertionError("invalid audio was accepted")


def test_transcription_routes_to_the_selected_real_engine(monkeypatch):
    calls = []

    async def transcribe(**kwargs):
        calls.append(kwargs)
        return SimpleNamespace(text="  abre la configuración  ")

    monkeypatch.setattr(speech, "sdk", lambda: SimpleNamespace(atranscription=transcribe))
    config = real_provider.ProviderConfig(**voice_config())
    result = asyncio.run(speech.transcribe(config, speech.test_audio()))
    assert result["text"] == "abre la configuración"
    assert calls[0]["model"] == "openai/whisper-1"
    assert calls[0]["language"] == "es"
    assert calls[0]["file"].name == "voice.wav"
    assert calls[0]["api_key"] == "fixture-secret"
    asyncio.run(speech.transcribe(config, speech.test_audio(), language="auto"))
    assert "language" not in calls[-1]


def test_authenticated_brain_transcribes_audio_and_keeps_test_response_small(monkeypatch):
    monkeypatch.setenv("ARESDIVE_TOKEN", "test-token")

    def speech_options(config):
        return {"provider": config.provider, "model": config.model}

    async def transcribe(config, audio, *, allow_empty=False, language="es"):
        assert language in ("es", "en", "auto")
        assert len(audio) >= 32
        return {"ok": True, "text": "abre la configuración", "latency_ms": 7}

    monkeypatch.setattr(server, "speech_kwargs", speech_options)
    monkeypatch.setattr(server, "transcribe", transcribe)
    headers = {"Authorization": "Bearer test-token"}
    with TestClient(app) as client:
        with client.websocket_connect("/transcribe", headers=headers) as ws:
            ws.send_json(voice_config())
            ws.send_bytes(speech.test_audio())
            assert ws.receive_json() == {"ok": True, "text": "abre la configuración", "latency_ms": 7}
        with client.websocket_connect("/speech-test", headers=headers) as ws:
            ws.send_json(voice_config())
            result = ws.receive_json()
            assert result == {"ok": True, "latency_ms": 7}
        try:
            with client.websocket_connect("/transcribe", headers={}):
                pass
        except Exception:
            pass
        else:
            raise AssertionError("unauthenticated transcription was accepted")
