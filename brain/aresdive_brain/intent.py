# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Deterministic local intent routing and per-session references (no LLM call)."""
from __future__ import annotations

import json
import re
import unicodedata
from dataclasses import dataclass, field
from typing import Literal

from .file_commands import valid_filename

IntentKind = Literal[
    "stop",
    "open_app",
    "focus_window",
    "copy",
    "open_last_file",
    "clarify",
    "none",
]

_BLOCKED_APP_TOKENS = (
    "cmd",
    "powershell",
    "pwsh",
    "terminal",
    "wt",
    "regedit",
    "regedt32",
    "wscript",
    "cscript",
    "mshta",
    "rundll32",
    "regsvr32",
    "msiexec",
    "bash",
    "wsl",
    "python",
    "node",
    "ruby",
    "perl",
    "install",
    "setup",
    "unins",
)

# Normalized alias -> canonical safe app name accepted by Rust `open.rs`.
_BUILTIN_APP_ALIASES: dict[str, str] = {
    "calculadora": "Calculadora",
    "la calculadora": "Calculadora",
    "calculator": "Calculadora",
    "calc": "Calculadora",
    "bloc de notas": "Bloc de notas",
    "el bloc de notas": "Bloc de notas",
    "notepad": "Bloc de notas",
    "explorador": "Explorador",
    "el explorador": "Explorador",
    "explorador de archivos": "Explorador",
    "el explorador de archivos": "Explorador",
    "explorer": "Explorador",
    "file explorer": "Explorador",
    "navegador": "Navegador",
    "el navegador": "Navegador",
    "browser": "Navegador",
    "the browser": "Navegador",
}

_STOP_PHRASES = frozenset({
    "para",
    "parar",
    "deten",
    "detente",
    "alto",
    "stop",
    "cancela",
    "cancelar",
    "cancel",
})

_COPY_PHRASES = frozenset({
    "copia",
    "copiar",
    "copialo",
    "copia eso",
    "copia esto",
    "copy",
    "copy that",
    "copy this",
})

_OPEN_LAST_FILE_PHRASES = frozenset({
    "abrelo",
    "abrela",
    "abre el ultimo archivo",
    "abrir el ultimo archivo",
    "abre el archivo",
    "open it",
    "open the last file",
})

_FOCUS_LAST_WINDOW_PHRASES = frozenset({
    "vuelve ahi",
    "regresa ahi",
    "cambia ahi",
    "ve ahi",
    "vuelve alli",
    "vuelve a la ventana anterior",
    "ventana anterior",
    "go back there",
    "switch back",
})

_COMPOUND_MARKERS = (" y ", " and ", " luego ", " despues ", " then ", " pero ", " but ", ";", "\n")

_OPEN_PREFIXES = (
    "abre ",
    "abrir ",
    "open ",
    "inicia ",
    "iniciar ",
    "lanza ",
    "lanzar ",
)

_FOCUS_PREFIXES = (
    "vuelve a ",
    "vuelve al ",
    "regresa a ",
    "regresa al ",
    "cambia a ",
    "cambia al ",
    "ve a ",
    "ve al ",
    "pasa a ",
    "pasa al ",
    "enfoca ",
    "focus ",
    "switch to ",
    "go back to ",
)

_REFERENCE_HINT_RE = re.compile(
    r"\b(ahi|alli|esa ventana|ese archivo|esa app|abrelo|abrela|en ella|en el|there|that window|that file|open it)\b"
)


def normalize_text(raw: str) -> str:
    """Lowercase, fold Spanish accents, drop punctuation, collapse whitespace."""
    decomposed = unicodedata.normalize("NFD", raw.strip().casefold())
    stripped = "".join(ch for ch in decomposed if unicodedata.category(ch) != "Mn")
    cleaned = re.sub(r"[^\w\s]+", " ", stripped)
    return " ".join(cleaned.split())


def _is_blocked_app(name: str) -> bool:
    norm = normalize_text(name)
    if not norm or any(ch in name for ch in ("/", "\\", ":")):
        return True
    tokens = set(norm.split())
    return any(tok in tokens or (len(tok) >= 4 and tok in norm) for tok in _BLOCKED_APP_TOKENS)


def _q(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)


def _strip_article(name: str) -> str:
    for art in ("el ", "la ", "los ", "las ", "the "):
        if name.startswith(art) and len(name) > len(art):
            return name[len(art):].strip()
    return name


def _is_compound(raw: str, normalized: str) -> bool:
    if "," in raw or ";" in raw or "\n" in raw:
        return True
    padded = f" {normalized} "
    return any(marker in padded for marker in _COMPOUND_MARKERS)


@dataclass
class SessionReferences:
    """Short-lived per-session context for resolving pronouns ('ábrelo', 'ahí')."""

    last_app: str | None = None
    last_window: str | None = None
    last_file: str | None = None
    history_apps: list[str] = field(default_factory=list)

    def update_target(self, app: str | None, window: str | None) -> None:
        if app and app.strip():
            clean_app = app.strip()
            if self.last_app != clean_app:
                if clean_app in self.history_apps:
                    self.history_apps.remove(clean_app)
                self.history_apps.append(clean_app)
                if len(self.history_apps) > 8:
                    self.history_apps.pop(0)
            self.last_app = clean_app
        if window and window.strip():
            self.last_window = window.strip()

    def update_from_command(
        self,
        kind: str,
        arg: str,
        *,
        new_app: str | None = None,
        new_window: str | None = None,
    ) -> None:
        if kind in {"open_app", "focus_window"}:
            self.update_target(new_app or arg, new_window)
        elif kind in {"create_file", "open_file"}:
            first_token = arg.split(" ", 1)[0]
            try:
                filename = json.loads(first_token)
            except ValueError:
                filename = arg.strip().strip('"')
            if isinstance(filename, str) and valid_filename(filename):
                self.last_file = filename

    def snapshot(self) -> dict[str, str]:
        data: dict[str, str] = {}
        if self.last_app:
            data["last_app"] = self.last_app
        if self.last_window:
            data["last_window"] = self.last_window
        if self.last_file:
            data["last_file"] = self.last_file
        return data


@dataclass(frozen=True)
class IntentResult:
    kind: IntentKind
    commands: tuple[str, ...] = ()
    message: str | None = None
    resolved_from_reference: bool = False
    confidence: str = "none"


def has_reference_hint(text: str) -> bool:
    return bool(_REFERENCE_HINT_RE.search(normalize_text(text)))


def _match_known_apps(candidate: str, known_apps: tuple[str, ...]) -> list[str]:
    norm_cand = _strip_article(normalize_text(candidate))
    if not norm_cand or _is_blocked_app(norm_cand):
        return []
    exact = [app for app in known_apps if _strip_article(normalize_text(app)) == norm_cand]
    if exact:
        return [a for a in exact if not _is_blocked_app(a)]
    partial = [app for app in known_apps if norm_cand in normalize_text(app) and not _is_blocked_app(app)]
    return partial


def classify_intent(
    text: str,
    refs: SessionReferences | None = None,
    *,
    known_apps: tuple[str, ...] = (),
) -> IntentResult:
    """Classify clear single-step local intents without calling any model.

    When in doubt (compound instructions, unknown apps, ambiguous verbs), returns
    `kind="none"` so the request passes to the planner model.
    """
    raw = text.strip()
    if not raw or len(raw) > 256:
        return IntentResult(kind="none")
    norm = normalize_text(raw)
    if not norm:
        return IntentResult(kind="none")

    if norm in _STOP_PHRASES:
        return IntentResult(
            kind="stop",
            message="Tarea detenida.",
            confidence="exact",
        )

    if _is_compound(raw, norm):
        return IntentResult(kind="none")

    if norm in _COPY_PHRASES:
        return IntentResult(
            kind="copy",
            commands=("press CTRL+C",),
            confidence="exact",
        )

    if norm in _OPEN_LAST_FILE_PHRASES:
        if refs and refs.last_file and valid_filename(refs.last_file):
            return IntentResult(
                kind="open_last_file",
                commands=(f"open_file {_q(refs.last_file)}",),
                resolved_from_reference=True,
                confidence="reference",
            )
        return IntentResult(
            kind="clarify",
            message="No tengo ningún archivo reciente en esta sesión. ¿Cuál quieres abrir?",
            confidence="ambiguous",
        )

    if norm in _FOCUS_LAST_WINDOW_PHRASES:
        if refs and refs.last_app and not _is_blocked_app(refs.last_app):
            return IntentResult(
                kind="focus_window",
                commands=(f"focus_window {_q(refs.last_app)}",),
                resolved_from_reference=True,
                confidence="reference",
            )
        return IntentResult(
            kind="clarify",
            message="No tengo una ventana anterior registrada en esta sesión. ¿A cuál quieres volver?",
            confidence="ambiguous",
        )

    # Check open_app
    for prefix in _OPEN_PREFIXES:
        if norm.startswith(prefix) and len(norm) > len(prefix):
            target = norm[len(prefix):].strip()
            if _is_blocked_app(target):
                return IntentResult(kind="none")
            if target in _BUILTIN_APP_ALIASES:
                canonical = _BUILTIN_APP_ALIASES[target]
                return IntentResult(
                    kind="open_app",
                    commands=(f"open_app {_q(canonical)}",),
                    confidence="exact",
                )
            if known_apps:
                matches = _match_known_apps(target, known_apps)
                if len(matches) == 1:
                    return IntentResult(
                        kind="open_app",
                        commands=(f"open_app {_q(matches[0])}",),
                        confidence="exact",
                    )
                if len(matches) > 1:
                    listed = ", ".join(matches[:4])
                    return IntentResult(
                        kind="clarify",
                        message=f"Encontré varias aplicaciones que coinciden: {listed}. ¿Cuál quieres abrir?",
                        confidence="ambiguous",
                    )
            return IntentResult(kind="none")

    # Check focus_window
    for prefix in _FOCUS_PREFIXES:
        if norm.startswith(prefix) and len(norm) > len(prefix):
            target = _strip_article(norm[len(prefix):].strip())
            if not target or len(target) > 80 or _is_blocked_app(target):
                return IntentResult(kind="none")
            # Avoid stealing web navigation requests like "ve a youtube.com"
            if "." in raw or "http" in target:
                return IntentResult(kind="none")
            if target in {"ahi", "alli", "eso", "esa ventana", "there"}:
                if refs and refs.last_app and not _is_blocked_app(refs.last_app):
                    return IntentResult(
                        kind="focus_window",
                        commands=(f"focus_window {_q(refs.last_app)}",),
                        resolved_from_reference=True,
                        confidence="reference",
                    )
                return IntentResult(
                    kind="clarify",
                    message="No tengo una ventana anterior registrada en esta sesión. ¿A cuál quieres volver?",
                    confidence="ambiguous",
                )
            return IntentResult(
                kind="focus_window",
                commands=(f"focus_window {_q(target)}",),
                confidence="exact",
            )

    return IntentResult(kind="none")
