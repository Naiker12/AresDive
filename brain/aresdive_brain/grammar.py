"""Compatibility import for :mod:`aresdive_brain.safety.grammar`."""
import sys
from .safety import grammar as _implementation
sys.modules[__name__] = _implementation
