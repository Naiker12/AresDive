from __future__ import annotations

import array
import asyncio

from aresdive_brain.early_stt import EarlyTranscriber, early_enabled


def _tone_pcm16(amplitude: int, ms: int, rate: int = 16_000) -> bytes:
    count = int(rate * ms / 1000)
    samples = array.array("h", [amplitude if (i % 2 == 0) else -amplitude for i in range(count)])
    return samples.tobytes()


def test_early_enabled_modes():
    assert early_enabled("auto", is_local_stt=True) is True
    assert early_enabled("auto", is_local_stt=False) is False
    assert early_enabled("on", is_local_stt=False) is True
    assert early_enabled("off", is_local_stt=True) is False


def test_early_transcriber_runs_on_pause_and_discards_when_user_continues():
    async def scenario():
        calls: list[int] = []

        async def fake_stt(pcm: bytes, rate: int) -> str:
            calls.append(len(pcm))
            await asyncio.sleep(0.01)
            return "abre el bloc de notas"

        et = EarlyTranscriber(transcribe_fn=fake_stt, rate=16_000, pause_ms=120)
        buf = bytearray()

        voice = _tone_pcm16(8000, 150)
        buf.extend(voice)
        et.feed(voice, buf)
        assert et.stats.started == 0

        quiet = _tone_pcm16(2, 180)
        buf.extend(quiet)
        et.feed(quiet, buf)
        assert et.stats.started == 1

        # User stops here -> early transcript is reused immediately!
        result = await et.take()
        assert result == "abre el bloc de notas"
        assert et.stats.used == 1

        # Second run: user pauses, then adds a soft trailing word -> early run discarded!
        et2 = EarlyTranscriber(transcribe_fn=fake_stt, rate=16_000, pause_ms=120)
        buf2 = bytearray()
        buf2.extend(voice)
        et2.feed(voice, buf2)
        buf2.extend(quiet)
        et2.feed(quiet, buf2)
        assert et2.stats.started == 1

        more_voice = _tone_pcm16(3000, 90)
        buf2.extend(more_voice)
        et2.feed(more_voice, buf2)
        assert et2.stats.discarded == 1
        assert await et2.take() is None

    asyncio.run(scenario())
