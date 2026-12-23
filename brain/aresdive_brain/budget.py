# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Compatibility import for :mod:`aresdive_brain.safety.budget`."""
import sys
from .safety import budget as _implementation
sys.modules[__name__] = _implementation
