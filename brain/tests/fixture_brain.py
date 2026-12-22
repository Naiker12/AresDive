"""Disposable deterministic brain for the native FixtureApp integration test."""
import asyncio
import sys
import uvicorn
import aresdive_brain.server as server


class FixtureProvider:
    last_usage = None

    async def stream(self, text, observation, mode='dry-run', screenshot=None, history=None):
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


server.provider = FixtureProvider()
server.RealProvider = FixtureConfiguredProvider
uvicorn.run(server.app, host='127.0.0.1', port=int(sys.argv[1]), log_level='error')
