# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
import asyncio
import json
import pytest
from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect
from aresdive_brain.budget import BudgetExceeded, TaskBudget
from aresdive_brain.policy import Action, Decision, Risk, evaluate, normalize
from aresdive_brain.protocol import ConfirmResponse, Hello, Target, TaskStart, envelope
from auth_helper import TEST_TOKEN, handshake
from aresdive_brain.server import app


@pytest.mark.parametrize('line', ['click 1 2', 'press ENTER', 'type "password"', 'open "https://evil.test"', 'drag 1 2 3 4'])
def test_unknown_gui_effects_always_require_confirmation(line):
    verdict = evaluate(normalize(line, Target(device='local-win')), 'leer página')
    assert verdict.risk == (Risk.R3 if 'password' in line else Risk.R2)
    assert verdict.decision == Decision.CONFIRM


def test_policy_fails_closed_and_cannot_downgrade():
    target = Target(device='local-win', app='BANK.EXE')
    assert evaluate(normalize('click 1 2', target), 'hola', frozenset({'bank.exe'})).decision == Decision.DENY
    assert evaluate(normalize('run_program script', target), 'hola').decision == Decision.DENY
    assert evaluate(Action('click 1 2', 'say', target), 'hola').decision == Decision.DENY
    assert evaluate(normalize('click 1 2', target), '').decision == Decision.DENY
    assert evaluate(normalize('click 1 2', target), 'hola', suggested_risk=Risk.R0).risk == Risk.R2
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


def test_task_budget_default_and_pause_resume(monkeypatch):
    clock = [100.0]
    monkeypatch.setattr('aresdive_brain.budget.time.monotonic', lambda: clock[0])
    budget = TaskBudget()
    assert budget.max_seconds == 300.0
    clock[0] = 110.0
    assert budget.elapsed_seconds() == pytest.approx(10.0)
    budget.pause()
    clock[0] = 200.0  # 90s spent waiting on confirmation
    assert budget.elapsed_seconds() == pytest.approx(10.0)
    budget.resume()
    clock[0] = 205.0
    assert budget.elapsed_seconds() == pytest.approx(15.0)
    budget.check_time()


def test_token_budget_enforces_task_and_daily_limits():
    from aresdive_brain.budget import DailyTokenBudget
    daily = DailyTokenBudget(max_daily_tokens=150)
    b1 = TaskBudget(max_tokens=100)
    b1.add_usage(40, 30, daily=daily)
    assert b1.usage_snapshot(daily) == {
        'prompt_tokens': 40,
        'completion_tokens': 30,
        'total_tokens': 70,
        'daily_tokens': 70,
    }
    with pytest.raises(BudgetExceeded, match='token_limit'):
        b1.add_usage(80, 40, daily=daily)
    b2 = TaskBudget(max_tokens=200)
    with pytest.raises(BudgetExceeded, match='daily_token_limit'):
        b2.add_usage(60, 40, daily=daily)


def connect_task(client):
    ws = client.websocket_connect('/ws')
    connection = ws.__enter__()
    handshake(connection)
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
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        context, ws = connect_task(client)
        try:
            request = ws.receive_json()
            assert request['type'] == 'confirm_request' and request['risk'] == 'R2'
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
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        context, ws = connect_task(client)
        try:
            assert ws.receive_json()['code'] == 'policy_denied'
        finally:
            context.__exit__(None, None, None)


def test_browser_origin_rejected(monkeypatch):
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with pytest.raises(WebSocketDisconnect):
            with client.websocket_connect('/ws', headers={'Origin': 'https://evil.test'}):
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
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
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
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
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
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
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
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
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
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    target = Target(device='local-win', app='fixture.exe', window='window-42')
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            handshake(ws)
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
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            handshake(ws)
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
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            handshake(ws)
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
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            handshake(ws)
            ws.send_json(Hello(**envelope(), capabilities=['background']).model_dump())
            assert ws.receive_json()['state'] == 'idle'
            ws.send_json(TaskStart(**envelope(), text='guardar prueba', mode='background', target=Target(device='local-win', app='fixture', window='window'), frame_epoch=1).model_dump())
            assert ws.receive_json()['state'] == 'thinking'
            request = ws.receive_json()
            assert request['type'] == 'confirm_request' and request['risk'] == 'R2'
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
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    elements = [ObservedElement(id=3, name='Nombre', control_type=50004)]
    with pytest.raises(ValidationError):
        TaskStart(**envelope(), text='prueba', target=Target(device='local-win'), frame_epoch=1, observation=elements * 2)
    with pytest.raises(ValidationError):
        TaskStart(**envelope(), text='prueba', target=Target(device='local-win'), observation=elements)
    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            handshake(ws)
            ws.send_json(Hello(**envelope()).model_dump())
            assert ws.receive_json()['state'] == 'idle'
            ws.send_json(TaskStart(**envelope(), text='prueba', target=Target(device='local-win'), frame_epoch=1, observation=elements).model_dump())
            assert ws.receive_json()['state'] == 'thinking'
            command = ws.receive_json()
            ws.send_json(CommandResult(**envelope(), cmd_id=command['id'], ok=True).model_dump())
            assert ws.receive_json()['state'] == 'done'
    assert observed == elements


def test_multistep_reobservation_updates_epoch_and_elements(monkeypatch):
    import aresdive_brain.server as server
    from aresdive_brain.protocol import CommandResult, ObservedElement

    seen_epochs = []
    seen_observations = []

    class MultiStepProvider:
        def __init__(self):
            self.turn = 0

        async def stream(self, text, observation):
            seen_observations.append(observation)
            self.turn += 1
            if self.turn == 1:
                yield 'say "paso 1"\n'
            else:
                yield 'done "listo"\n'

    monkeypatch.setattr(server, 'provider', MultiStepProvider())
    monkeypatch.setenv('ARESDIVE_TOKEN', TEST_TOKEN)
    target = Target(device='local-win', app='app.exe', window='1:2')
    initial_el = [ObservedElement(id=1, name='Abrir', control_type=50000)]
    updated_el = [ObservedElement(id=2, name='Guardar', control_type=50000)]

    with TestClient(app) as client:
        with client.websocket_connect('/ws') as ws:
            handshake(ws)
            ws.send_json(Hello(**envelope(), capabilities=['dry-run', 'background']).model_dump())
            assert ws.receive_json()['state'] == 'idle'
            ws.send_json(
                TaskStart(
                    **envelope(),
                    text='hazlo',
                    mode='background',
                    target=target,
                    frame_epoch=1,
                    observation=initial_el,
                ).model_dump()
            )
            assert ws.receive_json()['state'] == 'thinking'
            cmd1 = ws.receive_json()
            assert cmd1['type'] == 'command'
            seen_epochs.append(cmd1['frame_epoch'])
            ws.send_json(
                CommandResult(
                    **envelope(),
                    cmd_id=cmd1['id'],
                    ok=True,
                    frame_epoch=2,
                    observation=updated_el,
                ).model_dump()
            )
            assert ws.receive_json()['state'] == 'working'
            cmd2 = ws.receive_json()
            assert cmd2['type'] == 'command'
            seen_epochs.append(cmd2['frame_epoch'])
            ws.send_json(CommandResult(**envelope(), cmd_id=cmd2['id'], ok=True).model_dump())
            assert ws.receive_json()['state'] == 'done'

    assert seen_epochs == [1, 2]
    assert seen_observations[0] == tuple(initial_el)
    assert seen_observations[1] == tuple(updated_el)
