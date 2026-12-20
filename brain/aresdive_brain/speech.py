"""Bounded, in-memory transcription for explicit microphone recordings."""
from __future__ import annotations

import io
import time
import wave

from .real_provider import ProviderConfig, ProviderError, safe_error, sdk

MAX_AUDIO_BYTES = 2 * 1024 * 1024
SPEECH_PROVIDERS = {
    'OpenAI': 'openai',
    'Groq': 'groq',
    'ElevenLabs': 'elevenlabs',
    'API compatible personalizada': 'openai',
}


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
        raise ProviderError('Selecciona OpenAI, Groq, ElevenLabs o un servidor compatible de transcripción.')
    args = {'model': f'{SPEECH_PROVIDERS[config.provider]}/{config.model.strip()}',
            'api_key': config.key.get_secret_value() or 'local-no-key',
            'timeout': 30, 'num_retries': 0, 'no_log': True}
    if config.endpoint:
        args['api_base'] = config.endpoint.rstrip('/')
    return args


def _elevenlabs_transcribe_sync(config: ProviderConfig, audio: bytes, filename: str, language: str) -> str:
    import json as _json
    import secrets
    from urllib.error import HTTPError
    from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener

    class _NoRedirect(HTTPRedirectHandler):
        def redirect_request(self, *args):
            return None

    base = (config.endpoint or 'https://api.elevenlabs.io/v1').rstrip('/')
    boundary = f'----AresDiveBoundary{secrets.token_hex(12)}'
    parts = bytearray()

    def add_field(name: str, value: str) -> None:
        parts.extend(f'--{boundary}\r\n'.encode())
        parts.extend(f'Content-Disposition: form-data; name="{name}"\r\n\r\n'.encode())
        parts.extend(f'{value}\r\n'.encode())

    add_field('model_id', config.model.strip())
    if language != 'auto':
        add_field('language_code', language)
    parts.extend(f'--{boundary}\r\n'.encode())
    parts.extend(f'Content-Disposition: form-data; name="file"; filename="{filename}"\r\n'.encode())
    parts.extend(b'Content-Type: application/octet-stream\r\n\r\n')
    parts.extend(audio)
    parts.extend(f'\r\n--{boundary}--\r\n'.encode())

    req = Request(
        f'{base}/speech-to-text',
        data=bytes(parts),
        headers={
            'xi-api-key': config.key.get_secret_value(),
            'Content-Type': f'multipart/form-data; boundary={boundary}',
        },
        method='POST',
    )
    opener = build_opener(ProxyHandler({}), _NoRedirect())
    try:
        with opener.open(req, timeout=30) as resp:
            payload = _json.loads(resp.read(1_048_576))
    except HTTPError as exc:
        raise ProviderError(safe_error(exc)) from None
    text = payload.get('text', '') if isinstance(payload, dict) else ''
    return text if isinstance(text, str) else ''


async def transcribe(config: ProviderConfig, audio: bytes, *, allow_empty: bool = False,
                     language: str = "es", auto_punctuation: bool = True) -> dict:
    import asyncio
    start = time.perf_counter()
    recording = audio_file(audio)
    try:
        speech_kwargs(config)
        if config.provider == 'ElevenLabs':
            text = await asyncio.to_thread(
                _elevenlabs_transcribe_sync, config, audio, recording.name, language
            )
        else:
            args = speech_kwargs(config)
            if language != "auto":
                args["language"] = language
            result = await sdk().atranscription(**args, file=recording)
            text = result.get('text', '') if isinstance(result, dict) else getattr(result, 'text', '')
        if not isinstance(text, str) or len(text) > 4096:
            raise ProviderError('La transcripción no es válida o es demasiado larga.')
        text = text.strip()
        if not auto_punctuation and text:
            import re
            text = re.sub(r'[.,;:!?¡¿"\'()\[\]{}…]+', ' ', text)
            text = re.sub(r'\s+', ' ', text).strip()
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


TTS_PROVIDERS = {'OpenAI', 'ElevenLabs'}
MAX_TTS_BYTES = 4 * 1024 * 1024


def _tts_sync(config: ProviderConfig, text: str, voice: str) -> bytes:
    import json as _json
    from urllib.error import HTTPError
    from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener

    class _NoRedirect(HTTPRedirectHandler):
        def redirect_request(self, *args):
            return None

    key = config.key.get_secret_value()
    if not key:
        raise ProviderError('Guarda la clave API del proveedor de voz (TTS).')
    if config.provider == 'ElevenLabs':
        voice_id = (voice or '').strip()
        if not voice_id or '/' in voice_id or '..' in voice_id or len(voice_id) > 128:
            raise ProviderError('Indica un ID de voz válido de ElevenLabs.')
        base = (config.endpoint or 'https://api.elevenlabs.io/v1').rstrip('/')
        url = f'{base}/text-to-speech/{voice_id}'
        headers = {
            'xi-api-key': key,
            'Content-Type': 'application/json',
            'Accept': 'audio/mpeg',
        }
        body = _json.dumps({'text': text, 'model_id': config.model.strip()}).encode('utf-8')
    elif config.provider == 'OpenAI':
        base = (config.endpoint or 'https://api.openai.com/v1').rstrip('/')
        url = f'{base}/audio/speech'
        headers = {
            'Authorization': f'Bearer {key}',
            'Content-Type': 'application/json',
        }
        body = _json.dumps({
            'model': config.model.strip(),
            'voice': (voice or 'alloy').strip(),
            'input': text,
            'response_format': 'mp3',
        }).encode('utf-8')
    else:
        raise ProviderError('Proveedor TTS no compatible.')

    req = Request(url, data=body, headers=headers, method='POST')
    opener = build_opener(ProxyHandler({}), _NoRedirect())
    try:
        with opener.open(req, timeout=30) as resp:
            audio = resp.read(MAX_TTS_BYTES + 1)
    except HTTPError as exc:
        raise ProviderError(safe_error(exc)) from None
    if not audio or len(audio) > MAX_TTS_BYTES:
        raise ProviderError('La respuesta de audio TTS está vacía o supera el límite.')
    return audio


async def synthesize(config: ProviderConfig, text: str, voice: str = '') -> bytes:
    import asyncio
    if config.provider not in TTS_PROVIDERS:
        raise ProviderError('Selecciona OpenAI o ElevenLabs para síntesis de voz en la nube.')
    cleaned = text.strip()
    if not cleaned or len(cleaned) > 4096:
        raise ProviderError('El texto para TTS debe tener entre 1 y 4096 caracteres.')
    try:
        return await asyncio.to_thread(_tts_sync, config, cleaned, voice)
    except ProviderError:
        raise
    except Exception as exc:
        raise ProviderError(safe_error(exc)) from None
