# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Disposable deterministic brain for the native FixtureApp integration test."""
import asyncio
import sys
import uvicorn
import aresdive_brain.server as server


class FixtureProvider:
    last_usage = None

    async def stream(self, text, observation, mode='dry-run', screenshot=None, history=None):
        if text == 'Abre el Bloc de notas, escribe hola y guárdalo':
            if not history:
                yield 'open_app "Bloc de notas"\nclick 1 1\n'
            elif history[0].get("active_app") == "notepad.exe":
                yield 'type "hola"\npress CTRL+S\ndone "Guardado"\n'
            return
        if text != 'Escribe Ares en Nombre y guarda la prueba':
            yield 'done "PeticiÃ³n no reconocida"\n'
            return
        names = [element.id for element in observation if element.name == "Nombre"]
        saves = [element.id for element in observation if element.name == "Guardar prueba"]
        if len(names) != 1 or len(saves) != 1:
            yield 'done "Controles no identificados"\n'
            return
        name_id, save_id = names[0], saves[0]
        yield f'type #{name_id} "Ares"\npress #{save_id}\ndone "Guardado"\n'
        await asyncio.sleep(0)


class FixtureConfiguredProvider(FixtureProvider):
    def __init__(self, config):
        self.config = config

    def kwargs(self):
        return {}


class FixtureLive:
    """No remote SDK or key. Respond only after receiving the frame and intent."""

    def __init__(self, request):
        self.ready = asyncio.Event()
        self.has_frame = False
        self.packets = 0

    async def send_audio(self, pcm, rate):
        assert rate == 16_000 and len(pcm) == 3200
        self.packets += 1

    async def connect(self, **kwargs):
        pass

    async def send_frame(self, frame):
        self.has_frame = bool(frame.data_b64)
        return True

    async def send_text(self, text):
        if self.has_frame and self.packets == 5 and text == "Describe la prueba":
            self.ready.set()

    async def events(self):
        from aresdive_brain.live import LiveEvent

        await self.ready.wait()
        yield LiveEvent("transcript_out", text="Cuadro recibido", final=True)
        yield LiveEvent("audio_out", audio=bytes(4800))
        await asyncio.Event().wait()

    async def close(self):
        pass


server.live_adapter_factory = FixtureLive
server.provider = FixtureProvider()
server.RealProvider = FixtureConfiguredProvider
uvicorn.run(server.app, host='127.0.0.1', port=int(sys.argv[1]), log_level='error')
