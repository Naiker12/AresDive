from __future__ import annotations

import asyncio
import hmac
import json
import os
import socket as pysocket
import sys
import time
from pathlib import Path
from fastapi import FastAPI, WebSocket, WebSocketDisconnect
from pydantic import ValidationError
from .auth import accept_authenticated, token_valid
from .budget import BudgetExceeded, TaskBudget, daily_tokens
from .grammar import InvalidCommand, LineParser
from .stream_guard import StreamGuard
from .policy import Decision, evaluate, normalize
from .protocol import (Command, CommandResult, ConfirmRequest, ConfirmResponse, Error,
                       Hello, State, Stop, TaskOutcome, TaskStart, adapter, envelope, new_id)
from .metrics import append_timing_record
from .provider import PlannerProvider
from .real_provider import FallbackProvider, ProviderConfig, ProviderError, RealProvider
from .speech import MAX_AUDIO_BYTES, speech_kwargs, synthesize, test_audio, transcribe

app = FastAPI(title='AresDive Brain', docs_url=None, redoc_url=None, openapi_url=None)
# Optional injection point used by deterministic protocol tests. Production sessions
# must send their real provider profile from the native client.
provider: PlannerProvider | None = None


class TaskStopped(Exception):
    pass


async def cancellable_stream(ws: WebSocket, stream):
    """Listen for Stop while waiting for the next model chunk, not during command ACKs."""
    iterator = stream.__aiter__()
    try:
        while True:
            next_chunk = asyncio.create_task(anext(iterator))
            incoming = asyncio.create_task(receive(ws))
            try:
                done, _ = await asyncio.wait({next_chunk, incoming}, return_when=asyncio.FIRST_COMPLETED)
                if incoming in done:
                    if isinstance(incoming.result(), Stop):
                        raise TaskStopped()
                    raise ValueError('Unexpected client message during inference')
                try:
                    chunk = next_chunk.result()
                except StopAsyncIteration:
                    return
            finally:
                for pending in (next_chunk, incoming):
                    if not pending.done():
                        pending.cancel()
                await asyncio.gather(next_chunk, incoming, return_exceptions=True)
            yield chunk
    finally:
        await iterator.aclose()


@app.websocket('/transcribe')
@app.websocket('/speech-test')
async def speech_request(ws: WebSocket):
    if not await accept_authenticated(ws):
        return
    try:
        async with asyncio.timeout(35):
            payload = await ws.receive_json()
            language = payload.pop("language", "es")
            auto_punctuation = bool(payload.pop("auto_punctuation", True))
            if language not in ("auto", "es", "en"):
                raise ProviderError("Idioma de reconocimiento no válido.")
            config = ProviderConfig.model_validate(payload)
            speech_kwargs(config)
            testing = ws.url.path == '/speech-test'
            audio = test_audio() if testing else await ws.receive_bytes()
            if len(audio) > MAX_AUDIO_BYTES:
                raise ProviderError('La grabación supera el límite de 2 MB.')
            extra = {} if auto_punctuation else {'auto_punctuation': False}
            result = await transcribe(config, audio, allow_empty=testing, language=language, **extra)
            if testing:
                result.pop('text', None)
            await ws.send_json(result)
    except ValidationError:
        await ws.send_json({'ok': False, 'message': 'Configura proveedor, modelo y credenciales en Voz y audio.'})
    except ProviderError as exc:
        await ws.send_json({'ok': False, 'message': str(exc)})
    except TimeoutError:
        await ws.send_json({'ok': False, 'message': 'Se agotó el plazo de transcripción.'})
    except WebSocketDisconnect:
        return
    finally:
        try:
            await ws.close()
        except RuntimeError:
            pass


@app.websocket('/tts')
async def tts_request(ws: WebSocket):
    if not await accept_authenticated(ws):
        return
    try:
        async with asyncio.timeout(35):
            payload = await ws.receive_json()
            text = payload.pop('text', '')
            voice = payload.pop('voice', '')
            if not isinstance(text, str) or not isinstance(voice, str):
                raise ProviderError('Solicitud TTS no válida.')
            config = ProviderConfig.model_validate(payload)
            audio = await synthesize(config, text, voice)
            await ws.send_bytes(audio)
    except ValidationError:
        await ws.send_json({'ok': False, 'message': 'Configura proveedor, modelo y clave TTS en Voz y audio.'})
    except ProviderError as exc:
        await ws.send_json({'ok': False, 'message': str(exc)})
    except TimeoutError:
        await ws.send_json({'ok': False, 'message': 'Se agotó el plazo de síntesis de voz.'})
    except WebSocketDisconnect:
        return
    finally:
        try:
            await ws.close()
        except RuntimeError:
            pass


@app.websocket('/provider-test')
async def provider_test(ws: WebSocket):
    if not await accept_authenticated(ws):
        return
    try:
        async with asyncio.timeout(35):
            config = ProviderConfig.model_validate(await ws.receive_json())
            await ws.send_json(await RealProvider(config).test())
    except ValidationError:
        await ws.send_json({'ok': False, 'message': 'Configuración incompleta o no válida. Revisa modelo, credenciales, URL y región.'})
    except ProviderError as exc:
        await ws.send_json({'ok': False, 'message': str(exc)})
    except TimeoutError:
        await ws.send_json({'ok': False, 'message': 'La prueba de conexión agotó el plazo.'})
    except WebSocketDisconnect:
        return
    finally:
        try:
            await ws.close()
        except RuntimeError:
            pass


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


async def error(ws: WebSocket, code: str, message: str, outcome: TaskOutcome | None = None) -> None:
    await send(ws, Error(**envelope(), code=code, message=message, outcome=outcome))


@app.websocket('/ws')
async def socket(ws: WebSocket):
    # The console/native client sends no Origin. Mutual HMAC authenticates both sides
    # before provider_config (containing API keys) is ever accepted.
    if not await accept_authenticated(ws):
        return
    try:
        try:
            session_provider = provider
            initial = await asyncio.wait_for(ws.receive_json(), timeout=10)
            if isinstance(initial, dict) and initial.get('type') == 'provider_config':
                fallback_raw = initial.pop('fallback', None)
                config = ProviderConfig.model_validate(initial)
                primary_provider = RealProvider(config)
                primary_provider.kwargs()
                if isinstance(fallback_raw, dict):
                    fb_config = ProviderConfig.model_validate(fallback_raw)
                    fb_provider = RealProvider(fb_config)
                    fb_provider.kwargs()
                    session_provider = FallbackProvider([primary_provider, fb_provider])
                else:
                    session_provider = primary_provider
                initial = await asyncio.wait_for(ws.receive_json(), timeout=10)
            hello = adapter.validate_python(initial)
            if not isinstance(hello, Hello):
                await error(ws, 'expected_hello', 'First message must be hello.')
                return
        except (ValidationError, ValueError, ProviderError, TimeoutError):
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
                if session_provider is None:
                    await error(ws, 'provider_required', 'Configura y guarda un proveedor real desde AresDive antes de iniciar una tarea.')
                    continue
                await run_task(ws, msg, session_provider)
            else:
                await error(ws, 'expected_task', 'Expected a dry-run task.')
    except WebSocketDisconnect:
        return


async def run_task(ws: WebSocket, task: TaskStart, selected_provider: PlannerProvider | None = None) -> None:
    task_id = new_id()
    budget = TaskBudget()
    try:
        async with asyncio.timeout(budget.max_seconds):
            await _run_task(ws, task, task_id, budget, selected_provider)
    except TaskStopped:
        outcome = TaskOutcome(task=task_id, verdict='stopped')
        await send(ws, State(**envelope(), state='idle', task=task_id, outcome=outcome))
    except ProviderError as exc:
        msg = str(exc)
        await error(ws, 'provider_error', msg,
                    outcome=TaskOutcome(task=task_id, verdict='error', reason=msg[:200] or 'provider_error'))
    except (TimeoutError, BudgetExceeded) as exc:
        code = str(exc) if isinstance(exc, BudgetExceeded) else 'time_limit'
        msg = f'Task stopped: {code}.'
        await error(ws, 'budget_exceeded', msg,
                    outcome=TaskOutcome(task=task_id, verdict='error', reason=msg[:200]))
    except (InvalidCommand, ValidationError, ValueError):
        msg = 'Invalid command or client message.'
        await error(ws, 'invalid_message', msg,
                    outcome=TaskOutcome(task=task_id, verdict='error', reason=msg))
    except OSError:
        msg = 'Audit failed; task stopped.'
        await error(ws, 'audit_error', msg,
                    outcome=TaskOutcome(task=task_id, verdict='error', reason=msg))


def _record_timing(task_id: str, mode: str, timings: dict[str, float | None], usage: dict[str, int] | None) -> None:
    path = os.environ.get('ARESDIVE_TIMINGS_PATH')
    if not path:
        return
    try:
        append_timing_record(path, {
            'task': task_id,
            'lane': 'planner',
            'mode': mode,
            'observation_ms': timings.get('observation'),
            'transport_ms': timings.get('transport'),
            'inference_ms': timings.get('inference_to_first_command'),
            'dispatch_ms': timings.get('dispatch'),
            'app_response_ms': timings.get('app_response'),
            'feedback_ms': timings.get('feedback'),
            'total_ms': timings.get('total'),
            'tokens': usage.get('total_tokens') if isinstance(usage, dict) else None,
        })
    except OSError:
        pass


async def _run_task(ws: WebSocket, task: TaskStart, task_id: str, budget: TaskBudget,
                    selected_provider: PlannerProvider | None = None) -> None:
    start = time.perf_counter()
    await send(ws, State(**envelope(), state='thinking', task=task_id))
    parser = LineParser()
    guard = StreamGuard()
    inference_ms = None
    dispatch_ms = 0.0
    app_ms = 0.0
    executed_count = 0
    simulated_count = 0
    blocked_count = 0
    blocked = frozenset(a.strip().casefold() for a in os.environ.get('ARESDIVE_BLOCKED_APPS', '').split(',') if a.strip())
    selected = selected_provider or provider
    current_observation = tuple(task.observation)
    current_epoch = task.frame_epoch
    current_screenshot = task.screenshot
    max_turns = 6 if task.mode in {'background', 'drive'} else 1
    for _turn in range(max_turns):
        reobserved = False
        stream = (selected.stream(task.text, current_observation, task.mode, screenshot=current_screenshot)
                  if isinstance(selected, (RealProvider, FallbackProvider)) else selected.stream(task.text, current_observation))
        async for chunk in cancellable_stream(ws, stream):
            if isinstance(selected, (RealProvider, FallbackProvider)) and selected.last_usage:
                budget.add_usage(
                    selected.last_usage.get('prompt_tokens', 0),
                    selected.last_usage.get('completion_tokens', 0),
                    daily=daily_tokens,
                )
            budget.add_chunk(chunk)
            clean_chunk = guard.feed(chunk)
            if guard.diverged is not None:
                raise InvalidCommand(f'Stream diverged: {guard.diverged}')
            if not clean_chunk:
                continue
            for line in parser.feed(clean_chunk):
                budget.add_step(line)
                try:
                    action = normalize(line, task.target)
                except InvalidCommand:
                    await error(ws, 'invalid_command', 'Provider produced an invalid command; discarded.')
                    continue
                verdict = evaluate(action, task.text, blocked)
                audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'evaluated')
                if verdict.decision == Decision.DENY:
                    blocked_count += 1
                    await error(ws, 'policy_denied', verdict.reason,
                                outcome=TaskOutcome(task=task_id, verdict='blocked',
                                                    executed=executed_count, simulated=simulated_count,
                                                    blocked=blocked_count, reason=verdict.reason[:200]))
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
                        await error(ws, 'confirmation_timeout', 'Confirmation expired; action cancelled.',
                                    outcome=TaskOutcome(task=task_id, verdict='blocked',
                                                        executed=executed_count, simulated=simulated_count,
                                                        blocked=blocked_count + 1, reason='Confirmation expired'))
                        return
                    if isinstance(reply, Stop):
                        audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'stopped')
                        await send(ws, State(**envelope(), state='idle', task=task_id, outcome=TaskOutcome(task=task_id, verdict='stopped', executed=executed_count, simulated=simulated_count, blocked=blocked_count)))
                        return
                    accepted = isinstance(reply, ConfirmResponse) and reply.request_id == request.id and reply.accepted
                    audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'accepted' if accepted else 'rejected')
                    if not accepted:
                        await error(ws, 'confirmation_denied', 'Confirmation rejected or invalid; action cancelled.',
                                    outcome=TaskOutcome(task=task_id, verdict='blocked',
                                                        executed=executed_count, simulated=simulated_count,
                                                        blocked=blocked_count + 1, reason='Confirmation rejected'))
                        return
                budget.check_time()
                if inference_ms is None:
                    inference_ms = elapsed(start)
                cmd = Command(**envelope(), task=task_id, target=action.target, line=action.line, frame_epoch=current_epoch)
                sent = time.perf_counter()
                await send(ws, cmd)
                dispatch_ms += elapsed(sent)
                try:
                    reply = await asyncio.wait_for(receive(ws), timeout=30)
                except asyncio.TimeoutError:
                    await error(ws, 'client_timeout', 'Timed out waiting for command result.')
                    return
                if isinstance(reply, Stop):
                    await send(ws, State(**envelope(), state='idle', task=task_id, outcome=TaskOutcome(task=task_id, verdict='stopped', executed=executed_count, simulated=simulated_count, blocked=blocked_count)))
                    return
                if not isinstance(reply, CommandResult) or reply.cmd_id != cmd.id or not reply.ok:
                    audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'failed')
                    await error(ws, 'command_failed', 'Client rejected command or returned an unexpected result.')
                    return
                audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'simulated' if task.mode == 'dry-run' else 'client_reported_success')
                if task.mode == 'dry-run':
                    simulated_count += 1
                else:
                    executed_count += 1
                app_ms += reply.app_response_ms or 0.0
                if reply.observation is not None and reply.frame_epoch is not None and reply.frame_epoch > current_epoch:
                    current_observation = tuple(reply.observation)
                    current_epoch = reply.frame_epoch
                    current_screenshot = reply.screenshot
                    reobserved = True
                    await send(ws, State(**envelope(), state='working', task=task_id))
                if action.kind == 'done':
                    if isinstance(selected, (RealProvider, FallbackProvider)) and selected.last_usage:
                        budget.add_usage(
                            selected.last_usage.get('prompt_tokens', 0),
                            selected.last_usage.get('completion_tokens', 0),
                            daily=daily_tokens,
                        )
                    timings = {'observation': None, 'transport': None, 'inference_to_first_command': inference_ms,
                               'dispatch': round(dispatch_ms, 2), 'app_response': round(app_ms, 2),
                               'feedback': None, 'total': elapsed(start)}
                    usage = budget.usage_snapshot(daily_tokens)
                    _record_timing(task_id, task.mode, timings, usage)
                    if task.mode == 'dry-run':
                        outcome = TaskOutcome(
                            task=task_id,
                            verdict='simulated' if simulated_count > 0 else 'no_safe_action',
                            simulated=simulated_count,
                            blocked=blocked_count,
                            reason=None if simulated_count > 0 else 'sin acciones seguras planificadas',
                        )
                    else:
                        outcome = TaskOutcome(
                            task=task_id,
                            verdict='executed' if executed_count > 0 else 'no_safe_action',
                            executed=executed_count,
                            blocked=blocked_count,
                            reason=None if executed_count > 0 else 'sin acciones ejecutadas',
                        )
                    await send(ws, State(**envelope(), state='done', task=task_id, timings_ms=timings,
                                         usage=usage, outcome=outcome))
                    return
        parser.finish()
        if not reobserved:
            break
    await error(ws, 'incomplete_task', 'Provider finished without a done command.',
                outcome=TaskOutcome(task=task_id, verdict='incomplete',
                                    executed=executed_count, simulated=simulated_count,
                                    blocked=blocked_count, reason='sin comando done'))


def _bind_loopback(port: int) -> pysocket.socket:
    sock = pysocket.socket(pysocket.AF_INET, pysocket.SOCK_STREAM)
    if sys.platform == 'win32' and hasattr(pysocket, 'SO_EXCLUSIVEADDRUSE'):
        sock.setsockopt(pysocket.SOL_SOCKET, pysocket.SO_EXCLUSIVEADDRUSE, 1)
    sock.bind(('127.0.0.1', port))
    sock.listen(16)
    return sock


def main() -> None:
    import argparse
    import uvicorn
    parser = argparse.ArgumentParser(description='AresDive local brain server')
    parser.add_argument('--ephemeral', action='store_true', help='Bind to an OS-assigned loopback port')
    parser.add_argument('--port', type=int, default=None, help='Explicit loopback port (default: 8765)')
    args = parser.parse_args()
    token = os.environ.get('ARESDIVE_TOKEN', '')
    if not token_valid(token):
        raise SystemExit('ARESDIVE_TOKEN must be set and at least 32 bytes long.')
    port = 0 if args.ephemeral else (args.port if args.port is not None else int(os.environ.get('ARESDIVE_PORT', '8765')))
    sock = _bind_loopback(port)
    actual_port = sock.getsockname()[1]
    print(f'ARESDIVE_READY {json.dumps({"port": actual_port})}', flush=True)
    config = uvicorn.Config(app, log_level='warning')
    server = uvicorn.Server(config)
    try:
        server.run(sockets=[sock])
    finally:
        sock.close()


if __name__ == '__main__':
    main()


