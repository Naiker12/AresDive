# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Tests for model_catalog.py HTTP error classification, User-Agent, retry, and secret scrubbing."""
from __future__ import annotations

import importlib.util
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

MODULE_PATH = Path(__file__).resolve().parents[2] / 'apps/windows/src-tauri/src/model_catalog.py'
_SPEC = importlib.util.spec_from_file_location('model_catalog', MODULE_PATH)
assert _SPEC and _SPEC.loader
mc = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(mc)


def _serve(handler_fn):
    seen_ua = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            seen_ua.append(self.headers.get('User-Agent', ''))
            status, ctype, body = handler_fn(self.path, self.headers)
            self.send_response(status)
            self.send_header('Content-Type', ctype)
            self.end_headers()
            self.wfile.write(body)

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return f'http://127.0.0.1:{server.server_port}', seen_ua, server, thread


def _call(base, provider='OpenAI', key='SUPER_SECRET_KEY_12345'):
    return mc.run_discovery({
        'provider': provider,
        'endpoint': base + '/v1',
        'default': base + '/v1',
        'region': '',
        'project': '',
        'key': key,
    })


def test_sends_custom_user_agent_and_lists_models():
    url, uas, srv, th = _serve(lambda p, h: (200, 'application/json', json.dumps({'data': [{'id': 'm-1'}, {'id': 'm-2'}]}).encode()))
    try:
        res = _call(url)
        assert res == {'models': ['m-1', 'm-2']}
        assert uas and uas[0].startswith('AresDive/')
    finally:
        srv.shutdown(); srv.server_close(); th.join(timeout=2)


def test_classifies_401_invalid_key_without_echoing_secret():
    secret = 'SUPER_SECRET_KEY_12345'
    body = json.dumps({'error': {'message': f'invalid api key {secret}'}}).encode()
    url, _, srv, th = _serve(lambda p, h: (401, 'application/json', body))
    try:
        res = _call(url, key=secret)
        assert res['code'] == 'invalid_key'
        assert secret not in res['error']
    finally:
        srv.shutdown(); srv.server_close(); th.join(timeout=2)


def test_classifies_403_missing_scope_and_401_missing_permission():
    body_403 = json.dumps({'error': {'message': 'Missing permission models_read'}}).encode()
    url, _, srv, th = _serve(lambda p, h: (403, 'application/json', body_403))
    try:
        res = _call(url)
        assert res['code'] == 'missing_scope'
    finally:
        srv.shutdown(); srv.server_close(); th.join(timeout=2)

    body_401 = json.dumps({'detail': {'status': 'missing_permissions', 'message': 'Key lacks models_read permission'}}).encode()
    url, _, srv, th = _serve(lambda p, h: (401, 'application/json', body_401))
    try:
        res = _call(url, provider='OpenAI')
        assert res['code'] == 'missing_scope'
    finally:
        srv.shutdown(); srv.server_close(); th.join(timeout=2)


def test_classifies_403_cloudflare_html_as_blocked():
    html = b'<html><body>error code: 1010 Cloudflare</body></html>'
    url, _, srv, th = _serve(lambda p, h: (403, 'text/html', html))
    try:
        res = _call(url, provider='Groq')
        assert res['code'] == 'blocked'
        assert 'no significa' in res['error']
    finally:
        srv.shutdown(); srv.server_close(); th.join(timeout=2)


def test_classifies_404_429_and_non_json():
    for status, expected in [(404, 'no_catalog'), (429, 'rate_limited')]:
        url, _, srv, th = _serve(lambda p, h, s=status: (s, 'application/json', b'{}'))
        try:
            assert _call(url)['code'] == expected
        finally:
            srv.shutdown(); srv.server_close(); th.join(timeout=2)

    url, _, srv, th = _serve(lambda p, h: (200, 'text/plain', b'not json'))
    try:
        assert _call(url)['code'] == 'no_catalog'
    finally:
        srv.shutdown(); srv.server_close(); th.join(timeout=2)


def test_retries_once_on_500():
    attempts = [0]

    def handler(p, h):
        attempts[0] += 1
        if attempts[0] == 1:
            return 500, 'application/json', b'{}'
        return 200, 'application/json', json.dumps({'data': [{'id': 'ok'}]}).encode()

    url, _, srv, th = _serve(handler)
    try:
        assert _call(url) == {'models': ['ok']}
        assert attempts[0] == 2
    finally:
        srv.shutdown(); srv.server_close(); th.join(timeout=2)
