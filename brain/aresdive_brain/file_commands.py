# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Portable filename policy, mirrored by the native exclusive-create implementation."""
import re

_NAME = re.compile(r'[A-Za-z0-9_-]+\.(?:html|md|txt|svg)\Z')
_RESERVED = {'CON', 'PRN', 'AUX', 'NUL'} | {f'{p}{i}' for p in ('COM', 'LPT') for i in range(1, 10)}


def valid_filename(name: str) -> bool:
    return len(name) <= 100 and bool(_NAME.fullmatch(name)) and name.split('.')[0].upper() not in _RESERVED
