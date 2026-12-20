import asyncio
from types import SimpleNamespace

from fastapi.testclient import TestClient

from aresdive_brain import real_provider, server, speech
from aresdive_brain.server import app
from auth_helper import TEST_TOKEN, handshake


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
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)

    def speech_options(config):
        return {"provider": config.provider, "model": config.model}

    async def transcribe(config, audio, *, allow_empty=False, language="es"):
        assert language in ("es", "en", "auto")
        assert len(audio) >= 32
        return {"ok": True, "text": "abre la configuración", "latency_ms": 7}

    monkeypatch.setattr(server, "speech_kwargs", speech_options)
    monkeypatch.setattr(server, "transcribe", transcribe)
    with TestClient(app) as client:
        with client.websocket_connect("/transcribe") as ws:
            handshake(ws)
            ws.send_json(voice_config())
            ws.send_bytes(speech.test_audio())
            assert ws.receive_json() == {"ok": True, "text": "abre la configuración", "latency_ms": 7}
        with client.websocket_connect("/speech-test") as ws:
            handshake(ws)
            ws.send_json(voice_config())
            result = ws.receive_json()
            assert result == {"ok": True, "latency_ms": 7}
        try:
            with client.websocket_connect("/transcribe") as ws:
                ws.send_json(voice_config())
                ws.receive_json()
        except Exception:
            pass
        else:
            raise AssertionError("unauthenticated transcription was accepted")


def test_elevenlabs_catalog_and_capability_guards():
    from aresdive_brain.real_provider import PROVIDER_CATALOG, ProviderConfig, ProviderError, RealProvider
    meta = PROVIDER_CATALOG["ElevenLabs"]
    assert meta["supports_voice"] is True
    assert meta["supports_tts"] is True
    assert meta["supports_text"] is False
    cfg = ProviderConfig(provider="ElevenLabs", model="scribe_v1", key="el-fixture-key")
    assert speech.speech_kwargs(cfg)["model"] == "elevenlabs/scribe_v1"
    try:
        RealProvider(cfg).kwargs()
    except ProviderError as exc:
        assert "voz/audio" in str(exc)
    else:
        raise AssertionError("voice-only provider should not be allowed for text planning")


def test_segmenter_style_pcm16_16khz_mono_wav_is_accepted():
    import io
    import wave

    buf = io.BytesIO()
    with wave.open(buf, "wb") as wav_file:
        wav_file.setnchannels(1)
        wav_file.setsampwidth(2)
        wav_file.setframerate(16000)
        # 0.5 s of silence matching PhraseSegmenter output format
        wav_file.writeframes(b"\x00\x00" * 8000)
    data = buf.getvalue()
    assert len(data) <= 2 * 1024 * 1024
    recording = speech.audio_file(data)
    assert recording.name == "voice.wav"
    recording.close()


def test_tts_endpoint_requires_auth_and_returns_binary_audio(monkeypatch):
    monkeypatch.setenv("ARESDIVE_TOKEN", TEST_TOKEN)

    async def fake_synth(config, text, voice=""):
        assert config.provider == "ElevenLabs"
        assert text == "Hola mundo"
        assert voice == "voice_abc"
        return b"ID3fake-mp3-bytes"

    monkeypatch.setattr(server, "synthesize", fake_synth)
    with TestClient(app) as client:
        with client.websocket_connect("/tts") as ws:
            handshake(ws)
            ws.send_json({
                "type": "provider_config",
                "provider": "ElevenLabs",
                "model": "eleven_flash_v2_5",
                "key": "el-fixture-key",
                "text": "Hola mundo",
                "voice": "voice_abc",
            })
            assert ws.receive_bytes() == b"ID3fake-mp3-bytes"
        try:
            with client.websocket_connect("/tts") as ws:
                ws.send_json({"type": "provider_config", "provider": "ElevenLabs", "model": "x", "text": "hi"})
                ws.receive_json()
        except Exception:
            pass
        else:
            raise AssertionError("unauthenticated TTS request was accepted")
