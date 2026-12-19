from __future__ import annotations

import asyncio
import hmac
import json
import os
import time
from pathlib import Path
from fastapi import FastAPI, WebSocket, WebSocketDisconnect
from pydantic import ValidationError
from .budget import BudgetExceeded, TaskBudget
from .grammar import InvalidCommand, LineParser
from .policy import Decision, evaluate, normalize
from .protocol import (Command, CommandResult, ConfirmRequest, ConfirmResponse, Error,
                       Hello, State, Stop, TaskStart, adapter, envelope, new_id)
from .provider import FakeProvider, PlannerProvider

app = FastAPI(title='AresDive Brain', docs_url=None, redoc_url=None, openapi_url=None)
provider: PlannerProvider = FakeProvider()


def elapsed(start: float) -> float:
    return round((time.perf_counter() - start) * 1000, 2)


def audit(task_id: str, kind: str, risk: str, decision: str, outcome: str) -> None:
    # Opt-in path: no command text, target, intent or screen content is logged.
    path = os.environ.get('ARESDIVE_AUDIT_PATH')
    if path:
        event = {'task': task_id, 'kind': kind, 'risk': risk, 'decision': decision, 'outcome': outcome}
        with Path(path).open('a', encoding='utf-8') as output:
            output.write(json.dumps(event) + '\n')


async def send(ws: WebSocket, message) -> None:
    await ws.send_json(message.model_dump())


async def receive(ws: WebSocket):
    return adapter.validate_python(await ws.receive_json())


async def error(ws: WebSocket, code: str, message: str) -> None:
    await send(ws, Error(**envelope(), code=code, message=message))


@app.websocket('/ws')
async def socket(ws: WebSocket):
    token = os.environ.get('ARESDIVE_TOKEN', '')
    supplied = ws.headers.get('authorization', '')
    # The console client sends no Origin. Browser-origin requests are not needed.
    if ws.headers.get('origin') is not None or not token or not hmac.compare_digest(supplied, 'Bearer ' + token):
        await ws.close(code=1008)
        return
    await ws.accept()
    try:
        try:
            hello = await receive(ws)
            if not isinstance(hello, Hello):
                await error(ws, 'expected_hello', 'First message must be hello.')
                return
        except (ValidationError, ValueError):
            await error(ws, 'invalid_message', 'Invalid message or incompatible protocol version.')
            return
        await send(ws, State(**envelope(), state='idle'))
        while True:
            try:
                msg = await receive(ws)
            except (ValidationError, ValueError):
                await error(ws, 'invalid_message', 'Invalid message or incompatible protocol version.')
                continue
            if isinstance(msg, Stop):
                await send(ws, State(**envelope(), state='idle'))
            elif isinstance(msg, TaskStart):
                if msg.mode in {'background', 'drive'} and msg.mode not in hello.capabilities:
                    await error(ws, 'unsupported_mode', 'Client did not declare the requested control capability.')
                    continue
                await run_task(ws, msg)
            else:
                await error(ws, 'expected_task', 'Expected a dry-run task.')
    except WebSocketDisconnect:
        return


async def run_task(ws: WebSocket, task: TaskStart) -> None:
    task_id = new_id()
    budget = TaskBudget()
    try:
        async with asyncio.timeout(budget.max_seconds):
            await _run_task(ws, task, task_id, budget)
    except (TimeoutError, BudgetExceeded) as exc:
        code = str(exc) if isinstance(exc, BudgetExceeded) else 'time_limit'
        await error(ws, 'budget_exceeded', f'Task stopped: {code}.')
    except (InvalidCommand, ValidationError, ValueError):
        await error(ws, 'invalid_message', 'Invalid command or client message.')
    except OSError:
        await error(ws, 'audit_error', 'Audit failed; task stopped.')


async def _run_task(ws: WebSocket, task: TaskStart, task_id: str, budget: TaskBudget) -> None:
    start = time.perf_counter()
    await send(ws, State(**envelope(), state='thinking', task=task_id))
    parser = LineParser()
    inference_ms = None
    dispatch_ms = 0.0
    app_ms = 0.0
    blocked = frozenset(a.strip().casefold() for a in os.environ.get('ARESDIVE_BLOCKED_APPS', '').split(',') if a.strip())
    async for chunk in provider.stream(task.text, tuple(task.observation)):
        budget.add_chunk(chunk)
        for line in parser.feed(chunk):
            budget.add_step(line)
            try:
                action = normalize(line, task.target)
            except InvalidCommand:
                await error(ws, 'invalid_command', 'Provider produced an invalid command; discarded.')
                continue
            verdict = evaluate(action, task.text, blocked)
            audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'evaluated')
            if verdict.decision == Decision.DENY:
                await error(ws, 'policy_denied', verdict.reason)
                return
            if verdict.decision == Decision.CONFIRM:
                request = ConfirmRequest(**envelope(), task=task_id, action=action.line,
                                         target=action.target, risk=verdict.risk.name,
                                         reason=verdict.reason, timeout_s=20)
                await send(ws, request)
                try:
                    reply = await asyncio.wait_for(receive(ws), timeout=request.timeout_s)
                except asyncio.TimeoutError:
                    audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'timeout')
                    await error(ws, 'confirmation_timeout', 'Confirmation expired; action cancelled.')
                    return
                if isinstance(reply, Stop):
                    audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'stopped')
                    await send(ws, State(**envelope(), state='idle', task=task_id))
                    return
                accepted = isinstance(reply, ConfirmResponse) and reply.request_id == request.id and reply.accepted
                audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'accepted' if accepted else 'rejected')
                if not accepted:
                    await error(ws, 'confirmation_denied', 'Confirmation rejected or invalid; action cancelled.')
                    return
            budget.check_time()
            if inference_ms is None:
                inference_ms = elapsed(start)
            cmd = Command(**envelope(), task=task_id, target=action.target, line=action.line, frame_epoch=task.frame_epoch)
            sent = time.perf_counter()
            await send(ws, cmd)
            dispatch_ms += elapsed(sent)
            try:
                reply = await asyncio.wait_for(receive(ws), timeout=30)
            except asyncio.TimeoutError:
                await error(ws, 'client_timeout', 'Timed out waiting for command result.')
                return
            if isinstance(reply, Stop):
                await send(ws, State(**envelope(), state='idle', task=task_id))
                return
            if not isinstance(reply, CommandResult) or reply.cmd_id != cmd.id or not reply.ok:
                audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'failed')
                await error(ws, 'command_failed', 'Client rejected command or returned an unexpected result.')
                return
            audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'simulated' if task.mode == 'dry-run' else 'client_reported_success')
            app_ms += reply.app_response_ms or 0.0
            if action.kind == 'done':
                timings = {'observation': None, 'transport': None, 'inference_to_first_command': inference_ms,
                           'dispatch': round(dispatch_ms, 2), 'app_response': round(app_ms, 2),
                           'feedback': None, 'total': elapsed(start)}
                await send(ws, State(**envelope(), state='done', task=task_id, timings_ms=timings))
                return
    parser.finish()
    await error(ws, 'incomplete_task', 'Provider finished without a done command.')


def main() -> None:
    import uvicorn
    if not os.environ.get('ARESDIVE_TOKEN'):
        raise SystemExit('Set ARESDIVE_TOKEN before starting the server.')
    uvicorn.run(app, host='127.0.0.1', port=8765)


