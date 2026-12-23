# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Compatibility import for :mod:`aresdive_brain.safety.stream_guard`."""
import sys
from .safety import stream_guard as _implementation
sys.modules[__name__] = _implementation
