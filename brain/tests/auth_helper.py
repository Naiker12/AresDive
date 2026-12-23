# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Shared test helper for mutual HMAC WebSocket handshakes."""
from __future__ import annotations

import os
from aresdive_brain.auth import NONCE_BYTES, PROTOCOL_VERSION, proof, verify_proof

TEST_TOKEN = 'a' * 64  # 32+ bytes valid session token for tests


def handshake(ws, token: str = TEST_TOKEN) -> dict:
    """Perform the mutual HMAC handshake on a Starlette TestClient WebSocket."""
    nonce_c = os.urandom(NONCE_BYTES)
    ws.send_json({
        'type': 'client_hello',
        'v': PROTOCOL_VERSION,
        'nonce_c': nonce_c.hex(),
    })
    challenge = ws.receive_json()
    assert challenge.get('type') == 'brain_proof'
    assert verify_proof(token, nonce_c, b'brain', challenge.get('proof', ''))
    nonce_b = bytes.fromhex(challenge['nonce_b'])
    ws.send_json({
        'type': 'client_proof',
        'v': PROTOCOL_VERSION,
        'proof': proof(token, nonce_b, b'client'),
    })
    return challenge
