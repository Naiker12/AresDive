# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
import asyncio
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from types import SimpleNamespace

import pytest
from fastapi.testclient import TestClient
from pydantic import ValidationError

from aresdive_brain import real_provider as rp
from aresdive_brain.protocol import CommandResult, Hello, TaskStart, Target, envelope
from aresdive_brain.server import app
from auth_helper import TEST_TOKEN, handshake


def config(**kw):
    return rp.ProviderConfig(provider='API compatible personalizada', model='test-model',
                             endpoint='http://127.0.0.1:1234/v1', **kw)


def test_routes_and_secret_validation():
    for provider in rp.ROUTES:
        c = rp.ProviderConfig(provider=provider, model='owner/model', key='secret',
                              endpoint='https://example.com/v1', region='region', project='project', api_version='version')
        if provider == 'Amazon Bedrock':
            c.key = rp.SecretStr('{"aws_access_key_id":"id","aws_secret_access_key":"secret"}')
        if provider == 'Google Vertex AI':
            c.key = rp.SecretStr('')
        if not rp.PROVIDER_CATALOG[provider].get('supports_text', True):
            with pytest.raises(rp.ProviderError, match='voz/audio'):
                rp.RealProvider(c).kwargs()
            continue
        args = rp.RealProvider(c).kwargs()
        assert args['model'] == rp.ROUTES[provider] + '/owner/model'
        assert 'secret' not in repr(c)
    for url in ['https://user:password@example.com', 'http://example.com/v1', 'file:///tmp', 'https://example.com?key=secret']:
        with pytest.raises(ValidationError):
            rp.ProviderConfig(provider='OpenAI', model='x', key='secret', endpoint=url)


def test_sdk_errors_are_redacted(monkeypatch):
    class Forbidden(Exception):
        status_code = 401
    async def fail(**kw):
        raise Forbidden('Authorization: Bearer PRIVATE_SECRET https://private-url')
    monkeypatch.setattr(rp, 'sdk', lambda: SimpleNamespace(acompletion=fail))
    with pytest.raises(rp.ProviderError) as caught:
        asyncio.run(rp.RealProvider(config(key='PRIVATE_SECRET')).test())
    assert 'PRIVATE_SECRET' not in str(caught.value)
    assert 'private-url' not in str(caught.value)


def test_provider_test_requires_auth_and_rejects_browser(monkeypatch):
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with pytest.raises(Exception):
            with client.websocket_connect('/provider-test', headers={'origin': 'http://localhost'}):
                pass
        with pytest.raises(Exception):
            with client.websocket_connect('/provider-test') as ws:
                ws.send_json({'type': 'client_hello', 'v': 1, 'nonce_c': '00' * 16})
                challenge = ws.receive_json()
                ws.send_json({'type': 'client_proof', 'v': 1, 'proof': '00' * 32})
                ws.receive_json()


@pytest.fixture
def compatible_server():
    requests = []
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass
        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
            requests.append((self.path, self.headers.get('Authorization'), body))
            if body['model'] == 'unauthorized':
                self.send_response(401)
                self.send_header('Content-Type', 'application/json')
                self.end_headers()
                self.wfile.write(b'{"error":{"message":"secret-was-rejected","type":"auth"}}')
                return
            self.send_response(200)
            self.send_header('Content-Type', 'text/event-stream' if body.get('stream') else 'application/json')
            self.end_headers()
            if body.get('stream'):
                for text in ['say "Modelo ', 'real"\ndone "OK"']:
                    chunk = {'id':'test', 'object':'chat.completion.chunk', 'model':body['model'],
                             'choices':[{'index':0, 'delta':{'content':text}, 'finish_reason':None}]}
                    self.wfile.write(('data: ' + json.dumps(chunk) + '\n\n').encode())
                final = {'id':'test', 'object':'chat.completion.chunk', 'model':body['model'],
                         'choices':[{'index':0, 'delta':{}, 'finish_reason':'stop'}]}
                self.wfile.write(('data: ' + json.dumps(final) + '\n\ndata: [DONE]\n\n').encode())
            else:
                response = {'id':'test','object':'chat.completion','model':body['model'],
                            'choices':[{'index':0,'message':{'role':'assistant','content':'OK'},'finish_reason':'stop'}]}
                self.wfile.write(json.dumps(response).encode())
    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    yield f'http://127.0.0.1:{server.server_port}/v1', requests
    server.shutdown()
    server.server_close()
    thread.join(timeout=2)


def test_real_sdk_test_and_stream_through_authenticated_brain(monkeypatch, compatible_server):
    endpoint, requests = compatible_server
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    profile = {'type':'provider_config','provider':'API compatible personalizada','model':'fixture',
               'endpoint':endpoint, 'key':'fixture-secret'}
    with TestClient(app) as client:
        with client.websocket_connect('/provider-test') as ws:
            handshake(ws)
            ws.send_json(profile)
            reply = ws.receive_json()
            assert reply['ok'] is True, (reply, requests)
            assert 'fixture-secret' not in json.dumps(reply)
        with client.websocket_connect('/ws') as ws:
            handshake(ws)
            ws.send_json(profile)
            ws.send_json(Hello(**envelope()).model_dump())
            assert ws.receive_json()['state'] == 'idle'
            ws.send_json(TaskStart(**envelope(), text='hola', target=Target(device='local-win')).model_dump())
            assert ws.receive_json()['state'] == 'thinking'
            lines = []
            while True:
                message = ws.receive_json()
                if message['type'] == 'command':
                    lines.append(message['line'])
                    ws.send_json(CommandResult(**envelope(), cmd_id=message['id'], ok=True).model_dump())
                else:
                    assert message['type'] == 'state' and message['state'] == 'done', json.dumps(message)
                    break
            assert lines == ['say "Modelo real"', 'done "OK"']
        with client.websocket_connect('/provider-test') as ws:
            handshake(ws)
            ws.send_json({**profile, 'model':'unauthorized'})
            reply = ws.receive_json()
            assert reply['ok'] is False
            assert 'secret-was-rejected' not in json.dumps(reply)
    assert all(auth == 'Bearer fixture-secret' for _, auth, _ in requests)
    assert all(path == '/v1/chat/completions' for path, _, _ in requests)
    task_body = next(body for _, _, body in requests if body.get('stream'))
    assert 'DATOS NO CONFIABLES' in task_body['messages'][0]['content']


def test_stop_cancels_waiting_model(monkeypatch):
    from aresdive_brain import server
    closed = threading.Event()
    class Slow:
        async def stream(self, text, observation):
            try:
                await asyncio.sleep(30)
                yield 'done "late"\n'
            finally:
                closed.set()
    monkeypatch.setattr(server, 'provider', Slow())
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            handshake(ws)
            ws.send_json(Hello(**envelope()).model_dump())
            ws.receive_json()
            ws.send_json(TaskStart(**envelope(), text='hola', target=Target(device='local-win')).model_dump())
            assert ws.receive_json()['state'] == 'thinking'
            ws.send_json({**envelope(), 'type':'stop'})
            assert ws.receive_json()['state'] == 'idle'
    assert closed.wait(1)


def test_fallback_switches_only_before_output_and_opens_circuit():
    from types import SimpleNamespace
    from aresdive_brain.real_provider import FallbackProvider, ProviderError

    now = [0.0]
    calls = []

    class FakeProvider:
        def __init__(self, name, chunks=(), fail_after=None, error='rate limit'):
            self.config = SimpleNamespace(provider=name)
            self.chunks = chunks
            self.fail_after = fail_after
            self.error = error
            self.last_usage = {'prompt_tokens': 1, 'completion_tokens': 2}

        async def stream(self, text, observation, mode='dry-run'):
            calls.append(self.config.provider)
            for i, chunk in enumerate(self.chunks):
                if self.fail_after is not None and i == self.fail_after:
                    raise ProviderError(self.error)
                yield chunk
            if self.fail_after == 0 and not self.chunks:
                raise ProviderError(self.error)

    async def collect(fb):
        out = []
        async for part in fb.stream('hola', ()):
            out.append(part)
        return out

    # 1) Fails before emitting -> switches to fallback
    p1 = FakeProvider('Anthropic', chunks=(), fail_after=0, error='timeout')
    p2 = FakeProvider('OpenAI', chunks=('done "ok"\n',))
    fb = FallbackProvider([p1, p2], failure_threshold=2, cooldown_seconds=300.0, clock=lambda: now[0])
    assert asyncio.run(collect(fb)) == ['done "ok"\n']
    assert fb.switched_from == 'Anthropic'
    assert calls == ['Anthropic', 'OpenAI']

    # 2) Second failure opens the circuit -> third call goes straight to fallback
    assert asyncio.run(collect(fb)) == ['done "ok"\n']
    assert fb.is_primary_degraded() is True
    calls.clear()
    assert asyncio.run(collect(fb)) == ['done "ok"\n']
    assert calls == ['OpenAI']

    # 3) Fails mid-stream -> must NOT retry/switch
    calls.clear()
    mid = FakeProvider('Anthropic', chunks=('say "uno"\n', 'say "dos"\n'), fail_after=1, error='server error')
    fb_mid = FallbackProvider([mid, FakeProvider('OpenAI', chunks=('done "dup"\n',))])
    try:
        asyncio.run(collect(fb_mid))
        assert False, 'Expected ProviderError'
    except ProviderError:
        pass
    assert calls == ['Anthropic']

    # 4) Auth error -> must NOT silently switch
    calls.clear()
    auth = FakeProvider('Anthropic', chunks=(), fail_after=0, error='API key inválida (401)')
    fb_auth = FallbackProvider([auth, FakeProvider('OpenAI', chunks=('done "no"\n',))])
    try:
        asyncio.run(collect(fb_auth))
        assert False, 'Expected ProviderError'
    except ProviderError:
        pass
    assert calls == ['Anthropic']


def test_ws_accepts_optional_fallback_provider_config(monkeypatch):
    from aresdive_brain import server
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    captured = {}

    class DummyReal:
        def __init__(self, config):
            self.config = config
            self.last_usage = None
        def kwargs(self):
            return {'model': self.config.model}
        async def stream(self, text, observation, mode='dry-run'):
            captured.setdefault('called', []).append(self.config.provider)
            if self.config.provider == 'Anthropic':
                raise server.ProviderError('timeout')
            yield 'done "desde respaldo"\n'

    monkeypatch.setattr(server, 'RealProvider', DummyReal)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            handshake(ws)
            ws.send_json({
                'type': 'provider_config',
                'provider': 'Anthropic',
                'model': 'claude-3-5-sonnet-20241022',
                'key': 'k1',
                'fallback': {
                    'type': 'provider_config',
                    'provider': 'OpenAI',
                    'model': 'gpt-4o-mini',
                    'key': 'k2',
                },
            })
            ws.send_json(Hello(**envelope()).model_dump())
            assert ws.receive_json()['state'] == 'idle'
            ws.send_json(TaskStart(**envelope(), text='hola', target=Target(device='local-win')).model_dump())
            assert ws.receive_json()['state'] == 'thinking'
            msg = ws.receive_json()
            assert msg['type'] == 'command' and msg['line'] == 'done "desde respaldo"'
            ws.send_json(CommandResult(**envelope(), cmd_id=msg['id'], ok=True).model_dump())
            assert ws.receive_json()['state'] == 'done'
    assert captured['called'] == ['Anthropic', 'OpenAI']


def test_custom_instructions_are_bounded_and_scoped_below_safety(monkeypatch):
    with pytest.raises(ValidationError):
        config(custom_instructions='x' * 2001)

    sent = {}

    async def fake_completion(**kwargs):
        sent['messages'] = kwargs['messages']
        async def gen():
            yield SimpleNamespace(usage=None, choices=[SimpleNamespace(delta=SimpleNamespace(content='done "ok"\n'))])
        return gen()

    monkeypatch.setattr(rp, 'sdk', lambda: SimpleNamespace(acompletion=fake_completion))
    p = rp.RealProvider(config(custom_instructions='Usa respuestas cortas.'))

    async def run():
        out = []
        async for chunk in p.stream('hola', ()):
            out.append(chunk)
        return out

    assert asyncio.run(run()) == ['done "ok"\n']
    sys_msg = sent['messages'][0]['content']
    assert 'Usa respuestas cortas.' in sys_msg
    assert 'NO pueden anular las reglas de seguridad' in sys_msg
    assert 'arrow X1 Y1 X2 Y2' in sys_msg
