from __future__ import annotations

import argparse
import asyncio
import json
import os
import time
from websockets.asyncio.client import connect
from .auth import client_handshake, token_valid
from .grammar import parse_line
from .protocol import Command, CommandResult, ConfirmRequest, ConfirmResponse, Error, Hello, State, Target, TaskStart, adapter, envelope

async def confirm_in_console(timeout_s: int) -> str:
    """Read a single Windows console response without leaving a blocked thread."""
    import sys
    if sys.platform != 'win32' or not sys.stdin.isatty():
        print('Sin consola interactiva de Windows; se cancela.')
        return ''
    import msvcrt
    print('¿Aprobar simulación? [s/N] ', end='', flush=True)
    deadline = time.monotonic() + timeout_s
    response = ''
    while time.monotonic() < deadline:
        if msvcrt.kbhit():
            char = msvcrt.getwch()
            if char in {'\r', '\n'}:
                print()
                return response
            if char == '\x03':
                raise KeyboardInterrupt
            if char == '\b':
                response = response[:-1]
            elif char in {'s', 'S', 'n', 'N'} and len(response) < 1:
                response += char
        await asyncio.sleep(0.05)
    print('\nConfirmación vencida.')
    return ''

async def run(text: str) -> None:
    token = os.environ.get('ARESDIVE_TOKEN', '')
    if not token_valid(token):
        raise SystemExit('Set ARESDIVE_TOKEN (at least 32 bytes) before starting the client.')
    port = int(os.environ.get('ARESDIVE_PORT', '8765'))
    async with connect(f'ws://127.0.0.1:{port}/ws') as ws:
        await client_handshake(ws, token)
        async def send(message):
            await ws.send(message.model_dump_json())
        await send(Hello(**envelope(), capabilities=['dry-run']))
        greeting = adapter.validate_json(await ws.recv())
        if not isinstance(greeting, State) or greeting.state != 'idle':
            raise RuntimeError(f'Unexpected handshake: {greeting}')
        await send(TaskStart(**envelope(), text=text, target=Target(device='local-win')))
        while True:
            message = adapter.validate_json(await ws.recv())
            if isinstance(message, Command):
                start = time.perf_counter()
                kind, content = parse_line(message.line)
                print(f'[simulación] {kind}: {content}')
                duration = (time.perf_counter() - start) * 1000
                await send(CommandResult(**envelope(), cmd_id=message.id, ok=True, app_response_ms=duration))
            elif isinstance(message, ConfirmRequest):
                print(f'[confirmación {message.risk}] {ascii(message.action)} | destino: {ascii(message.target.model_dump())}')
                print(f'{message.reason} (expira en {message.timeout_s} s)')
                answer = await confirm_in_console(message.timeout_s)
                await send(ConfirmResponse(**envelope(), request_id=message.id, accepted=answer.strip().lower() == 's'))
            elif isinstance(message, Error):
                raise RuntimeError(f'{message.code}: {message.message}')
            elif isinstance(message, State) and message.state == 'done':
                print('Tiempos (ms; null = no medido): ' + json.dumps(message.timings_ms, ensure_ascii=False))
                return

def main() -> None:
    parser = argparse.ArgumentParser(description='Cliente simulado de AresDive')
    parser.add_argument('text', nargs='?', default='hola')
    args = parser.parse_args()
    asyncio.run(run(args.text))

if __name__ == '__main__':
    main()


