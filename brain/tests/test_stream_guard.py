# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
from __future__ import annotations

from aresdive_brain.policy import is_high_risk_text
from aresdive_brain.stream_guard import Delta, StreamGuard


def test_stream_guard_dedups_reorders_and_detects_divergence():
    guard = StreamGuard()
    # Out-of-order arrival: offset 12 arrives before offset 0 on initial attempt (0)
    assert guard.feed(Delta('done "ok"\n', offset=12, attempt=0)) == ""
    assert guard.missing == 1
    out = guard.feed(Delta('click 10 20\n', offset=0, attempt=0))
    assert out == 'click 10 20\ndone "ok"\n'
    assert guard.missing == 0

    # Duplicate chunk at offset 0 is dropped instead of clicking twice
    assert guard.feed(Delta('click 10 20\n', offset=0, attempt=0)) == ""
    assert guard.repeats == 1

    # Retried attempt (1) that agrees on prefix only emits new suffix
    assert guard.feed(Delta('click 10 20\ndone "ok"\nsay "fin"\n', offset=0, attempt=1)) == 'say "fin"\n'
    assert guard.restarts == 1

    # Retried attempt (2) that contradicts already executed command stops with diverged
    assert guard.feed(Delta('click 99 99\n', offset=0, attempt=2)) == ""
    assert guard.diverged is not None


def test_anti_homoglyph_and_invisible_char_risk_detection():
    assert is_high_risk_text("eliminar archivo") is True
    assert is_high_risk_text("send_button") is True
    # Zero-width space + Cyrillic 'Ѕ' and 'е' spoofing "Send"
    assert is_high_risk_text("Ѕе\u200bnd message") is True
    # Turkish dotted capital İ spoofing "SUBMIT"
    assert is_high_risk_text("SUBMİT") is True
    # Fullwidth compatibility form
    assert is_high_risk_text("Ｐａｓｓｗｏｒｄ") is True
    # Safe accented past tense "pagó" is not treated as "pago"
    assert is_high_risk_text("él ya pagó ayer") is False
    assert is_high_risk_text("abrir bloc de notas") is False


def test_stream_guard_preserves_intentional_repeated_commands():
    guard = StreamGuard()
    out1 = guard.feed(Delta("scroll DOWN 3\n", offset=0, attempt=0))
    out2 = guard.feed(Delta("scroll DOWN 3\n", offset=14, attempt=0))
    assert out1 == "scroll DOWN 3\n"
    assert out2 == "scroll DOWN 3\n"
    assert guard.repeats == 0
    assert guard.diverged is None

    # Plain str chunks (without Delta offsets) also preserve intentional repeats
    plain = StreamGuard()
    assert plain.feed("scroll DOWN 3\n") == "scroll DOWN 3\n"
    assert plain.feed("scroll DOWN 3\n") == "scroll DOWN 3\n"
    assert plain.diverged is None

