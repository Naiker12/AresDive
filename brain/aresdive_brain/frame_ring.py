"""Compatibility import for live frame buffering."""
import sys
from .live import frame_ring as _implementation
sys.modules[__name__] = _implementation
