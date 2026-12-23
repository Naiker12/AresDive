# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Smart screenshot policy ported from Benson's ScreenshotPolicy.cs (MIT License)."""
from __future__ import annotations

import math
import re

STANDARD_JPEG_QUALITY = 65
HIGH_RES_JPEG_QUALITY = 80

_VISUAL_CUES = re.compile(
    r"\b(pantalla|screen|imagen|image|gráfico|grafico|chart|graph|botón|boton|button|"
    r"ventana|window|página|pagina|page|pestaña|tab|señala|point|circle|highlight|arrow|"
    r"mira|look at|see on|qué hay en|que hay en|describe|resume esto|summarize this|"
    r"traduce esto|translate this|lee esto|read this)\b",
    re.IGNORECASE,
)

_PURE_NON_VISUAL = re.compile(
    r"^(?:hola|buenos?\s+d[ií]as|buenas?\s+(?:tardes|noches)|gracias|qué\s+hora|"
    r"que\s+hora|qué\s+día|que\s+dia|quién\s+eres|quien\s+eres|hi|hello|thanks|"
    r"what\s+time|what\s+day)\b",
    re.IGNORECASE,
)


def is_pure_non_visual(text: str) -> bool:
    """True for brief greetings/clock/identity questions that never need a screenshot."""
    stripped = (text or "").strip()
    if not stripped or _VISUAL_CUES.search(stripped):
        return False
    return bool(_PURE_NON_VISUAL.search(stripped)) and len(stripped) <= 80


def turn_wants_screenshot(
    text: str,
    *,
    every_turn: bool = True,
    forced: bool = False,
) -> bool:
    """Decide whether to attach a screenshot on this turn."""
    if forced:
        return True
    if is_pure_non_visual(text):
        return False
    return every_turn or bool(_VISUAL_CUES.search(text or ""))


def estimated_image_tokens(width: int, height: int) -> int:
    """One visual token per 28×28 pixel patch (rounded up per side)."""
    if width <= 0 or height <= 0:
        return 0
    return math.ceil(width / 28.0) * math.ceil(height / 28.0)
