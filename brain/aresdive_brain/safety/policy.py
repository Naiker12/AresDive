# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Conservative policy gate with anti-homoglyph / invisible-character risk detection."""
import re
import unicodedata
from dataclasses import dataclass
from enum import IntEnum, Enum
from .grammar import parse_line
from ..protocol import Target

# Ported from Freefall `decide/local.py`: strips invisible format characters,
# folds NFKC lookalikes, strips combining marks (SUBMİT -> submit), and maps
# Cyrillic/Greek homoglyphs (Ѕеnd -> send) so hostile UI labels cannot hide
# irreversible actions (send, delete, pay, credentials).
_INVISIBLE = re.compile(
    "[\u00ad\u034f\u061c\u115f\u1160\u17b4\u17b5\u180b-\u180f\u200b-\u200f\u202a-\u202e"
    "\u2060-\u206f\u3164\ufe00-\ufe0f\ufeff\uffa0]"
)
_LOOKALIKES = str.maketrans(
    {
        "а": "a", "в": "b", "е": "e", "ё": "e", "з": "3", "і": "i", "ї": "i", "ј": "j",
        "к": "k", "м": "m", "н": "h", "о": "o", "р": "p", "с": "c", "т": "t", "у": "y",
        "х": "x", "ѕ": "s", "ԁ": "d", "ԛ": "q", "ԝ": "w", "һ": "h", "ӏ": "l", "α": "a",
        "β": "b", "ε": "e", "η": "n", "ι": "i", "κ": "k", "ν": "v", "ο": "o", "ρ": "p",
        "τ": "t", "υ": "u", "χ": "x", "ϲ": "c", "ϳ": "j",
    }
)
_MARKED_SAFE = re.compile(r"\bpagó\b")
_RISKY_EN_ES = re.compile(
    r"\b(send(?:s|ing)?|sent|submit(?:s|ting)?|delet(?:e|es|ing|ions?)|remov(?:e|es|ing|al)|"
    r"eras(?:e|es|ing)|trash(?:es|ing)?|permanently|uninstall(?:s|ing)?|format|rm\s+-rf|drop\s+table|"
    r"buy(?:s|ing)?|purchas(?:e|es|ing)|pay(?:s|ing)?|payments?|checkout|transfer(?:s|ring)?|"
    r"passwords?|passcodes?|credentials?|(?:api|secret|private)\s+keys?|sign(?:s|ing)?[\s-]*in|log(?:s|ging)?[\s-]*in|"
    r"envía|enviar|envia|manda|mandar|borra|borrar|elimina|eliminar|compra|comprar|paga|pagar|"
    r"publica|publicar|transfiere|transferir|suprimir|pago|pagos|contraseña|contraseñas|"
    r"iniciar\s+sesión|darse\s+de\s+baja|cancelar\s+(?:la\s+)?suscripción|realizar\s+pedido)\b",
    re.I,
)


def _strip_marks(text: str) -> str:
    decomposed = unicodedata.normalize("NFD", text)
    return unicodedata.normalize("NFC", "".join(c for c in decomposed if unicodedata.category(c) != "Mn"))


def is_high_risk_text(text: str) -> bool:
    """Detect irreversible/sensitive keywords across Unicode compatibility & homoglyph forms."""
    folded = _INVISIBLE.sub("", unicodedata.normalize("NFKC", text)).casefold().replace("_", " ")
    for variant in (folded, _strip_marks(_MARKED_SAFE.sub(" ", folded))):
        if _RISKY_EN_ES.search(variant) or _RISKY_EN_ES.search(variant.translate(_LOOKALIKES)):
            return True
    return False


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


READ_ONLY = frozenset({'say', 'note', 'done', 'task', 'wait', 'point', 'circle', 'arrow', 'highlight', 'clear', 'list_windows', 'find_app', 'find_files'})
REVERSIBLE = frozenset({'open_app', 'open_url', 'scroll', 'move'})
GUI = frozenset({'click', 'double', 'drag', 'type', 'press', 'hold', 'release', 'focus', 'focus_window', 'select', 'open', 'create_file', 'open_file', 'read_file', 'remember', 'forget'})


def normalize(line: str, target: Target) -> Action:
    kind, _ = parse_line(line)
    return Action(line=line, kind=kind, target=target.model_copy(deep=True))


def evaluate(action: Action, user_intent: str, blocked_apps: frozenset[str] = frozenset(),
             suggested_risk: Risk = Risk.R0) -> Verdict:
    # Verify the normalized representation; a caller cannot relabel a command.
    try:
        parsed_kind, parsed_arg = parse_line(action.line)
    except ValueError:
        return Verdict(Risk.R3, Decision.DENY, 'Comando inválido.')
    if parsed_kind != action.kind or action.origin not in {'user', 'screen', 'tool'}:
        return Verdict(Risk.R3, Decision.DENY, 'Acción o procedencia inválida.')
    if action.target.app and action.target.app.casefold() in blocked_apps:
        return Verdict(Risk.R3, Decision.DENY, 'Aplicación bloqueada.')
    if action.kind == 'focus_window' and blocked_apps:
        requested = parsed_arg.strip().casefold()
        if requested in blocked_apps or f'{requested}.exe' in blocked_apps:
            return Verdict(Risk.R3, Decision.DENY, 'Aplicación bloqueada.')
    if action.kind == 'run_program' or action.kind not in READ_ONLY | REVERSIBLE | GUI:
        return Verdict(Risk.R3, Decision.DENY, 'Ejecución de código o acción no permitida.')
    if not user_intent.strip():
        return Verdict(Risk.R3, Decision.DENY, 'Falta la intención del usuario.')
    if action.kind in {'create_file', 'open_file'}:
        return Verdict(Risk.R2, Decision.CONFIRM, '¿Confirmas crear este archivo en Documentos/AresDive?' if action.kind == 'create_file' else '¿Confirmas abrir la vista protegida de este archivo?')
    if action.kind == 'read_file':
        return Verdict(Risk.R2, Decision.CONFIRM, '¿Confirmas leer este archivo y enviarlo al modelo?')
    if action.kind == 'remember':
        return Verdict(Risk.R2, Decision.CONFIRM, '¿Confirmas guardar esto en tu memoria local?')
    if action.kind == 'forget':
        return Verdict(Risk.R2, Decision.CONFIRM, '¿Confirmas olvidar este dato de tu memoria local?')
    sensitive = is_high_risk_text(action.line) or is_high_risk_text(user_intent)
    if sensitive and action.kind in REVERSIBLE | GUI:
        floor = Risk.R3
    elif action.kind in GUI:
        floor = Risk.R2
    elif action.kind in REVERSIBLE:
        floor = Risk.R1
    else:
        floor = Risk.R0
    risk = max(floor, suggested_risk)
    if risk >= Risk.R3:
        return Verdict(risk, Decision.CONFIRM, 'Esta acción puede enviar, borrar o modificar algo importante. ¿La confirmo?')
    if risk >= Risk.R2:
        return Verdict(risk, Decision.CONFIRM, '¿Quieres que ejecute esta acción en la ventana actual?')
    if risk == Risk.R1:
        return Verdict(risk, Decision.ALLOW, 'Acción reversible permitida automáticamente.')
    return Verdict(risk, Decision.ALLOW, 'Acción de lectura sin efecto externo.')
