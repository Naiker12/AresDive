"""Conservative policy for the phase-1 simulation.

The current protocol has no trusted observation or semantic action metadata.
GUI actions therefore require explicit approval; code execution is disabled.
"""
from dataclasses import dataclass
from enum import IntEnum, Enum
from .grammar import parse_line
from .protocol import Target


class Risk(IntEnum):
    R0 = 0
    R1 = 1
    R2 = 2
    R3 = 3


class Decision(str, Enum):
    ALLOW = 'allow'
    CONFIRM = 'confirm'
    DENY = 'deny'


@dataclass(frozen=True)
class Action:
    line: str
    kind: str
    target: Target
    origin: str = 'tool'  # Planner output is never treated as a user instruction.


@dataclass(frozen=True)
class Verdict:
    risk: Risk
    decision: Decision
    reason: str


READ_ONLY = frozenset({'say', 'note', 'done', 'task', 'wait', 'point', 'circle', 'arrow', 'highlight', 'clear'})
GUI = frozenset({'move', 'click', 'double', 'drag', 'scroll', 'type', 'press', 'hold', 'release', 'focus', 'select', 'open'})


def normalize(line: str, target: Target) -> Action:
    kind, _ = parse_line(line)
    return Action(line=line, kind=kind, target=target.model_copy(deep=True))


def evaluate(action: Action, user_intent: str, blocked_apps: frozenset[str] = frozenset(),
             suggested_risk: Risk = Risk.R0) -> Verdict:
    # Verify the normalized representation; a caller cannot relabel a command.
    try:
        parsed_kind, _ = parse_line(action.line)
    except ValueError:
        return Verdict(Risk.R3, Decision.DENY, 'Comando inválido.')
    if parsed_kind != action.kind or action.origin not in {'user', 'screen', 'tool'}:
        return Verdict(Risk.R3, Decision.DENY, 'Acción o procedencia inválida.')
    if action.target.app and action.target.app.casefold() in blocked_apps:
        return Verdict(Risk.R3, Decision.DENY, 'Aplicación bloqueada.')
    if action.kind == 'run_program' or action.kind not in READ_ONLY | GUI:
        return Verdict(Risk.R3, Decision.DENY, 'Ejecución de código o acción no permitida.')
    if not user_intent.strip():
        return Verdict(Risk.R3, Decision.DENY, 'Falta la intención del usuario.')
    # The semantic effect of GUI commands cannot be determined from coordinates,
    # keys or untrusted text. Do not claim intent matches without evidence.
    floor = Risk.R3 if action.kind in GUI else Risk.R0
    risk = max(floor, suggested_risk)
    if risk >= Risk.R2 or (action.origin != 'user' and risk >= Risk.R1):
        return Verdict(risk, Decision.CONFIRM, 'Efecto o vínculo con la intención no verificable; requiere aprobación explícita.')
    return Verdict(risk, Decision.ALLOW, 'Acción de simulación sin efecto externo.')
