"""Bounded, in-memory transcription for explicit microphone recordings."""
from __future__ import annotations

import io
import time
import wave

from .real_provider import ProviderConfig, ProviderError, safe_error, sdk

MAX_AUDIO_BYTES = 2 * 1024 * 1024
SPEECH_PROVIDERS = {'OpenAI': 'openai', 'Groq': 'groq', 'API compatible personalizada': 'openai'}


def audio_file(audio: bytes) -> io.BytesIO:
    if not 32 <= len(audio) <= MAX_AUDIO_BYTES:
        raise ProviderError('La grabación está vacía o supera el límite de 2 MB.')
    if audio.startswith(b'\x1a\x45\xdf\xa3'):
        extension = 'webm'
    elif audio.startswith(b'RIFF') and audio[8:12] == b'WAVE':
        extension = 'wav'
    elif audio.startswith(b'OggS'):
        extension = 'ogg'
    elif audio[4:8] == b'ftyp':
        extension = 'm4a'
    else:
        raise ProviderError('Formato de audio no compatible.')
    result = io.BytesIO(audio)
    result.name = f'voice.{extension}'
    return result


def speech_kwargs(config: ProviderConfig) -> dict:
    if config.provider not in SPEECH_PROVIDERS:
        raise ProviderError('Selecciona OpenAI, Groq o un servidor compatible de transcripción.')
    args = {'model': f'{SPEECH_PROVIDERS[config.provider]}/{config.model.strip()}',
            'api_key': config.key.get_secret_value() or 'local-no-key',
            'timeout': 30, 'num_retries': 0, 'no_log': True}
    if config.endpoint:
        args['api_base'] = config.endpoint.rstrip('/')
    return args


async def transcribe(config: ProviderConfig, audio: bytes, *, allow_empty: bool = False, language: str = "es") -> dict:
    start = time.perf_counter()
    recording = audio_file(audio)
    try:
        args = speech_kwargs(config)
        if language != "auto":
            args["language"] = language
        result = await sdk().atranscription(**args, file=recording)
        text = result.get('text', '') if isinstance(result, dict) else getattr(result, 'text', '')
        if not isinstance(text, str) or len(text) > 4096:
            raise ProviderError('La transcripción no es válida o es demasiado larga.')
        text = text.strip()
        if not text and not allow_empty:
            raise ProviderError('No se reconoció voz. Vuelve a intentarlo.')
        return {'ok': True, 'text': text, 'latency_ms': round((time.perf_counter() - start) * 1000)}
    except ProviderError:
        raise
    except Exception as exc:
        raise ProviderError(safe_error(exc)) from None
    finally:
        recording.close()


def test_audio() -> bytes:
    out = io.BytesIO()
    with wave.open(out, 'wb') as wav:
        wav.setnchannels(1)
        wav.setsampwidth(2)
        wav.setframerate(16000)
        wav.writeframes(b'\x00' * 16000)
    return out.getvalue()
