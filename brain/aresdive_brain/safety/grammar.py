# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
from __future__ import annotations

import json
import re


class InvalidCommand(ValueError):
    pass


# Strings use JSON escaping; all other tokens are separated by whitespace.
_TOKEN = re.compile(r'"(?:[^"\\\x00-\x1f]|\\(?:["\\/bfnrt]|u[0-9a-fA-F]{4}))*"|[^\s"]+')
_INTEGER = re.compile(r'-?(?:0|[1-9][0-9]*)\Z')
_ELEMENT = re.compile(r'#[1-9][0-9]*\Z')
_FILE_ID = re.compile(r'f[1-9][0-9]*\Z')
_KEY = re.compile(r'[A-Za-z0-9_]+(?:\+[A-Za-z0-9_]+)*\Z')
_ID = re.compile(r'[A-Za-z0-9_][A-Za-z0-9_.:-]*\Z')


def parse_line(line: str) -> tuple[str, str]:
    """Validate a Windows command and return its name and original arguments.

    Text-only commands return their decoded text as the second value for
    compatibility with the console client. Validation never executes commands.
    """
    matches = list(_TOKEN.finditer(line))
    pos = 0
    for match in matches:
        if line[pos:match.start()].strip():
            raise InvalidCommand('Invalid token or quoted string')
        if match.start() > 0 and not line[match.start() - 1].isspace():
            raise InvalidCommand('Tokens must be separated by whitespace')
        pos = match.end()
    if line[pos:].strip() or not matches:
        raise InvalidCommand('Invalid or empty command')
    tokens = [m.group() for m in matches]
    name, args = tokens[0], tokens[1:]

    def number(value: str) -> bool:
        return bool(_INTEGER.fullmatch(value))

    def positive(value: str) -> bool:
        return number(value) and int(value) > 0

    def nonnegative(value: str) -> bool:
        return number(value) and int(value) >= 0

    def element(value: str) -> bool:
        return bool(_ELEMENT.fullmatch(value))

    def quoted(value: str) -> bool:
        return value.startswith('"') and bool(json.loads(value))

    def coords(values: list[str]) -> bool:
        return all(number(v) for v in values)

    def key(value: str) -> bool:
        return bool(_KEY.fullmatch(value))

    valid = False
    if name in {'say', 'note', 'done', 'open', 'open_app', 'open_url', 'find_app', 'focus_window', 'find_files', 'remember', 'forget'}:
        valid = len(args) == 1 and quoted(args[0])
        if valid and name == 'open_url':
            from ..agent.tools import validate_url
            valid = validate_url(json.loads(args[0]))
        if valid and name == 'remember':
            valid = len(json.loads(args[0])) <= 240
    elif name == 'read_file':
        valid = len(args) == 1 and quoted(args[0]) and bool(_FILE_ID.fullmatch(json.loads(args[0])))
    elif name == 'list_windows':
        valid = not args
    elif name in {'create_file', 'open_file'}:
        from ..file_commands import valid_filename
        valid = len(args) == (2 if name == 'create_file' else 1) and quoted(args[0]) and valid_filename(json.loads(args[0]))
        if valid and name == 'create_file':
            valid = quoted(args[1]) and len(json.loads(args[1]).encode('utf-8')) <= 100_000
    elif name == 'move' or name == 'double':
        valid = len(args) == 2 and coords(args)
    elif name == 'click':
        valid = (2 <= len(args) <= 4 and coords(args[:2]) and
                 (len(args) == 2 or (len(args) == 3 and (args[2] in {'left', 'right', 'middle'} or (args[2].startswith('x') and positive(args[2][1:])))) or
                  (len(args) == 4 and args[2] in {'left', 'right', 'middle'} and args[3].startswith('x') and positive(args[3][1:]))))
    elif name in {'drag', 'arrow', 'highlight'}:
        valid = len(args) == 4 and coords(args) and (name != 'highlight' or (positive(args[2]) and positive(args[3])))
    elif name == 'scroll':
        valid = (len(args) == 4 and coords(args)) or (len(args) == 3 and element(args[0]) and coords(args[1:]))
    elif name == 'type':
        valid = (len(args) == 1 and quoted(args[0])) or (len(args) == 2 and element(args[0]) and quoted(args[1]))
    elif name == 'press':
        valid = len(args) == 1 and (element(args[0]) or key(args[0]))
    elif name in {'hold', 'release'}:
        valid = len(args) == 1 and key(args[0])
    elif name in {'focus', 'select'}:
        valid = len(args) == 1 and element(args[0])
    elif name == 'wait':
        valid = len(args) == 1 and nonnegative(args[0])
    elif name == 'point':
        valid = ((len(args) in {1, 2} and element(args[0]) and (len(args) == 1 or quoted(args[1]))) or
                 (len(args) in {2, 3} and coords(args[:2]) and (len(args) == 2 or quoted(args[2]))))
    elif name == 'circle':
        valid = len(args) == 3 and coords(args[:2]) and positive(args[2])
    elif name == 'clear':
        valid = not args
    elif name == 'task':
        valid = (len(args) == 2 and ((args[0] == 'add' and quoted(args[1])) or
                 (args[0] in {'activate', 'done'} and bool(_ID.fullmatch(args[1])))))
    elif name == 'run_program':
        valid = len(args) == 1 and bool(_ID.fullmatch(args[0]))
    if not valid:
        raise InvalidCommand(f'Invalid or unsupported command: {name}')
    if name in {'say', 'note', 'done', 'open', 'open_app', 'open_url', 'find_app', 'focus_window', 'find_files', 'read_file', 'remember', 'forget'}:
        return name, json.loads(args[0])
    return name, line[matches[0].end():].strip()


class LineParser:
    def __init__(self, limit: int = 4096):
        self.buffer = ''
        self.limit = limit

    def feed(self, chunk: str) -> list[str]:
        self.buffer += chunk
        lines = self.buffer.split('\n')
        self.buffer = lines.pop()
        if len(self.buffer) > self.limit or any(len(line) > self.limit for line in lines):
            raise InvalidCommand('Line too long')
        return [line.rstrip('\r') for line in lines if line.strip()]

    def finish(self) -> None:
        if self.buffer.strip():
            raise InvalidCommand('Incomplete command line')


