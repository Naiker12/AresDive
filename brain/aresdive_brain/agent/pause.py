"""Pause/resume policy ported from Benson's PausePolicy.cs (MIT License)."""
from __future__ import annotations

import re

PAUSED_STATUS_LABEL = "En pausa: moviste el ratón"
EXPIRY_SECONDS = 300.0
RESUME_NOTE = (
    "NOTA: El usuario movió el ratón y luego pidió continuar. "
    "La pantalla puede haber cambiado; vuelve a comprobar antes de actuar."
)

_RESUME_PHRASES = frozenset({
    "continue",
    "resume",
    "proceed",
    "keep going",
    "go on",
    "go ahead",
    "continua",
    "continuar",
    "sigue",
    "seguir",
    "reanuda",
    "reanudar",
    "prosigue",
    "dale",
    "puedes continuar",
    "sigue con eso",
})

_FILLERS = frozenset({
    "ok", "okay", "vale", "bueno", "por", "favor", "please", "now", "ahora",
    "si", "yes", "yeah", "hey", "ares", "aresdive", "y", "entonces", "then",
})

_TOKEN_RE = re.compile(r"[a-záéíóúüñ0-9']+", re.IGNORECASE)


def _normalize_token(tok: str) -> str:
    return (
        tok.lower()
        .replace("á", "a")
        .replace("é", "e")
        .replace("í", "i")
        .replace("ó", "o")
        .replace("ú", "u")
        .replace("ü", "u")
    )


def is_resume_command(raw: str | None) -> bool:
    """Return True for a short 'continue / resume' utterance in Spanish or English."""
    if not raw or not raw.strip():
        return False
    tokens = [_normalize_token(m.group(0)) for m in _TOKEN_RE.finditer(raw.replace("\u2019", "'"))]
    filtered = [t for t in tokens if t not in _FILLERS]
    if not filtered or len(filtered) > 5:
        return False
    return " ".join(filtered) in _RESUME_PHRASES
