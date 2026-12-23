# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Tests for mutual HMAC-SHA256 authentication between client and brain."""
from __future__ import annotations

import json
import os
import pytest
from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect
from aresdive_brain.auth import NONCE_BYTES, PROTOCOL_VERSION, proof, token_valid, verify_proof
from aresdive_brain.protocol import Hello, envelope
from aresdive_brain.server import app
from auth_helper import TEST_TOKEN


def test_short_token_rejected():
    assert not token_valid('')
    assert not token_valid('test-token')
    assert not token_valid('x' * 31)
    assert token_valid('x' * 32)
    assert token_valid(TEST_TOKEN)


def test_proof_is_role_bound_and_rejects_wrong_token():
    nonce = os.urandom(NONCE_BYTES)
    brain_p = proof(TEST_TOKEN, nonce, b'brain')
    client_p = proof(TEST_TOKEN, nonce, b'client')
    assert brain_p != client_p
    assert verify_proof(TEST_TOKEN, nonce, b'brain', brain_p)
    assert not verify_proof(TEST_TOKEN, nonce, b'client', brain_p)
    assert not verify_proof('b' * 64, nonce, b'brain', brain_p)
    assert not verify_proof(TEST_TOKEN, nonce, b'brain', '0' * 64)


def test_server_rejects_short_token_on_ws(monkeypatch):
    monkeypatch.setenv('ARESDIVE_TOKEN', 'short')
    with TestClient(app) as client:
        with pytest.raises(WebSocketDisconnect):
            with client.websocket_connect('/ws'):
                pass


def test_server_rejects_wrong_client_proof(monkeypatch):
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            nonce_c = os.urandom(NONCE_BYTES)
            ws.send_json({'type': 'client_hello', 'v': PROTOCOL_VERSION, 'nonce_c': nonce_c.hex()})
            challenge = ws.receive_json()
            assert challenge['type'] == 'brain_proof'
            nonce_b = bytes.fromhex(challenge['nonce_b'])
            # Send a proof computed with the wrong token
            ws.send_json({
                'type': 'client_proof',
                'v': PROTOCOL_VERSION,
                'proof': proof('b' * 64, nonce_b, b'client'),
            })
            with pytest.raises(WebSocketDisconnect):
                ws.receive_json()


def test_server_rejects_reflected_role_proof(monkeypatch):
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            nonce_c = os.urandom(NONCE_BYTES)
            ws.send_json({'type': 'client_hello', 'v': PROTOCOL_VERSION, 'nonce_c': nonce_c.hex()})
            challenge = ws.receive_json()
            nonce_b = bytes.fromhex(challenge['nonce_b'])
            # Send brain-role proof instead of client-role proof (reflection attack)
            ws.send_json({
                'type': 'client_proof',
                'v': PROTOCOL_VERSION,
                'proof': proof(TEST_TOKEN, nonce_b, b'brain'),
            })
            with pytest.raises(WebSocketDisconnect):
                ws.receive_json()


def test_token_never_appears_in_handshake_messages(monkeypatch):
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            nonce_c = os.urandom(NONCE_BYTES)
            hello = {'type': 'client_hello', 'v': PROTOCOL_VERSION, 'nonce_c': nonce_c.hex()}
            assert TEST_TOKEN not in json.dumps(hello)
            ws.send_json(hello)
            challenge = ws.receive_json()
            assert TEST_TOKEN not in json.dumps(challenge)
            nonce_b = bytes.fromhex(challenge['nonce_b'])
            client_proof = {
                'type': 'client_proof',
                'v': PROTOCOL_VERSION,
                'proof': proof(TEST_TOKEN, nonce_b, b'client'),
            }
            assert TEST_TOKEN not in json.dumps(client_proof)
            ws.send_json(client_proof)
            ws.send_json(Hello(**envelope()).model_dump())
            greeting = ws.receive_json()
            assert greeting['state'] == 'idle'
            assert TEST_TOKEN not in json.dumps(greeting)


def test_server_rejects_provider_config_before_handshake(monkeypatch):
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            ws.send_json({'type': 'provider_config', 'provider': 'OpenAI', 'model': 'x', 'key': 'secret-key'})
            with pytest.raises(WebSocketDisconnect):
                ws.receive_json()


def test_ephemeral_server_subprocess_ready_and_hmac():
    import subprocess
    import sys
    import websockets.sync.client as ws_client
    from aresdive_brain.auth import generate_token

    token = generate_token()
    env = os.environ.copy()
    env['ARESDIVE_TOKEN'] = token
    proc = subprocess.Popen(
        [sys.executable, '-m', 'aresdive_brain.server', '--ephemeral'],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        env=env,
    )
    try:
        assert proc.stdout is not None
        ready_line = ''
        for line in proc.stdout:
            if line.startswith('ARESDIVE_READY '):
                ready_line = line.strip()
                break
        assert ready_line, 'Server did not emit ARESDIVE_READY'
        port = json.loads(ready_line.removeprefix('ARESDIVE_READY '))['port']
        assert isinstance(port, int) and port > 0
        with ws_client.connect(f'ws://127.0.0.1:{port}/ws') as ws:
            nonce_c = os.urandom(NONCE_BYTES)
            ws.send(json.dumps({'type': 'client_hello', 'v': PROTOCOL_VERSION, 'nonce_c': nonce_c.hex()}))
            challenge = json.loads(ws.recv(timeout=5))
            assert challenge['type'] == 'brain_proof'
            assert token not in json.dumps(challenge)
            assert verify_proof(token, nonce_c, b'brain', challenge['proof'])
            nonce_b = bytes.fromhex(challenge['nonce_b'])
            ws.send(json.dumps({
                'type': 'client_proof',
                'v': PROTOCOL_VERSION,
                'proof': proof(token, nonce_b, b'client'),
            }))
            ws.send(json.dumps(Hello(**envelope()).model_dump()))
            greeting = json.loads(ws.recv(timeout=5))
            assert greeting['state'] == 'idle'
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
