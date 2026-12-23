# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Post-done verification helper ported from Benson's CompletionCheck.cs (MIT)."""
from __future__ import annotations

from typing import Sequence
from ..protocol import ObservedElement


def search_terms(expected: str | None) -> list[str]:
    """Return search phrases ordered from most specific to shortest opening words."""
    if not expected or not expected.strip():
        return []
    flat = expected.split()
    if not flat:
        return []
    full = " ".join(flat)
    terms: list[str] = []
    if len(full) <= 60:
        terms.append(full)
    if len(flat) > 4:
        terms.append(" ".join(flat[:4]))
    if not terms:
        terms.append(full[:60])
    return terms


def check_expect(
    expect: str | None,
    observation: Sequence[ObservedElement],
) -> tuple[bool, str]:
    """Verify whether expected text appears in the observed UI elements.

    Returns `(True, reason)` when there is no expectation or a match is found.
    """
    terms = search_terms(expect)
    if not terms:
        return True, "sin texto esperado"
    haystack = " ".join(e.name.casefold() for e in observation if e.name)
    for term in terms:
        if term.casefold() in haystack:
            return True, f"confirmado en pantalla: {term}"
    shown = (expect or "").strip()[:60]
    return False, f"no se encontró \"{shown}\" en pantalla"
