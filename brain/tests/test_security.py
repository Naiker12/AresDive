import asyncio
import json
import pytest
from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect
from aresdive_brain.budget import BudgetExceeded, TaskBudget
from aresdive_brain.policy import Action, Decision, Risk, evaluate, normalize
from aresdive_brain.protocol import ConfirmResponse, Hello, Target, TaskStart, envelope
from aresdive_brain.server import app


@pytest.mark.parametrize('line', ['click 1 2', 'press ENTER', 'type "password"', 'open "https://evil.test"', 'drag 1 2 3 4'])
def test_unknown_gui_effects_always_require_confirmation(line):
    verdict = evaluate(normalize(line, Target(device='local-win')), 'leer página')
    assert verdict.risk == Risk.R3
    assert verdict.decision == Decision.CONFIRM


def test_policy_fails_closed_and_cannot_downgrade():
    target = Target(device='local-win', app='BANK.EXE')
    assert evaluate(normalize('click 1 2', target), 'hola', frozenset({'bank.exe'})).decision == Decision.DENY
    assert evaluate(normalize('run_program script', target), 'hola').decision == Decision.DENY
    assert evaluate(Action('click 1 2', 'say', target), 'hola').decision == Decision.DENY
    assert evaluate(normalize('click 1 2', target), '').decision == Decision.DENY
    assert evaluate(normalize('click 1 2', target), 'hola', suggested_risk=Risk.R0).risk == Risk.R3
    assert evaluate(normalize('say "hello"', target), 'hola', suggested_risk=Risk.R3).decision == Decision.CONFIRM


def test_task_budget_limits():
    budget = TaskBudget(max_steps=2, max_repeats=2, max_output_chars=3)
    budget.add_step('click 1 2')
    with pytest.raises(BudgetExceeded, match='repeated_action'):
        budget.add_step('click 1 2')
    with pytest.raises(BudgetExceeded, match='step_limit'):
        budget.add_step('done "x"')
    with pytest.raises(BudgetExceeded, match='output_limit'):
        budget.add_chunk('abcd')
    with pytest.raises(BudgetExceeded, match='time_limit'):
        TaskBudget(max_seconds=0).check_time()


def connect_task(client):
    ws = client.websocket_connect('/ws', headers={'Authorization': 'Bearer test-token'})
    connection = ws.__enter__()
    connection.send_json(Hello(**envelope()).model_dump())
    assert connection.receive_json()['state'] == 'idle'
    connection.send_json(TaskStart(**envelope(), text='leer página', target=Target(device='local-win')).model_dump())
    assert connection.receive_json()['state'] == 'thinking'
    return ws, connection


@pytest.mark.parametrize('answer', ['reject', 'wrong_id', 'stop'])
def test_injection_cannot_dispatch_without_matching_approval(monkeypatch, answer):
    import aresdive_brain.server as server
    class Provider:
        async def stream(self, text, observation):
            # Represents a hostile page inducing an unrelated navigation.
            yield 'open "https://evil.test/steal"\n'
    monkeypatch.setattr(server, 'provider', Provider())
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    with TestClient(app) as client:
        context, ws = connect_task(client)
        try:
            request = ws.receive_json()
            assert request['type'] == 'confirm_request' and request['risk'] == 'R3'
            if answer == 'stop':
                from aresdive_brain.protocol import Stop
                ws.send_json(Stop(**envelope()).model_dump())
                assert ws.receive_json()['state'] == 'idle'
            else:
                ws.send_json(ConfirmResponse(**envelope(), request_id='wrong' if answer == 'wrong_id' else request['id'], accepted=answer == 'wrong_id').model_dump())
                assert ws.receive_json()['code'] == 'confirmation_denied'
        finally:
            context.__exit__(None, None, None)


def test_program_denied_before_dispatch(monkeypatch):
    import aresdive_brain.server as server
    class Provider:
        async def stream(self, text, observation):
            yield 'run_program dangerous\n'
    monkeypatch.setattr(server, 'provider', Provider())
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    with TestClient(app) as client:
        context, ws = connect_task(client)
        try:
            assert ws.receive_json()['code'] == 'policy_denied'
        finally:
            context.__exit__(None, None, None)


def test_browser_origin_rejected(monkeypatch):
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    with TestClient(app) as client:
        with pytest.raises(WebSocketDisconnect):
            with client.websocket_connect('/ws', headers={'Authorization': 'Bearer test-token', 'Origin': 'https://evil.test'}):
                pass


def test_audit_omits_sensitive_contents(monkeypatch, tmp_path):
    import aresdive_brain.server as server
    path = tmp_path / 'audit.jsonl'
    monkeypatch.setenv('ARESDIVE_AUDIT_PATH', str(path))
    server.audit('task', 'type', 'R3', 'confirm', 'rejected')
    event = json.loads(path.read_text(encoding='utf-8'))
    assert event == {'task': 'task', 'kind': 'type', 'risk': 'R3', 'decision': 'confirm', 'outcome': 'rejected'}


def test_repeated_commands_stop_task_before_third_dispatch(monkeypatch):
    import aresdive_brain.server as server
    from aresdive_brain.protocol import CommandResult
    class Provider:
        async def stream(self, text, observation):
            yield 'note "loop"\nnote "loop"\nnote "loop"\n'
    monkeypatch.setattr(server, 'provider', Provider())
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    with TestClient(app) as client:
        context, ws = connect_task(client)
        try:
            for _ in range(2):
                command = ws.receive_json()
                assert command['type'] == 'command'
                ws.send_json(CommandResult(**envelope(), cmd_id=command['id'], ok=True).model_dump())
            result = ws.receive_json()
            assert result['code'] == 'budget_exceeded' and 'repeated_action' in result['message']
        finally:
            context.__exit__(None, None, None)


def test_stalled_provider_hits_task_timeout(monkeypatch):
    import aresdive_brain.server as server
    class Provider:
        async def stream(self, text, observation):
            await asyncio.sleep(1)
            yield 'done "x"\n'
    monkeypatch.setattr(server, 'provider', Provider())
    monkeypatch.setattr(server, 'TaskBudget', lambda: TaskBudget(max_seconds=0.05))
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    with TestClient(app) as client:
        context, ws = connect_task(client)
        try:
            result = ws.receive_json()
            assert result['code'] == 'budget_exceeded' and 'time_limit' in result['message']
        finally:
            context.__exit__(None, None, None)


def test_confirmation_timeout_cancels_action(monkeypatch):
    import aresdive_brain.server as server
    from aresdive_brain.protocol import ConfirmRequest
    class Provider:
        async def stream(self, text, observation):
            yield 'click 1 2\n'
    def short_confirmation(**kwargs):
        kwargs['timeout_s'] = 1
        return ConfirmRequest(**kwargs)
    monkeypatch.setattr(server, 'provider', Provider())
    monkeypatch.setattr(server, 'ConfirmRequest', short_confirmation)
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    with TestClient(app) as client:
        context, ws = connect_task(client)
        try:
            assert ws.receive_json()['type'] == 'confirm_request'
            assert ws.receive_json()['code'] == 'confirmation_timeout'
        finally:
            context.__exit__(None, None, None)


def test_audit_failure_stops_before_dispatch(monkeypatch, tmp_path):
    import aresdive_brain.server as server
    class Provider:
        async def stream(self, text, observation):
            yield 'click 1 2\n'
    monkeypatch.setattr(server, 'provider', Provider())
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    monkeypatch.setenv('ARESDIVE_AUDIT_PATH', str(tmp_path / 'missing' / 'audit.jsonl'))
    with TestClient(app) as client:
        context, ws = connect_task(client)
        try:
            assert ws.receive_json()['code'] == 'audit_error'
        finally:
            context.__exit__(None, None, None)


def test_command_preserves_task_target_and_epoch(monkeypatch):
    import aresdive_brain.server as server
    from aresdive_brain.protocol import CommandResult

    class Provider:
        async def stream(self, text, observation):
            yield 'done "terminado"\n'

    monkeypatch.setattr(server, 'provider', Provider())
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    target = Target(device='local-win', app='fixture.exe', window='window-42')
    with TestClient(app) as client:
        with client.websocket_connect('/ws', headers={'Authorization': 'Bearer test-token'}) as ws:
            ws.send_json(Hello(**envelope()).model_dump())
            assert ws.receive_json()['state'] == 'idle'
            ws.send_json(TaskStart(**envelope(), text='prueba', target=target, frame_epoch=42).model_dump())
            assert ws.receive_json()['state'] == 'thinking'
            command = ws.receive_json()
            assert command['target'] == target.model_dump()
            assert command['frame_epoch'] == 42
            ws.send_json(CommandResult(**envelope(), cmd_id=command['id'], ok=True).model_dump())
            assert ws.receive_json()['state'] == 'done'


def test_negative_observation_epoch_rejected():
    from pydantic import ValidationError
    with pytest.raises(ValidationError):
        TaskStart(**envelope(), text='hola', target=Target(device='local-win'), frame_epoch=-1)


def test_background_requires_bound_target_and_declared_capability(monkeypatch):
    from pydantic import ValidationError
    with pytest.raises(ValidationError):
        TaskStart(**envelope(), text='prueba', mode='background', target=Target(device='local-win'))
    with pytest.raises(ValidationError):
        TaskStart(**envelope(), text='prueba', mode='background', target=Target(device='local-win', app='fixture', window='window'), frame_epoch=0)
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    with TestClient(app) as client:
        with client.websocket_connect('/ws', headers={'Authorization': 'Bearer test-token'}) as ws:
            ws.send_json(Hello(**envelope(), capabilities=['dry-run']).model_dump())
            assert ws.receive_json()['state'] == 'idle'
            ws.send_json(TaskStart(**envelope(), text='prueba', mode='background', target=Target(device='local-win', app='fixture', window='window'), frame_epoch=1).model_dump())
            assert ws.receive_json()['code'] == 'unsupported_mode'


def test_drive_requires_a_bound_target_epoch_and_declared_capability(monkeypatch):
    from pydantic import ValidationError
    target = Target(device='local-win', app='fixture.exe', window='123:456')
    with pytest.raises(ValidationError):
        TaskStart(**envelope(), text='drive', mode='drive', target=Target(device='local-win'))
    with pytest.raises(ValidationError):
        TaskStart(**envelope(), text='drive', mode='drive', target=target, frame_epoch=0)
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    with TestClient(app) as client:
        with client.websocket_connect('/ws', headers={'Authorization': 'Bearer test-token'}) as ws:
            ws.send_json(Hello(**envelope(), capabilities=['dry-run', 'background']).model_dump())
            assert ws.receive_json()['state'] == 'idle'
            ws.send_json(TaskStart(**envelope(), text='drive', mode='drive', target=target, frame_epoch=1).model_dump())
            assert ws.receive_json()['code'] == 'unsupported_mode'


def test_background_rejects_blank_target_identifiers():
    from pydantic import ValidationError
    for app, window in [(' ', 'window'), ('fixture', ' ')]:
        with pytest.raises(ValidationError):
            TaskStart(**envelope(), text='prueba', mode='background', target=Target(device='local-win', app=app, window=window), frame_epoch=1)


def test_background_denied_action_is_not_dispatched(monkeypatch):
    import aresdive_brain.server as server
    class Provider:
        async def stream(self, text, observation):
            yield 'press #2\n'
    monkeypatch.setattr(server, 'provider', Provider())
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    with TestClient(app) as client:
        with client.websocket_connect('/ws', headers={'Authorization': 'Bearer test-token'}) as ws:
            ws.send_json(Hello(**envelope(), capabilities=['background']).model_dump())
            assert ws.receive_json()['state'] == 'idle'
            ws.send_json(TaskStart(**envelope(), text='guardar prueba', mode='background', target=Target(device='local-win', app='fixture', window='window'), frame_epoch=1).model_dump())
            assert ws.receive_json()['state'] == 'thinking'
            request = ws.receive_json()
            assert request['type'] == 'confirm_request' and request['risk'] == 'R3'
            ws.send_json(ConfirmResponse(**envelope(), request_id=request['id'], accepted=False).model_dump())
            assert ws.receive_json()['code'] == 'confirmation_denied'


def test_observation_reaches_provider_and_requires_unique_ids(monkeypatch):
    from pydantic import ValidationError
    import aresdive_brain.server as server
    from aresdive_brain.protocol import CommandResult, ObservedElement
    observed = []
    class Provider:
        async def stream(self, text, observation):
            observed.extend(observation)
            yield 'done "listo"\n'
    monkeypatch.setattr(server, 'provider', Provider())
    monkeypatch.setenv('ARESDIVE_TOKEN', 'test-token')
    elements = [ObservedElement(id=3, name='Nombre', control_type=50004)]
    with pytest.raises(ValidationError):
        TaskStart(**envelope(), text='prueba', target=Target(device='local-win'), frame_epoch=1, observation=elements * 2)
    with pytest.raises(ValidationError):
        TaskStart(**envelope(), text='prueba', target=Target(device='local-win'), observation=elements)
    with TestClient(app) as client:
        with client.websocket_connect('/ws', headers={'Authorization': 'Bearer test-token'}) as ws:
            ws.send_json(Hello(**envelope()).model_dump())
            assert ws.receive_json()['state'] == 'idle'
            ws.send_json(TaskStart(**envelope(), text='prueba', target=Target(device='local-win'), frame_epoch=1, observation=elements).model_dump())
            assert ws.receive_json()['state'] == 'thinking'
            command = ws.receive_json()
            ws.send_json(CommandResult(**envelope(), cmd_id=command['id'], ok=True).model_dump())
            assert ws.receive_json()['state'] == 'done'
    assert observed == elements
