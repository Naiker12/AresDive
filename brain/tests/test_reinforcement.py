# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
import json

import pytest
from fastapi.testclient import TestClient

from aresdive_brain.grammar import InvalidCommand, LineParser, parse_line
from aresdive_brain.policy import Decision, evaluate, normalize
from aresdive_brain.protocol import CommandResult, ConfirmResponse, Hello, TaskStart, Target, envelope
from auth_helper import TEST_TOKEN, handshake


@pytest.mark.parametrize('mode', ['dry-run', 'drive'])
@pytest.mark.parametrize('reply', ['say "No puedo hacerlo"\ndone "Respondido"\n', 'Una respuesta normal sin comandos'])
def test_answer_does_not_claim_execution(monkeypatch, mode, reply):
    import aresdive_brain.server as server

    class Provider:
        async def stream(self, text, observation):
            yield reply

    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    monkeypatch.setattr(server, 'provider', Provider())
    with TestClient(server.app) as client, client.websocket_connect('/ws') as ws:
        handshake(ws)
        ws.send_json(Hello(**envelope(), capabilities=["drive"]).model_dump())
        assert ws.receive_json()['state'] == 'idle'
        ws.send_json(TaskStart(**envelope(), text='hola', mode=mode,
            target=Target(device='local-win', app='fixture.exe', window='1:1'), frame_epoch=1).model_dump())
        while True:
            event=ws.receive_json()
            assert event['type'] != 'error', event
            if event['type']=='command':
                ws.send_json(CommandResult(**envelope(), cmd_id=event['id'], ok=True).model_dump())
            if event.get('state')=='done':
                assert event['outcome']['verdict']=='answered'
                assert event['outcome']['executed']==event['outcome']['simulated']==0
                if not reply.startswith('say'):
                    assert event['outcome']['answer']==reply
                break


def test_file_command_policy_and_long_json_content():
    target=Target(device='local-win')
    content='<!doctype html>\n<h1>Hola</h1>\n' + 'Diseño con comillas " y saltos\n'*500
    line='create_file "landing.html" ' + json.dumps(content)
    parser=LineParser(limit=110_000)
    assert parser.feed(line[:4000])==[]
    assert parser.feed(line[4000:]+'\n')==[line]
    parser.finish()
    assert parse_line(line)[0]=='create_file'
    for command in [line,'open_file "landing.html"']:
        assert evaluate(normalize(command,target),'Diseña una landing').decision==Decision.CONFIRM
    for name in ['../x.html','C:\\x.txt','CON.md','safe.exe','file.txt:stream','a/b.svg']:
        with pytest.raises(InvalidCommand):
            parse_line('create_file '+json.dumps(name)+' "content"')


def test_creation_and_opening_each_need_their_own_confirmation(monkeypatch):
    import aresdive_brain.server as server

    class Provider:
        async def stream(self, text, observation):
            yield 'create_file "landing.html" "<!doctype html><h1>Hola</h1>"\nopen_file "landing.html"\ndone "Diseño creado"\n'

    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    monkeypatch.setattr(server, 'provider', Provider())
    with TestClient(server.app) as client, client.websocket_connect('/ws') as ws:
        handshake(ws)
        ws.send_json(Hello(**envelope(), capabilities=['drive']).model_dump())
        assert ws.receive_json()['state']=='idle'
        ws.send_json(TaskStart(**envelope(), mode='drive', text='Diseña una landing',
            target=Target(device='local-win',app='fixture.exe',window='1:1'),frame_epoch=1).model_dump())
        assert ws.receive_json()['state']=='thinking'
        ids=[]
        for verb in ['create_file','open_file']:
            card=ws.receive_json()
            assert card['type']=='confirm_request' and card['risk']=='R2'
            assert card['action'].startswith(verb+' ')
            ids.append(card['id'])
            ws.send_json(ConfirmResponse(**envelope(),request_id=card['id'],accepted=True).model_dump())
            command=ws.receive_json()
            assert command['line']==card['action']
            ws.send_json(CommandResult(**envelope(),cmd_id=command['id'],ok=True).model_dump())
        assert ids[0]!=ids[1]
        done=ws.receive_json()
        assert done['line'].startswith('done ')
        ws.send_json(CommandResult(**envelope(),cmd_id=done['id'],ok=True).model_dump())
        outcome=ws.receive_json()['outcome']
        assert outcome['verdict']=='executed' and outcome['executed']==2


@pytest.mark.parametrize('prefix',['data:image/jpeg;base64,','data:image/png;base64,'])
def test_screenshot_formats_in_both_directions(prefix):
    image=prefix+'AA=='
    assert TaskStart(**envelope(), text='hola',target=Target(device='win'),screenshot=image).screenshot==image
    assert CommandResult(**envelope(), cmd_id='x',ok=True,screenshot=image).screenshot==image
