from __future__ import annotations

from collections.abc import AsyncIterator
from typing import Protocol
from .protocol import ObservedElement

class PlannerProvider(Protocol):
    def stream(self, text: str, observation: tuple[ObservedElement, ...]) -> AsyncIterator[str]: ...
