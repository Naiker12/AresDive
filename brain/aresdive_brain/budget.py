"""Compatibility import for :mod:`aresdive_brain.safety.budget`."""
import sys
from .safety import budget as _implementation
sys.modules[__name__] = _implementation
