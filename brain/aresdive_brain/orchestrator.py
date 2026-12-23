# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Bounded task orchestration, independent of route registration."""
from __future__ import annotations
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from fastapi import WebSocket
    from .budget import TaskBudget
    from .protocol import TaskStart
    from .provider import PlannerProvider

async def _run_task(ws: WebSocket, task: TaskStart, task_id: str, budget: TaskBudget,
                    selected_provider: PlannerProvider | None = None,
                    refs=None) -> None:
    # Resolve service hooks at call time so endpoint configuration and test overrides persist.
    from .intent import SessionReferences, classify_intent
    from .safety.grammar import parse_line
    from .server import (
        time, send, State, envelope, LineParser, StreamGuard, os, provider, BASE_TURNS, turn_wants_screenshot, RealProvider, FallbackProvider, cancellable_stream, daily_tokens, InvalidCommand, normalize, evaluate, audit, Decision, error, TaskOutcome, ConfirmRequest, asyncio, receive, Stop, ConfirmResponse, elapsed, Command, CommandResult, valid_handoff, _record_timing, should_extend_turns, next_turn_limit
    )
    if refs is None:
        refs = SessionReferences()
    start = time.perf_counter()
    intent = classify_intent(task.text, refs)
    if intent.kind == 'stop':
        await send(ws, State(**envelope(), state='idle', task=task_id,
                             outcome=TaskOutcome(task=task_id, verdict='stopped')))
        return
    if intent.kind == 'clarify' and intent.message:
        await send(ws, State(**envelope(), state='done', task=task_id,
                             outcome=TaskOutcome(task=task_id, verdict='answered',
                                                 answer=intent.message,
                                                 reason='Se necesita aclarar la orden.')))
        return
    local_commands = list(intent.commands) if intent.kind in {'open_app', 'focus_window', 'copy', 'open_last_file'} else []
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
    async def _local_stream(lines: list[str]):
        for item in lines:
            yield item + '\n'

    def _finish_outcome() -> TaskOutcome:
        if task.mode == 'dry-run':
            return TaskOutcome(
                task=task_id,
                verdict='simulated' if simulated_count > 0 else 'answered',
                simulated=simulated_count,
                blocked=blocked_count,
                reason=None,
            )
        return TaskOutcome(
            task=task_id,
            verdict='executed' if executed_count > 0 else 'answered',
            executed=executed_count,
            blocked=blocked_count,
            reason=None,
        )

    while turn < turn_limit:
        turn += 1
        reobserved = False
        transferred = False
        is_local_turn = turn == 1 and bool(local_commands)
        shot_for_turn = current_screenshot if (turn > 1 or turn_wants_screenshot(task.text)) else None
        use_tool_calling = os.environ.get('ARESDIVE_TOOL_CALLING', '').strip() in {'1', 'true', 'yes'}
        ref_snapshot = refs.snapshot() or None
        if is_local_turn:
            stream = _local_stream(local_commands)
        elif selected is None:
            await error(ws, 'provider_required', 'Configura y guarda un proveedor real desde AresDive antes de continuar.')
            return
        elif isinstance(selected, RealProvider) and use_tool_calling:
            stream = selected.stream_batch(task.text, current_observation, task.mode, screenshot=shot_for_turn, history=history, references=ref_snapshot, context=task.context)
        elif isinstance(selected, (RealProvider, FallbackProvider)):
            stream = selected.stream(task.text, current_observation, task.mode, screenshot=shot_for_turn, history=history, references=ref_snapshot, context=task.context)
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
                try:
                    _, parsed_arg = parse_line(action.line)
                except InvalidCommand:
                    parsed_arg = ''
                refs.update_from_command(
                    action.kind,
                    parsed_arg,
                    new_app=current_target.app if transferred else None,
                    new_window=current_target.window if transferred else None,
                )
                history_entry: dict = {'action': action.line, 'ok': True}
                if reply.result is not None:
                    history_entry['result'] = reply.result[:8192]
                history.append(history_entry)
                progress_notes.append(action.line)
                audit(task_id, action.kind, verdict.risk.name, verdict.decision.value, 'simulated' if task.mode == 'dry-run' else 'client_reported_success')
                if action.kind not in {'say', 'note', 'done', 'list_windows', 'find_app', 'find_files'}:
                    if task.mode == 'dry-run':
                        simulated_count += 1
                    else:
                        executed_count += 1
                app_ms += reply.app_response_ms or 0.0
                if reply.result is not None and action.kind in {'list_windows', 'find_app', 'find_files', 'read_file', 'remember', 'forget'}:
                    reobserved = True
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
                    final_outcome = _finish_outcome()
                    _record_timing(
                        task_id,
                        task.mode,
                        timings,
                        usage,
                        lane='local' if is_local_turn else 'planner',
                        verdict=final_outcome.verdict,
                        tool_calling=bool(not is_local_turn and use_tool_calling),
                    )
                    await send(ws, State(**envelope(), state='done', task=task_id, timings_ms=timings,
                                         usage=usage, outcome=final_outcome))
                    return
            if transferred:
                break
        if is_local_turn and consecutive_failures == 0:
            timings = {'observation': None, 'transport': None, 'inference_to_first_command': 0.0,
                       'dispatch': round(dispatch_ms, 2), 'app_response': round(app_ms, 2),
                       'feedback': None, 'total': elapsed(start)}
            usage = budget.usage_snapshot(daily_tokens)
            final_outcome = _finish_outcome()
            _record_timing(
                task_id,
                task.mode,
                timings,
                usage,
                lane='local',
                verdict=final_outcome.verdict,
                tool_calling=False,
            )
            await send(ws, State(**envelope(), state='done', task=task_id, timings_ms=timings,
                                 usage=usage, outcome=final_outcome))
            return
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

