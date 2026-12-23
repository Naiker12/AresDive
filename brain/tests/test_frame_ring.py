# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
from __future__ import annotations

import asyncio
import base64

from aresdive_brain.frame_ring import ChangeGate, FrameRing, ScreenFrame


def _make_url(byte_val: int) -> str:
    payload = bytes([byte_val]) * 512
    return "data:image/png;base64," + base64.b64encode(payload).decode("ascii")


def test_change_gate_drops_identical_and_emits_heartbeat():
    gate = ChangeGate(threshold=2.0, heartbeat_s=2.0)
    f1 = ScreenFrame.from_data_url(_make_url(10), t=1.0)
    keep1, changed1, _ = gate.check(f1)
    assert keep1 is True and changed1 is True

    f2 = ScreenFrame.from_data_url(_make_url(10), t=1.5)
    keep2, changed2, score2 = gate.check(f2)
    assert keep2 is False and changed2 is False and score2 == 0.0

    # Heartbeat after 2.0 s keeps frame even if unchanged
    f3 = ScreenFrame.from_data_url(_make_url(10), t=3.2)
    keep3, changed3, _ = gate.check(f3)
    assert keep3 is True and changed3 is False

    # Distinct screen triggers changed=True immediately
    f4 = ScreenFrame.from_data_url(_make_url(200), t=3.3)
    keep4, changed4, score4 = gate.check(f4)
    assert keep4 is True and changed4 is True and score4 > 100.0


def test_frame_ring_bounded_and_async_wait():
    async def scenario():
        ring = FrameRing(size=3)
        for i in range(5):
            f = ScreenFrame.from_data_url(_make_url(i * 20), t=float(i + 1))
            ring.push(f)
        assert len(ring.latest(10)) == 3
        assert ring.newest().seq == 5
        assert ring.changes == 5

        async def delayed_push():
            await asyncio.sleep(0.03)
            ring.push(ScreenFrame.from_data_url(_make_url(250), t=10.0, meta={"captured": 10.0}))

        task = asyncio.create_task(delayed_push())
        woken = await ring.wait_change_after(5.0, timeout=1.0, client_t=9.5)
        await task
        assert woken is not None
        assert woken.seq == 6

    asyncio.run(scenario())
