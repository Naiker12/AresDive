# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
from __future__ import annotations

import pytest
from pydantic import ValidationError

from aresdive_brain.metrics import (
    append_timing_record,
    load_timing_records,
    percentile,
    summarize_timings,
)
from aresdive_brain.protocol import TaskOutcome


def test_percentile_and_summary():
    assert percentile([], 50) is None
    assert percentile([10, 20, 30, 40], 50) == 25.0
    assert percentile([10, 20, 30, 40], 95) == 38.5


def test_jsonl_timing_roundtrip(tmp_path):
    log = tmp_path / "timings.jsonl"
    append_timing_record(log, {"task": "t1", "inference_ms": 120.0, "total_ms": 300.0})
    append_timing_record(log, {"task": "t2", "inference_ms": 220.0, "total_ms": 500.0})
    records = load_timing_records(log)
    assert len(records) == 2
    summary = summarize_timings(records)
    assert summary["inference_ms"] == {"count": 2, "p50": 170.0, "p95": 215.0}
    assert summary["observation_ms"] == {"count": 0, "p50": None, "p95": None}


def test_task_outcome_coherence():
    ok_exec = TaskOutcome(task="t1", verdict="executed", executed=2)
    assert ok_exec.executed == 2

    ok_sim = TaskOutcome(task="t2", verdict="simulated", simulated=1)
    assert ok_sim.simulated == 1

    ok_blocked = TaskOutcome(task="t3", verdict="blocked", blocked=1, reason="policy_denied")
    assert ok_blocked.reason == "policy_denied"

    with pytest.raises(ValidationError):
        TaskOutcome(task="bad1", verdict="executed", executed=0)
    with pytest.raises(ValidationError):
        TaskOutcome(task="bad2", verdict="simulated", simulated=1, executed=1)
    with pytest.raises(ValidationError):
        TaskOutcome(task="bad3", verdict="incomplete")
