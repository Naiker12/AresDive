# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
import json
import pytest
from fastapi.testclient import TestClient
from aresdive_brain.grammar import InvalidCommand, LineParser, parse_line
from aresdive_brain.protocol import Hello, TaskStart, Target, CommandResult, ConfirmResponse, envelope
from aresdive_brain.server import app
from auth_helper import TEST_TOKEN, handshake


def test_incremental_lines_and_invalid_input():
    parser = LineParser()
    assert parser.feed('say "ho') == []
    assert parser.feed('la"\ndone "ok"\n') == ['say "hola"', 'done "ok"']
    assert parse_line('say "hola"') == ('say', 'hola')
    with pytest.raises(InvalidCommand):
        parse_line('click nope 2')
    parser.feed('unfinished')
    with pytest.raises(InvalidCommand):
        parser.finish()


def test_end_to_end_and_version_rejection(monkeypatch):
    import aresdive_brain.server as server

    class ProtocolFixtureProvider:
        async def stream(self, text, observation):
            yield 'say "Ensayo local"\ndone "OK"\n'

    monkeypatch.setattr(server, 'provider', ProtocolFixtureProvider())
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            handshake(ws)
            ws.send_json(Hello(**envelope()).model_dump())
            assert ws.receive_json()['state'] == 'idle'
            invalid = TaskStart(**envelope(), text='hola', target=Target(device='local-win')).model_dump()
            invalid['v'] = 2
            ws.send_json(invalid)
            assert ws.receive_json()['code'] == 'invalid_message'
            ws.send_json(TaskStart(**envelope(), text='hola', target=Target(device='local-win')).model_dump())
            assert ws.receive_json()['state'] == 'thinking'
            seen = []
            while True:
                msg = ws.receive_json()
                if msg['type'] == 'command':
                    seen.append(parse_line(msg['line'])[0])
                    ws.send_json(CommandResult(**envelope(), cmd_id=msg['id'], ok=True, app_response_ms=0.1).model_dump())
                elif msg['type'] == 'state' and msg['state'] == 'done':
                    assert msg['timings_ms']['total'] >= 0
                    break
                else:
                    pytest.fail(str(msg))
            assert seen == ['say', 'done']


def test_rejects_bad_token(monkeypatch):
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with pytest.raises(Exception):
            with client.websocket_connect('/ws') as ws:
                handshake(ws, token='b' * 64)


def test_generated_schema_matches_protocol():
    from pathlib import Path
    from jsonschema import Draft202012Validator
    from aresdive_brain.protocol import adapter
    path = Path(__file__).resolve().parents[2] / 'packages/protocol/message.schema.json'
    schema = json.loads(path.read_text(encoding='utf-8'))
    Draft202012Validator.check_schema(schema)
    message = TaskStart(**envelope(), text='hola', target=Target(device='local-win')).model_dump()
    Draft202012Validator(schema).validate(message)
    generated = adapter.json_schema()
    generated['$schema'] = 'https://json-schema.org/draft/2020-12/schema'
    assert schema == generated


@pytest.mark.parametrize('line', [
    'move -1 20', 'click 1 2', 'click 1 2 right', 'click 1 2 x2', 'click 1 2 left x3',
    'double 1 2', 'drag 1 2 3 4', 'scroll 1 2 -3 4', 'scroll #12 -3 4',
    'type "hola mundo"', 'type #1 "hola"', 'press CTRL+S', 'press #3',
    'hold SHIFT', 'release SHIFT', 'focus #1', 'select #2', 'open "C:\\\\Users"',
    'wait 0', 'say "hola"', 'note "nota"', 'done "listo"',
    'task add "trabajo"', 'task activate t_1', 'task done t_1',
    'point 1 2', 'point 1 2 "etiqueta"', 'point #1', 'point #1 "etiqueta"',
    'circle 1 2 3', 'arrow 1 2 3 4', 'highlight 1 2 3 4', 'clear', 'run_program p_1',
])
def test_windows_grammar_accepts_valid_commands(line):
    assert parse_line(line)[0] == line.split()[0]


@pytest.mark.parametrize('line', [
    '', 'back', 'home', 'recents', 'click 1', 'click 1 2 x0', 'click 1 2 left x0',
    'click 1 2 sideways', 'move 1.5 2', 'scroll #0 1 2', 'type hello',
    'type #1 "unterminated', 'say "one"junk', 'say ""', 'press CTRL+',
    'focus #0', 'wait -1', 'circle 1 2 0', 'highlight 1 2 -1 4',
    'clear extra', 'task done "id"', 'run_program ../file', 'say "bad\\q"',
])
def test_windows_grammar_rejects_invalid_commands(line):
    with pytest.raises(InvalidCommand):
        parse_line(line)


def test_generated_types_are_up_to_date():
    import subprocess
    import sys
    from pathlib import Path
    root = Path(__file__).resolve().parents[2]
    outputs = [
        root / 'packages/protocol/message.schema.json',
        root / 'packages/protocol/message.ts',
        root / 'packages/protocol/providers.json',
    ]
    before = [path.read_text(encoding='utf-8').replace('\r\n', '\n') for path in outputs]
    subprocess.run([sys.executable, str(root / 'tools/generate_protocol.py')], cwd=root, check=True)
    assert [path.read_text(encoding='utf-8').replace('\r\n', '\n') for path in outputs] == before


def test_client_receives_simulated_windows_command(monkeypatch):
    import aresdive_brain.server as server

    class FakeWindowsProvider:
        async def stream(self, text, observation):
            yield 'click 10 '
            yield '20 left\ndone "listo"\n'

    monkeypatch.setattr(server, 'provider', FakeWindowsProvider())
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            handshake(ws)
            ws.send_json(Hello(**envelope()).model_dump())
            ws.receive_json()
            ws.send_json(TaskStart(**envelope(), text='hola', target=Target(device='local-win')).model_dump())
            assert ws.receive_json()['state'] == 'thinking'
            for expected in ['click 10 20 left', 'done "listo"']:
                if expected.startswith('click'):
                    confirmation = ws.receive_json()
                    assert confirmation['risk'] == 'R2'
                    ws.send_json(ConfirmResponse(**envelope(), request_id=confirmation['id'], accepted=True).model_dump())
                command = ws.receive_json()
                assert command['line'] == expected
                ws.send_json(CommandResult(**envelope(), cmd_id=command['id'], ok=True).model_dump())
            assert ws.receive_json()['state'] == 'done'

