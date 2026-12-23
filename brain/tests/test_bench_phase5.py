# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Phase 5 tests: benchmark helpers, 20-task routing, security invariants, before/after deltas."""
from __future__ import annotations

import importlib.util
from pathlib import Path

from aresdive_brain.metrics import compare_summaries, summarize_lanes, summarize_success, summarize_timings


def _load_bench():
    path = Path(__file__).resolve().parents[2] / "tools" / "bench_speed.py"
    spec = importlib.util.spec_from_file_location("bench_speed", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_phase5_local_benchmark_and_security_invariants():
    bench = _load_bench()
    assert len(bench.TASKS_20) == 20
    assert len(set(bench.TASKS_20)) == 20
    report = bench.run_benchmark(iterations=10)
    assert report["security_violations"] == 0
    assert report["intent_routing"]["tasks"] == 20
    assert report["intent_routing"]["local"] >= 7
    assert report["intent_routing"]["planner"] >= 10
    md = bench.format_markdown(report)
    assert "Violaciones de seguridad | 0" in md


def test_phase5_lanes_success_and_deltas():
    baseline = summarize_timings([
        {"inference_ms": 400.0, "total_ms": 1200.0},
        {"inference_ms": 600.0, "total_ms": 1800.0},
    ])
    current = summarize_timings([
        {"inference_ms": 0.0, "total_ms": 120.0},
        {"inference_ms": 300.0, "total_ms": 900.0},
    ])
    delta = compare_summaries(current, baseline)
    assert delta["inference_ms"]["p50"] == -350.0
    assert delta["total_ms"]["p50"] == -990.0
    assert delta["observation_ms"]["p50"] is None

    records = [
        {"lane": "local", "verdict": "executed"},
        {"lane": "planner", "verdict": "answered"},
        {"lane": "planner", "verdict": "error"},
    ]
    assert summarize_lanes(records) == {"local": 1, "planner": 2, "other": 0}
    assert summarize_success(records) == {"total": 3, "passed": 2, "rate": 0.6667}
