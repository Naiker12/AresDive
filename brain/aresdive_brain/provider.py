from __future__ import annotations

import asyncio
import json
from collections.abc import AsyncIterator
from typing import Protocol
from .protocol import ObservedElement

class PlannerProvider(Protocol):
    def stream(self, text: str, observation: tuple[ObservedElement, ...]) -> AsyncIterator[str]: ...

class FakeProvider:
    async def stream(self, text: str, observation: tuple[ObservedElement, ...]) -> AsyncIterator[str]:
        # Deterministic and independent of external services or user-provided commands.
        output = "say " + json.dumps("Hola. Soy AresDive en modo de simulación.", ensure_ascii=False) + "\n"
        output += "done " + json.dumps("Tarea simulada completada.", ensure_ascii=False) + "\n"
        for start in range(0, len(output), 7):
            await asyncio.sleep(0)
            yield output[start:start + 7]
