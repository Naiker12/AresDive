# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Per-task and daily token limits, independent of provider behavior."""
from dataclasses import dataclass, field
from datetime import date
import os
import time


class BudgetExceeded(ValueError):
    pass


def _env_int(name: str, default: int) -> int:
    try:
        value = int(os.environ.get(name, str(default)))
        return value if value > 0 else default
    except ValueError:
        return default


@dataclass
class DailyTokenBudget:
    max_daily_tokens: int = field(default_factory=lambda: _env_int('ARESDIVE_MAX_DAILY_TOKENS', 250_000))
    day: date = field(default_factory=date.today)
    used_tokens: int = 0

    def _roll_day(self) -> None:
        today = date.today()
        if today != self.day:
            self.day = today
            self.used_tokens = 0

    def record(self, total_tokens: int) -> None:
        self._roll_day()
        if total_tokens > 0:
            self.used_tokens += total_tokens
        if self.used_tokens > self.max_daily_tokens:
            raise BudgetExceeded('daily_token_limit')

    def snapshot(self) -> int:
        self._roll_day()
        return self.used_tokens


daily_tokens = DailyTokenBudget()


@dataclass
class TaskBudget:
    max_steps: int = 40
    max_seconds: float = 300.0
    max_repeats: int = 3
    max_output_chars: int = 32768
    max_tokens: int = field(default_factory=lambda: _env_int('ARESDIVE_MAX_TASK_TOKENS', 32_000))
    started: float = field(default_factory=lambda: time.monotonic())
    _paused_at: float | None = field(default=None, repr=False)
    _paused_total: float = field(default=0.0, repr=False)
    steps: int = 0
    chars: int = 0
    last_line: str | None = None
    repeats: int = 0
    prompt_tokens: int = 0
    completion_tokens: int = 0

    def pause(self) -> None:
        if self._paused_at is None:
            self._paused_at = time.monotonic()

    def resume(self) -> None:
        if self._paused_at is not None:
            self._paused_total += max(0.0, time.monotonic() - self._paused_at)
            self._paused_at = None

    def elapsed_seconds(self) -> float:
        now = time.monotonic()
        active_pause = max(0.0, now - self._paused_at) if self._paused_at is not None else 0.0
        return max(0.0, (now - self.started) - self._paused_total - active_pause)

    @property
    def total_tokens(self) -> int:
        return self.prompt_tokens + self.completion_tokens

    def add_usage(self, prompt_tokens: int = 0, completion_tokens: int = 0,
                  daily: DailyTokenBudget | None = None) -> None:
        p = max(0, int(prompt_tokens or 0))
        c = max(0, int(completion_tokens or 0))
        prev_total = self.total_tokens
        self.prompt_tokens = p
        self.completion_tokens = c
        delta = self.total_tokens - prev_total
        if self.total_tokens > self.max_tokens:
            raise BudgetExceeded('token_limit')
        if daily is not None and delta > 0:
            daily.record(delta)

    def usage_snapshot(self, daily: DailyTokenBudget | None = None) -> dict[str, int] | None:
        if self.total_tokens == 0:
            return None
        snap = {
            'prompt_tokens': self.prompt_tokens,
            'completion_tokens': self.completion_tokens,
            'total_tokens': self.total_tokens,
        }
        if daily is not None:
            snap['daily_tokens'] = daily.snapshot()
        return snap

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
        if self.elapsed_seconds() >= self.max_seconds:
            raise BudgetExceeded('time_limit')


# Adaptive turn budget ported from Benson's TurnBudgetPolicy.cs (MIT License).
BASE_TURNS = 30
EXTENSION_TURNS = 10
HARD_CAP_TURNS = 60
PROGRESS_WINDOW = 6
MIN_DISTINCT_PROGRESS = 3


def should_extend_turns(
    turn: int,
    limit: int,
    progress_notes: list[str],
    consecutive_failures: int = 0,
    unchanged_streak: int = 0,
) -> bool:
    if turn < limit or limit >= HARD_CAP_TURNS:
        return False
    if consecutive_failures >= 2 or unchanged_streak >= 2:
        return False
    recent = progress_notes[-PROGRESS_WINDOW:]
    distinct = {" ".join(n.lower().split()) for n in recent if n and n.strip()}
    return len(distinct) >= MIN_DISTINCT_PROGRESS


def next_turn_limit(current_limit: int) -> int:
    return min(HARD_CAP_TURNS, max(BASE_TURNS, current_limit) + EXTENSION_TURNS)
