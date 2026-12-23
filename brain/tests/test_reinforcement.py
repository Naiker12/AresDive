import json

import pytest
from fastapi.testclient import TestClient

from aresdive_brain.grammar import InvalidCommand, LineParser, parse_line
from aresdive_brain.policy import Decision, evaluate, normalize
from aresdive_brain.protocol import CommandResult, Hello, TaskStart, Target, envelope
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


@pytest.mark.parametrize('prefix',['data:image/jpeg;base64,','data:image/png;base64,'])
def test_screenshot_formats_in_both_directions(prefix):
    image=prefix+'AA=='
    assert TaskStart(**envelope(), text='hola',target=Target(device='win'),screenshot=image).screenshot==image
    assert CommandResult(**envelope(), cmd_id='x',ok=True,screenshot=image).screenshot==image
