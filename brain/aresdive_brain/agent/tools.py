# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Single batched tool schema (`execute_batch`) inspired by Benson's JarvisPrompts."""
from __future__ import annotations

import json
from typing import Any
from urllib.parse import urlparse

SUPPORTED_OPS = frozenset({
    "create_file",
    "open_file",
    "open_app",
    "open_url",
    "find_app",
    "find_files",
    "list_windows",
    "focus_window",
    "read_file",
    "remember",
    "forget",
    "ui_press",
    "ui_set_value",
    "click",
    "double_click",
    "right_click",
    "drag",
    "scroll",
    "type_text",
    "hotkey",
    "wait_for",
    "read_text",
})

EXECUTE_BATCH_TOOL: dict[str, Any] = {
    "type": "function",
    "function": {
        "name": "execute_batch",
        "description": (
            "Ejecuta un lote ordenado de acciones en Windows. Devuelve el resultado "
            "de cada paso y la nueva observación de la pantalla en la misma conversación."
        ),
        "parameters": {
            "type": "object",
            "additionalProperties": False,
            "properties": {
                "actions": {
                    "type": "array",
                    "maxItems": 8,
                    "items": {
                        "type": "object",
                        "additionalProperties": False,
                        "required": ["op"],
                        "properties": {
                            "op": {"type": "string", "enum": sorted(SUPPORTED_OPS)},
                            "filename": {"type": "string"},
                            "content": {"type": "string"},
                            "app": {"type": "string", "description": "Nombre de la app del menú Inicio (open_app / focus_window)."},
                            "query": {"type": "string", "description": "Texto a buscar para find_app o find_files."},
                            "file_id": {"type": "string", "description": "ID opaco devuelto por find_files (ej. f1)."},
                            "url": {"type": "string", "description": "URL http/https (open_url)."},
                            "id": {"type": "integer", "minimum": 1, "description": "ID de control UI Automation."},
                            "x": {"type": "integer"},
                            "y": {"type": "integer"},
                            "x2": {"type": "integer"},
                            "y2": {"type": "integer"},
                            "dx": {"type": "integer"},
                            "dy": {"type": "integer"},
                            "text": {"type": "string"},
                            "keys": {"type": "string", "description": "Atajo como CTRL+S, ALT+TAB, WIN+E."},
                            "ms": {"type": "integer", "minimum": 0, "maximum": 10000},
                        },
                    },
                },
                "say": {"type": "string", "description": "Mensaje breve para el usuario."},
                "done": {"type": "boolean", "description": "true solo cuando la tarea terminó."},
                "expect": {
                    "type": "string",
                    "description": "Texto visible esperado en pantalla para verificar done=true.",
                },
            },
            "required": ["actions", "done"],
        },
    },
}


def validate_url(url: str) -> bool:
    """Allow only absolute http/https URLs without embedded credentials."""
    try:
        parsed = urlparse(url.strip())
    except ValueError:
        return False
    return (
        parsed.scheme in {"http", "https"}
        and bool(parsed.netloc)
        and parsed.username is None
        and parsed.password is None
    )


def _q(text: str) -> str:
    return json.dumps(text, ensure_ascii=False)


def batch_action_to_line(action: dict[str, Any]) -> str:
    """Translate a structured `execute_batch` action into an AresDive command line."""
    op = str(action.get("op", "")).strip()
    if op in {"create_file", "open_file"}:
        from ..file_commands import valid_filename
        name = str(action.get("filename", ""))
        if not valid_filename(name):
            raise ValueError("Nombre de archivo inválido")
        if op == "open_file":
            return f"open_file {_q(name)}"
        content = str(action.get("content", ""))
        if not content or len(content.encode('utf-8')) > 100_000:
            raise ValueError("Contenido inválido")
        return f"create_file {_q(name)} {_q(content)}"
    if op == "open_app":
        app = str(action.get("app") or action.get("text") or "").strip()
        if not app:
            raise ValueError("open_app requiere 'app'.")
        return f"open_app {_q(app)}"
    if op == "find_app":
        query = str(action.get("query") or action.get("app") or action.get("text") or "").strip()
        if not query:
            raise ValueError("find_app requiere 'query'.")
        return f"find_app {_q(query)}"
    if op == "find_files":
        query = str(action.get("query") or action.get("text") or "").strip()
        if not query:
            raise ValueError("find_files requiere 'query'.")
        return f"find_files {_q(query)}"
    if op == "remember":
        fact = str(action.get("text") or "").strip()
        if not fact or len(fact) > 240:
            raise ValueError("remember requiere 'text' (máx. 240 caracteres).")
        return f"remember {_q(fact)}"
    if op == "forget":
        query = str(action.get("query") or action.get("text") or "").strip()
        if not query:
            raise ValueError("forget requiere 'query' o 'text'.")
        return f"forget {_q(query)}"
    if op == "read_file":
        import re
        file_id = str(action.get("file_id") or action.get("text") or "").strip()
        if not re.fullmatch(r"f[1-9][0-9]*", file_id):
            raise ValueError("read_file requiere un 'file_id' válido devuelto por find_files (ej. f1).")
        return f"read_file {_q(file_id)}"
    if op == "list_windows":
        return "list_windows"
    if op == "focus_window":
        app = str(action.get("app") or action.get("query") or action.get("text") or "").strip()
        if not app:
            raise ValueError("focus_window requiere 'app'.")
        return f"focus_window {_q(app)}"
    if op == "open_url":
        url = str(action.get("url") or action.get("text") or "").strip()
        if not validate_url(url):
            raise ValueError("open_url solo admite URLs http o https válidas.")
        return f"open_url {_q(url)}"
    if op == "ui_press":
        eid = int(action["id"])
        return f"press #{eid}"
    if op == "ui_set_value":
        eid = int(action["id"])
        text = str(action.get("text", ""))
        return f"type #{eid} {_q(text)}"
    if op == "click":
        return f"click {int(action['x'])} {int(action['y'])}"
    if op == "double_click":
        return f"double {int(action['x'])} {int(action['y'])}"
    if op == "right_click":
        return f"click {int(action['x'])} {int(action['y'])} right"
    if op == "drag":
        return f"drag {int(action['x'])} {int(action['y'])} {int(action['x2'])} {int(action['y2'])}"
    if op == "scroll":
        x = int(action.get("x", 0))
        y = int(action.get("y", 0))
        dx = int(action.get("dx", 0))
        dy = int(action.get("dy", -3))
        return f"scroll {x} {y} {dx} {dy}"
    if op == "type_text":
        text = str(action.get("text", ""))
        if not text:
            raise ValueError("type_text requiere 'text'.")
        return f"type {_q(text)}"
    if op == "hotkey":
        keys = str(action.get("keys") or action.get("text") or "").strip().upper()
        if not keys:
            raise ValueError("hotkey requiere 'keys'.")
        return f"press {keys}"
    if op == "wait_for":
        ms = max(0, min(10000, int(action.get("ms", 500))))
        return f"wait {ms}"
    if op == "read_text":
        return "note \"read_text\""
    raise ValueError(f"Operación no soportada: {op}")
