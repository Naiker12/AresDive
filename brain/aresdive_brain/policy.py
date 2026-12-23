"""Compatibility import for :mod:`aresdive_brain.safety.policy`."""
import sys
from .safety import policy as _implementation
sys.modules[__name__] = _implementation
