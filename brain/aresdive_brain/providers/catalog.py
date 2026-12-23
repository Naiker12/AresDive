# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Single source of truth for supported provider metadata."""
# Single source of truth for provider routing, metadata, and UI catalog.
# Adding a new provider only requires adding an entry here and re-running
# `python tools/generate_protocol.py`.
PROVIDER_CATALOG: dict[str, dict] = {'OpenAI': {'route': 'openai',
            'default_url': 'https://api.openai.com/v1',
            'portal_url': 'https://platform.openai.com/api-keys',
            'portal_label': '',
            'local': False,
            'external_auth': False,
            'supports_text': True,
            'supports_voice': True,
            'supports_tts': True},
 'Anthropic': {'route': 'anthropic',
               'default_url': 'https://api.anthropic.com',
               'portal_url': 'https://console.anthropic.com/settings/keys',
               'portal_label': '',
               'local': False,
               'external_auth': False,
               'supports_voice': False},
 'Google Gemini': {'route': 'gemini',
                   'default_url': 'https://generativelanguage.googleapis.com',
                   'portal_url': 'https://aistudio.google.com/apikey',
                   'portal_label': '',
                   'local': False,
                   'external_auth': False,
                   'supports_voice': False},
 'OpenRouter': {'route': 'openrouter',
                'default_url': 'https://openrouter.ai/api/v1',
                'portal_url': 'https://openrouter.ai/settings/keys',
                'portal_label': '',
                'local': False,
                'external_auth': False,
                'supports_voice': False},
 'Groq': {'route': 'groq',
          'default_url': 'https://api.groq.com/openai/v1',
          'portal_url': 'https://console.groq.com/keys',
          'portal_label': '',
          'local': False,
          'external_auth': False,
          'supports_voice': True},
 'Ollama': {'route': 'ollama_chat',
            'default_url': 'http://127.0.0.1:11434',
            'portal_url': 'https://docs.ollama.com/api/authentication',
            'portal_label': 'Acceso local',
            'local': True,
            'external_auth': True,
            'supports_voice': False},
 'LM Studio': {'route': 'openai',
               'default_url': 'http://127.0.0.1:1234/v1',
               'portal_url': 'https://lmstudio.ai/docs/developer/core/authentication',
               'portal_label': 'Acceso local',
               'local': True,
               'external_auth': True,
               'supports_voice': False},
 'API compatible personalizada': {'route': 'openai',
                                  'default_url': '',
                                  'portal_url': '',
                                  'portal_label': '',
                                  'local': False,
                                  'external_auth': True,
                                  'supports_text': True,
                                  'supports_voice': True,
                                  'supports_tts': False}}

# Curated, non-binding model suggestions used only as chips/fallback when live discovery fails.
CATALOG_DATE = '2026-12'
_SUGGESTED_MODELS: dict[str, dict[str, list[str]]] = {'OpenAI': {'text': ['gpt-4o-mini', 'gpt-4o', 'gpt-4.1-mini'],
            'stt': ['whisper-1', 'gpt-4o-mini-transcribe', 'gpt-4o-transcribe'],
            'tts': ['gpt-4o-mini-tts', 'tts-1']},
 'Groq': {'text': ['llama-3.3-70b-versatile', 'llama-3.1-8b-instant'],
          'stt': ['whisper-large-v3-turbo', 'whisper-large-v3'],
          'tts': []},
 'Anthropic': {'text': ['claude-3-5-sonnet-latest', 'claude-3-5-haiku-latest'],
               'stt': [],
               'tts': []},
 'Google Gemini': {'text': ['gemini-2.5-flash', 'gemini-2.5-pro', 'gemini-2.5-flash-lite'],
                   'stt': [],
                   'tts': []}}

# Ensure every entry explicitly declares text/voice/tts capabilities & suggested models.
for _name, _meta in PROVIDER_CATALOG.items():
    _meta.setdefault('supports_text', True)
    _meta.setdefault('supports_voice', False)
    _meta.setdefault('supports_tts', False)
    _meta['suggested_models'] = _SUGGESTED_MODELS.get(_name, {'text': [], 'stt': [], 'tts': []})
    _meta['catalog_date'] = CATALOG_DATE

ROUTES = {name: meta['route'] for name, meta in PROVIDER_CATALOG.items()}
LOCAL = {name for name, meta in PROVIDER_CATALOG.items() if meta['local']}
DEFAULT_URLS = {name: meta['default_url'] for name, meta in PROVIDER_CATALOG.items() if meta['local']}

