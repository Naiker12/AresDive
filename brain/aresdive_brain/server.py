from __future__ import annotations

import asyncio
import base64
import hmac
import json
import os
import socket as pysocket
import sys
import time
from collections import OrderedDict
from pathlib import Path
from typing import Callable
from fastapi import FastAPI, WebSocket, WebSocketDisconnect
from pydantic import ValidationError
from .agent import turn_wants_screenshot
from .auth import accept_authenticated, token_valid
from .budget import BASE_TURNS, BudgetExceeded, TaskBudget, daily_tokens, next_turn_limit, should_extend_turns
from .frame_ring import ChangeGate, FrameRing, ScreenFrame
from .grammar import InvalidCommand, LineParser
from .live import (
    LIVE_SYSTEM_PROMPT,
    LIVE_TOOLS,
    LiveStartRequest,
    create_live_adapter,
    gate_tool_call,
    is_stop_utterance,
)
from .stream_guard import StreamGuard
from .policy import Decision, evaluate, normalize
from .protocol import (Command, CommandResult, ConfirmRequest, ConfirmResponse, Error,
                       Hello, State, Stop, Target, TaskOutcome, TaskStart, adapter, envelope, new_id)
from .metrics import append_timing_record
from .provider import PlannerProvider
from .real_provider import FallbackProvider, ProviderConfig, ProviderError, RealProvider
from .speech import MAX_AUDIO_BYTES, speech_kwargs, synthesize, test_audio, transcribe

app = FastAPI(title='AresDive Brain', docs_url=None, redoc_url=None, openapi_url=None)
# Optional injection point used by deterministic protocol tests. Production sessions
# must send their real provider profile from the native client.
provider: PlannerProvider | None = None
live_adapter_factory: Callable[[LiveStartRequest], object] = create_live_adapter

MAX_LIVE_AUDIO_CHUNK_BYTES = 512 * 1024
MAX_LIVE_FRAME_URL_CHARS = 2_000_000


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


def live_connection_error(exc: Exception) -> str:
    if isinstance(exc, ProviderError):
        return str(exc)
    status = getattr(getattr(exc, "response", None), "status_code", None)
    reason = getattr(getattr(exc, "rcvd", None), "reason", "").lower()
    if status in (401, 403) or "api key" in reason or "permission" in reason:
        return "El proveedor rechazó la clave o su permiso para En vivo. Revisa Modelos."
    if status == 429 or "quota" in reason or "billing" in reason:
        return "El proveedor rechazó la sesión por un límite de cuota o facturación."
    if "model" in reason or "not supported" in reason:
        return "El modelo seleccionado no está disponible para En vivo."
    return "No se pudo conectar con el proveedor en vivo. Comprueba la red y el modelo."


def valid_handoff(reply: CommandResult, kind: str, mode: str, target: Target,
                  epoch: int, blocked: frozenset[str]) -> bool:
    new = reply.new_target
    return bool(
        new and reply.ok and kind == "open_app" and mode == "drive"
        and new.device == target.device and new.app and new.app.strip()
        and new.app.casefold() not in blocked and new.window and new.window.strip()
        and new.window != target.window and reply.frame_epoch is not None
        and reply.frame_epoch > epoch and reply.observation is not None
    )


@app.websocket('/live')
async def live_socket(ws: WebSocket):
    """Authenticated opt-in Live/Realtime voice + differential frame session.

    Every tool call emitted by Gemini Live or OpenAI Realtime (`act`, `draw`, `say`)
    is routed through `gate_tool_call` (same grammar, app exclusions, and R2/R3
    single-use confirmation cards as `/ws`).
    """
    if not await accept_authenticated(ws):
        return
    task_id = new_id()
    live_adapter = None
    send_lock = asyncio.Lock()

    async def ws_send_dict(payload: dict) -> None:
        async with send_lock:
            await ws.send_json(payload)

    async def ws_send_msg(message) -> None:
        await ws_send_dict(message.model_dump())

    try:
        try:
            raw_start = await asyncio.wait_for(ws.receive_json(), timeout=10)
            req = LiveStartRequest.model_validate(raw_start)
        except (ValidationError, ValueError, TimeoutError):
            await ws_send_msg(
                Error(
                    **envelope(),
                    code='invalid_message',
                    message='Solicitud de inicio Live no válida.',
                    outcome=TaskOutcome(task=task_id, verdict='error', reason='invalid_live_start'),
                )
            )
            return

        if not req.consent_granted:
            await ws_send_msg(
                Error(
                    **envelope(),
                    code='consent_required',
                    message='El modo Live requiere consentimiento explícito para enviar audio y pantalla.',
                    outcome=TaskOutcome(
                        task=task_id,
                        verdict='blocked',
                        blocked=1,
                        reason='Falta consentimiento explícito para modo Live',
                    ),
                )
            )
            return

        try:
            live_adapter = live_adapter_factory(req)
            await live_adapter.connect(system_instruction=LIVE_SYSTEM_PROMPT, tools=LIVE_TOOLS)
        except Exception as exc:
            # Never forward WebSocket headers, raw exceptions or credential-bearing URLs.
            msg = live_connection_error(exc)
            await ws_send_msg(
                Error(
                    **envelope(),
                    code='provider_error',
                    message=msg,
                    outcome=TaskOutcome(task=task_id, verdict='error', reason=msg[:200] or 'live_connect_error'),
                )
            )
            return

        await ws_send_dict(
            {
                'type': 'live_ready',
                'task': task_id,
                'provider': req.provider,
                'model': req.model.strip(),
            }
        )

        gate = ChangeGate()
        ring = FrameRing(size=8)
        blocked_apps = frozenset(
            a.strip().casefold() for a in os.environ.get('ARESDIVE_BLOCKED_APPS', '').split(',') if a.strip()
        )
        state = {
            'target': req.target,
            'frame_epoch': req.frame_epoch,
            'intent': req.user_intent.strip(),
            'heard_stop': False,
            'executed': 0,
            'simulated': 0,
            'blocked': 0,
            'frames_skipped': 0,
        }
        answered_calls: OrderedDict[str, dict] = OrderedDict()
        confirm_queue: asyncio.Queue[ConfirmResponse | None] = asyncio.Queue()
        cmd_result_queue: asyncio.Queue[CommandResult | None] = asyncio.Queue()
        stop_event = asyncio.Event()
        cmd_processed = asyncio.Event()
        cmd_processed.set()
        received_cmds: set[str] = set()
        state['awaiting_cmd'] = None

        async def wait_or_stop(queue: asyncio.Queue, timeout_s: float):
            getter = asyncio.create_task(queue.get())
            stopper = asyncio.create_task(stop_event.wait())
            try:
                done, _ = await asyncio.wait(
                    {getter, stopper},
                    timeout=timeout_s,
                    return_when=asyncio.FIRST_COMPLETED,
                )
                if not done:
                    raise asyncio.TimeoutError()
                if stopper in done:
                    return None
                return getter.result()
            finally:
                for pending in (getter, stopper):
                    if not pending.done():
                        pending.cancel()
                await asyncio.gather(getter, stopper, return_exceptions=True)

        async def client_reader() -> None:
            while not stop_event.is_set():
                try:
                    incoming = await ws.receive()
                except WebSocketDisconnect:
                    stop_event.set()
                    return
                if incoming.get('type') == 'websocket.disconnect':
                    stop_event.set()
                    return
                if incoming.get('bytes') is not None:
                    pcm = incoming['bytes']
                    if len(pcm) <= MAX_LIVE_AUDIO_CHUNK_BYTES:
                        state['heard_stop'] = False
                        await live_adapter.send_audio(pcm, 16_000)
                    continue
                text_data = incoming.get('text')
                if not text_data:
                    continue
                try:
                    payload = json.loads(text_data)
                except ValueError:
                    continue
                if not isinstance(payload, dict):
                    continue
                msg_type = payload.get('type')
                if msg_type == 'stop':
                    # Wait deterministically if a CommandResult already arrived so executed/simulated
                    # counters and tool_results reflect commands that completed before stop.
                    if state['awaiting_cmd'] is not None and state['awaiting_cmd'] in received_cmds:
                        try:
                            await asyncio.wait_for(cmd_processed.wait(), timeout=1.0)
                        except asyncio.TimeoutError:
                            pass
                    state['heard_stop'] = True
                    stop_event.set()
                    return
                if msg_type == 'audio':
                    b64 = payload.get('pcm_b64', '')
                    rate = payload.get('sample_rate', 16_000)
                    if isinstance(b64, str) and b64 and isinstance(rate, int) and 8_000 <= rate <= 48_000:
                        try:
                            pcm = base64.b64decode(b64, validate=True)
                        except ValueError:
                            continue
                        if len(pcm) <= MAX_LIVE_AUDIO_CHUNK_BYTES:
                            state['heard_stop'] = False
                            await live_adapter.send_audio(pcm, rate)
                elif msg_type == 'frame':
                    data_url = payload.get('data_url', '')
                    if not isinstance(data_url, str) or not data_url or len(data_url) > MAX_LIVE_FRAME_URL_CHARS:
                        continue
                    try:
                        frame = ScreenFrame.from_data_url(data_url)
                    except ValueError:
                        continue
                    keep, _, _ = gate.check(frame)
                    ring.push(frame)
                    if keep:
                        await live_adapter.send_frame(frame)
                    else:
                        state['frames_skipped'] += 1
                elif msg_type == 'intent':
                    text = payload.get('text', '')
                    if isinstance(text, str) and text.strip():
                        if is_stop_utterance(text):
                            state['heard_stop'] = True
                            await ws_send_dict({'type': 'live_interrupted', 'reason': 'user_stop'})
                        else:
                            state['heard_stop'] = False
                            state['intent'] = text.strip()[:4096]
                            await live_adapter.send_text(state['intent'])
                elif msg_type == 'target_update':
                    raw_target = payload.get('target')
                    raw_epoch = payload.get('frame_epoch')
                    try:
                        if isinstance(raw_target, dict):
                            state['target'] = Target.model_validate(raw_target)
                        if isinstance(raw_epoch, int) and raw_epoch >= 0:
                            state['frame_epoch'] = raw_epoch
                    except ValidationError:
                        continue
                elif msg_type == 'confirm_response':
                    try:
                        await confirm_queue.put(ConfirmResponse.model_validate(payload))
                    except ValidationError:
                        continue
                elif msg_type == 'command_result':
                    try:
                        parsed_res = CommandResult.model_validate(payload)
                        received_cmds.add(parsed_res.cmd_id)
                        await cmd_result_queue.put(parsed_res)
                    except ValidationError:
                        continue

        async def upstream_events() -> None:
            async for ev in live_adapter.events():
                if stop_event.is_set():
                    return
                if ev.kind == 'closed':
                    stop_event.set()
                    return
                if ev.kind == 'error':
                    await ws_send_msg(
                        Error(
                            **envelope(),
                            code='provider_error',
                            message=ev.text or 'Error en sesión Live.',
                        )
                    )
                    continue
                if ev.kind == 'transcript_in':
                    if ev.text.strip():
                        if is_stop_utterance(ev.text):
                            state['heard_stop'] = True
                            await ws_send_dict({'type': 'live_interrupted', 'reason': 'user_stop'})
                        else:
                            state['heard_stop'] = False
                            state['intent'] = ev.text.strip()[:4096]
                        await ws_send_dict(
                            {
                                'type': 'live_transcript',
                                'role': 'user',
                                'text': ev.text,
                                'final': ev.final,
                            }
                        )
                elif ev.kind == 'transcript_out':
                    if not state['heard_stop'] and ev.text:
                        await ws_send_dict(
                            {
                                'type': 'live_transcript',
                                'role': 'assistant',
                                'text': ev.text,
                                'final': ev.final,
                            }
                        )
                elif ev.kind == 'audio_out':
                    if req.speak and not state['heard_stop'] and ev.audio:
                        await ws_send_dict(
                            {
                                'type': 'live_audio',
                                'pcm_b64': base64.b64encode(ev.audio).decode('ascii'),
                                'sample_rate': 24_000,
                            }
                        )
                elif ev.kind in {'interrupted', 'tool_cancel'} or (ev.kind == 'activity' and ev.active):
                    await ws_send_dict({'type': 'live_interrupted', 'reason': 'barge_in'})
                elif ev.kind == 'tool_call':
                    if ev.call_id and ev.call_id in answered_calls:
                        await live_adapter.send_tool_result(
                            ev.call_id, ev.name, answered_calls[ev.call_id]
                        )
                        continue
                    if state['heard_stop']:
                        stopped_res = {'results': ['refused: user said stop']}
                        if ev.call_id:
                            answered_calls[ev.call_id] = stopped_res
                        await live_adapter.send_tool_result(ev.call_id, ev.name, stopped_res)
                        continue

                    verdicts = gate_tool_call(
                        ev,
                        state['intent'],
                        state['target'],
                        blocked_apps,
                    )
                    line_results: list[str] = []
                    batch_denied = False
                    for verdict in verdicts:
                        if batch_denied:
                            line_results.append('skipped: an earlier action in this batch was denied')
                            continue
                        kind = verdict.line.split()[0] if verdict.line.strip() else ev.name
                        audit(task_id, kind, verdict.risk or 'R3', verdict.decision, 'live_evaluated')
                        if verdict.decision == 'deny':
                            state['blocked'] += 1
                            batch_denied = True
                            line_results.append(f'denied: {verdict.reason}')
                            await ws_send_dict(
                                {
                                    'type': 'live_action_blocked',
                                    'line': verdict.line,
                                    'reason': verdict.reason,
                                }
                            )
                            continue
                        if verdict.decision == 'confirm':
                            if req.mode == 'dry-run':
                                state['simulated'] += 1
                                line_results.append(f'{verdict.line} (simulated_confirm)')
                                continue
                            confirm_req = ConfirmRequest(
                                **envelope(),
                                task=task_id,
                                action=verdict.line,
                                target=state['target'],
                                risk=verdict.risk or 'R3',
                                reason=verdict.reason,
                                timeout_s=20,
                            )
                            await ws_send_msg(confirm_req)
                            try:
                                reply = await wait_or_stop(confirm_queue, confirm_req.timeout_s)
                            except asyncio.TimeoutError:
                                state['blocked'] += 1
                                batch_denied = True
                                audit(task_id, kind, verdict.risk or 'R3', 'confirm', 'timeout')
                                line_results.append('denied: confirmation_timeout')
                                await ws_send_dict(
                                    {
                                        'type': 'live_action_blocked',
                                        'line': verdict.line,
                                        'reason': 'Confirmation expired',
                                    }
                                )
                                continue
                            if reply is None:
                                return
                            accepted = reply.request_id == confirm_req.id and reply.accepted
                            audit(
                                task_id,
                                kind,
                                verdict.risk or 'R3',
                                'confirm',
                                'accepted' if accepted else 'rejected',
                            )
                            if not accepted:
                                state['blocked'] += 1
                                batch_denied = True
                                line_results.append('denied: confirmation_rejected')
                                await ws_send_dict(
                                    {
                                        'type': 'live_action_blocked',
                                        'line': verdict.line,
                                        'reason': 'Confirmation rejected',
                                    }
                                )
                                continue

                        cmd = Command(
                            **envelope(),
                            task=task_id,
                            target=state['target'],
                            line=verdict.line,
                            frame_epoch=state['frame_epoch'],
                        )
                        cmd_processed.clear()
                        state['awaiting_cmd'] = cmd.id
                        try:
                            await ws_send_msg(cmd)
                            try:
                                cmd_reply = await wait_or_stop(cmd_result_queue, 30.0)
                            except asyncio.TimeoutError:
                                batch_denied = True
                                line_results.append('error: client_timeout')
                                continue
                            if cmd_reply is None:
                                return
                            if cmd_reply.cmd_id != cmd.id or not cmd_reply.ok:
                                batch_denied = True
                                line_results.append(f"error: {cmd_reply.error or 'command_failed'}")
                                continue
                            if cmd_reply.new_target is not None or (kind == "open_app" and req.mode == "drive"):
                                if not valid_handoff(cmd_reply, kind, req.mode, state["target"], state["frame_epoch"], blocked_apps):
                                    await ws_send_msg(Error(**envelope(), code="command_failed", message="Cambio de ventana no válido."))
                                    stop_event.set()
                                    return
                                state["target"] = cmd_reply.new_target
                                batch_denied = True  # Remaining actions were planned for the previous window.
                                line_results.append(f"active window: {state['target'].app}; plan again")
                            if cmd_reply.frame_epoch is not None and cmd_reply.frame_epoch > state['frame_epoch']:
                                state['frame_epoch'] = cmd_reply.frame_epoch
                            if kind not in {'say', 'note', 'done'}:
                                if req.mode == 'dry-run':
                                    state['simulated'] += 1
                                else:
                                    state['executed'] += 1
                            line_results.append(f'{verdict.line} (ok)')
                        finally:
                            state['awaiting_cmd'] = None
                            cmd_processed.set()

                    tool_payload = {'results': line_results}
                    if ev.call_id:
                        answered_calls[ev.call_id] = tool_payload
                        while len(answered_calls) > 64:
                            answered_calls.popitem(last=False)
                    await live_adapter.send_tool_result(ev.call_id, ev.name, tool_payload)

        reader_task = asyncio.create_task(client_reader())
        events_task = asyncio.create_task(upstream_events())
        try:
            await asyncio.wait({reader_task, events_task}, return_when=asyncio.FIRST_COMPLETED)
        finally:
            stop_event.set()
            for t in (reader_task, events_task):
                if not t.done():
                    t.cancel()
            await asyncio.gather(reader_task, events_task, return_exceptions=True)

        if state['heard_stop']:
            outcome = TaskOutcome(
                task=task_id,
                verdict='stopped',
                executed=state['executed'],
                simulated=state['simulated'],
                blocked=state['blocked'],
            )
            try:
                await ws_send_msg(State(**envelope(), state='idle', task=task_id, outcome=outcome))
            except Exception:
                pass
    except WebSocketDisconnect:
        return
    finally:
        if live_adapter is not None:
            await live_adapter.close()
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
    parser = LineParser(limit=110_000)
    guard = StreamGuard()
    inference_ms = None
    dispatch_ms = 0.0
    app_ms = 0.0
    if any(word in task.text.casefold() for word in ("diseña", "diseñar", "landing", "create_file", "crea un archivo", "design")):
        budget.max_output_chars = max(budget.max_output_chars, 131_072)
    invalid_lines: list[str] = []
    valid_count = 0
    executed_count = 0
    simulated_count = 0
    blocked_count = 0
    blocked = frozenset(a.strip().casefold() for a in os.environ.get('ARESDIVE_BLOCKED_APPS', '').split(',') if a.strip())
    selected = selected_provider or provider
    current_target = task.target
    current_observation = tuple(task.observation)
    current_epoch = task.frame_epoch
    current_screenshot = task.screenshot
    history: list[dict] = []
    progress_notes: list[str] = []
    consecutive_failures = 0
    active_mode = task.mode in {'background', 'drive', 'actuar', 'live'}
    turn_limit = BASE_TURNS if active_mode else 1
    turn = 0
    while turn < turn_limit:
        turn += 1
        reobserved = False
        transferred = False
        shot_for_turn = current_screenshot if (turn > 1 or turn_wants_screenshot(task.text)) else None
        use_tool_calling = os.environ.get('ARESDIVE_TOOL_CALLING', '').strip() in {'1', 'true', 'yes'}
        if isinstance(selected, RealProvider) and use_tool_calling:
            stream = selected.stream_batch(task.text, current_observation, task.mode, screenshot=shot_for_turn, history=history)
        elif isinstance(selected, (RealProvider, FallbackProvider)):
            stream = selected.stream(task.text, current_observation, task.mode, screenshot=shot_for_turn, history=history)
        else:
            stream = selected.stream(task.text, current_observation)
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
                    action = normalize(line, current_target)
                except InvalidCommand:
                    invalid_lines.append(line)
                    continue
                valid_count += 1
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
                    budget.pause()
                    try:
                        reply = await asyncio.wait_for(receive(ws), timeout=request.timeout_s)
                    except asyncio.TimeoutError:
                        audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'timeout')
                        await error(ws, 'confirmation_timeout', 'Confirmation expired; action cancelled.',
                                    outcome=TaskOutcome(task=task_id, verdict='blocked',
                                                        executed=executed_count, simulated=simulated_count,
                                                        blocked=blocked_count + 1, reason='Confirmation expired'))
                        return
                    finally:
                        budget.resume()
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
                    err_text = reply.error if isinstance(reply, CommandResult) and reply.error else 'acción rechazada o fallida'
                    history.append({'action': action.line, 'ok': False, 'error': str(err_text)[:200]})
                    consecutive_failures += 1
                    if consecutive_failures <= 2 and task.mode in {'background', 'drive', 'actuar', 'live'}:
                        reobserved = True
                        break
                    await error(ws, 'command_failed', 'Client rejected command or returned an unexpected result.')
                    return
                if reply.new_target is not None or (action.kind == "open_app" and task.mode == "drive"):
                    if not valid_handoff(reply, action.kind, task.mode, current_target, current_epoch, blocked):
                        await error(ws, "command_failed", "Cambio de ventana no válido.")
                        return
                    current_target = reply.new_target
                    current_screenshot = None
                    transferred = True
                consecutive_failures = 0
                history.append({'action': action.line, 'ok': True})
                progress_notes.append(action.line)
                audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'simulated' if task.mode == 'dry-run' else 'client_reported_success')
                if action.kind not in {'say', 'note', 'done'}:
                    if task.mode == 'dry-run':
                        simulated_count += 1
                    else:
                        executed_count += 1
                app_ms += reply.app_response_ms or 0.0
                if reply.observation is not None and reply.frame_epoch is not None and reply.frame_epoch > current_epoch:
                    current_observation = tuple(reply.observation)
                    current_epoch = reply.frame_epoch
                    # Preserve the last valid screenshot when the screen did not change.
                    if reply.screenshot is not None:
                        current_screenshot = reply.screenshot
                    reobserved = True
                    await send(ws, State(**envelope(), state='working', task=task_id))
                if transferred:
                    history[-1]["active_app"] = current_target.app
                    break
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
                            verdict='simulated' if simulated_count > 0 else 'answered',
                            simulated=simulated_count,
                            blocked=blocked_count,
                            reason=None,
                        )
                    else:
                        outcome = TaskOutcome(
                            task=task_id,
                            verdict='executed' if executed_count > 0 else 'answered',
                            executed=executed_count,
                            blocked=blocked_count,
                            reason=None,
                        )
                    await send(ws, State(**envelope(), state='done', task=task_id, timings_ms=timings,
                                         usage=usage, outcome=outcome))
                    return
            if transferred:
                break
        if transferred:
            # Discard any buffered lines, retry offsets and stale coordinates from the old window.
            parser = LineParser(limit=110_000)
            guard = StreamGuard()
            continue
        try:
            parser.finish()
        except InvalidCommand:
            if valid_count:
                raise
            invalid_lines.append(parser.buffer)
        if invalid_lines and not valid_count:
            await send(ws, State(**envelope(), state='done', task=task_id,
                outcome=TaskOutcome(task=task_id, verdict='answered', answer='\n'.join(invalid_lines)[:32768],
                                    reason='El modelo respondió sin usar el formato de comandos.')))
            return
        if not reobserved:
            break
        if active_mode and should_extend_turns(turn, turn_limit, progress_notes, consecutive_failures):
            turn_limit = next_turn_limit(turn_limit)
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


