# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Mutual HMAC-SHA256 challenge-response authentication for local brain IPC."""
from __future__ import annotations

import asyncio
import hashlib
import hmac
import os
import secrets
from fastapi import WebSocket

PROTOCOL_VERSION = 1
MIN_TOKEN_BYTES = 32
NONCE_BYTES = 16


def token_valid(token: str) -> bool:
    return bool(token) and len(token.encode('utf-8')) >= MIN_TOKEN_BYTES


def proof(token: str, nonce: bytes, role: bytes) -> str:
    """Compute role-bound HMAC-SHA256 proof to prevent reflection attacks."""
    return hmac.new(token.encode('utf-8'), role + nonce, hashlib.sha256).hexdigest()


def verify_proof(token: str, nonce: bytes, role: bytes, received: str) -> bool:
    if not isinstance(received, str) or len(received) != 64:
        return False
    expected = proof(token, nonce, role)
    return hmac.compare_digest(received.lower(), expected.lower())


def generate_token() -> str:
    return secrets.token_hex(MIN_TOKEN_BYTES)


def _parse_nonce(raw: object) -> bytes | None:
    if not isinstance(raw, str) or len(raw) < NONCE_BYTES * 2 or len(raw) > 128:
        return None
    try:
        data = bytes.fromhex(raw)
    except ValueError:
        return None
    return data if len(data) >= NONCE_BYTES else None


async def accept_authenticated(ws: WebSocket, timeout: float = 10.0) -> bool:
    """Perform mutual HMAC handshake before accepting any secrets or commands.

    Returns True only after both client and brain have proven possession of
    ARESDIVE_TOKEN without ever transmitting the token on the wire.
    """
    token = os.environ.get('ARESDIVE_TOKEN', '')
    if ws.headers.get('origin') is not None or not token_valid(token):
        await ws.close(code=1008)
        return False
    await ws.accept()
    try:
        async with asyncio.timeout(timeout):
            hello = await ws.receive_json()
            if (not isinstance(hello, dict)
                    or hello.get('type') != 'client_hello'
                    or hello.get('v') != PROTOCOL_VERSION):
                await ws.close(code=1008)
                return False
            nonce_c = _parse_nonce(hello.get('nonce_c'))
            if nonce_c is None:
                await ws.close(code=1008)
                return False
            nonce_b = os.urandom(NONCE_BYTES)
            await ws.send_json({
                'type': 'brain_proof',
                'v': PROTOCOL_VERSION,
                'proof': proof(token, nonce_c, b'brain'),
                'nonce_b': nonce_b.hex(),
            })
            reply = await ws.receive_json()
            if (not isinstance(reply, dict)
                    or reply.get('type') != 'client_proof'
                    or reply.get('v') != PROTOCOL_VERSION):
                await ws.close(code=1008)
                return False
            if not verify_proof(token, nonce_b, b'client', reply.get('proof', '')):
                await ws.close(code=1008)
                return False
            return True
    except Exception:
        try:
            await ws.close(code=1008)
        except RuntimeError:
            pass
        return False


async def client_handshake(ws, token: str) -> None:
    """Async websockets client side of the mutual HMAC handshake."""
    import json
    if not token_valid(token):
        raise RuntimeError('ARESDIVE_TOKEN debe tener al menos 32 bytes.')
    nonce_c = os.urandom(NONCE_BYTES)
    await ws.send(json.dumps({
        'type': 'client_hello',
        'v': PROTOCOL_VERSION,
        'nonce_c': nonce_c.hex(),
    }))
    challenge = json.loads(await ws.recv())
    if (not isinstance(challenge, dict)
            or challenge.get('type') != 'brain_proof'
            or challenge.get('v') != PROTOCOL_VERSION):
        raise RuntimeError('El proceso en 127.0.0.1 no es el brain de AresDive.')
    if not verify_proof(token, nonce_c, b'brain', challenge.get('proof', '')):
        raise RuntimeError('El proceso en 127.0.0.1 no es el brain de AresDive.')
    nonce_b = _parse_nonce(challenge.get('nonce_b'))
    if nonce_b is None:
        raise RuntimeError('El proceso en 127.0.0.1 no es el brain de AresDive.')
    await ws.send(json.dumps({
        'type': 'client_proof',
        'v': PROTOCOL_VERSION,
        'proof': proof(token, nonce_b, b'client'),
    }))
