"""Per-task limits, independent of provider behavior."""
from dataclasses import dataclass, field
import time


class BudgetExceeded(ValueError):
    pass


@dataclass
class TaskBudget:
    max_steps: int = 40
    max_seconds: float = 60.0
    max_repeats: int = 3
    max_output_chars: int = 32768
    started: float = field(default_factory=time.monotonic)
    steps: int = 0
    chars: int = 0
    last_line: str | None = None
    repeats: int = 0

    def add_chunk(self, chunk: str) -> None:
        self.check_time()
        self.chars += len(chunk)
        if self.chars > self.max_output_chars:
            raise BudgetExceeded('output_limit')

    def add_step(self, line: str) -> None:
        self.check_time()
        self.steps += 1
        if self.steps > self.max_steps:
            raise BudgetExceeded('step_limit')
        self.repeats = self.repeats + 1 if line == self.last_line else 1
        self.last_line = line
        if self.repeats >= self.max_repeats:
            raise BudgetExceeded('repeated_action')

    def check_time(self) -> None:
        if time.monotonic() - self.started >= self.max_seconds:
            raise BudgetExceeded('time_limit')
