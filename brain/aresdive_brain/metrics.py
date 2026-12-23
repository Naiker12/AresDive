# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Real latency metrics and JSONL timing summary helpers (E0)."""
from __future__ import annotations

import json
from pathlib import Path
from typing import Iterable


def percentile(values: Iterable[float], p: float) -> float | None:
    s = sorted(float(v) for v in values if v is not None)
    if not s:
        return None
    k = (len(s) - 1) * p / 100.0
    f = int(k)
    c = min(f + 1, len(s) - 1)
    return round(s[f] + (s[c] - s[f]) * (k - f), 2)


def summarize_timings(records: list[dict]) -> dict[str, dict[str, float | int | None]]:
    fields = (
        "observation_ms",
        "transport_ms",
        "inference_ms",
        "dispatch_ms",
        "app_response_ms",
        "feedback_ms",
        "total_ms",
    )
    summary: dict[str, dict[str, float | int | None]] = {}
    for field in fields:
        vals = [r[field] for r in records if isinstance(r.get(field), (int, float))]
        summary[field] = {
            "count": len(vals),
            "p50": percentile(vals, 50),
            "p95": percentile(vals, 95),
        }
    return summary


def summarize_lanes(records: list[dict]) -> dict[str, int]:
    counts: dict[str, int] = {"local": 0, "planner": 0, "other": 0}
    for record in records:
        lane = str(record.get("lane") or "").strip().lower()
        if lane in {"local", "planner"}:
            counts[lane] += 1
        else:
            counts["other"] += 1
    return counts


def summarize_success(records: list[dict]) -> dict[str, int | float | None]:
    total = 0
    passed = 0
    for record in records:
        if "ok" in record and isinstance(record["ok"], bool):
            total += 1
            if record["ok"]:
                passed += 1
        elif isinstance(record.get("verdict"), str):
            total += 1
            if record["verdict"] in {"executed", "answered", "simulated"}:
                passed += 1
    return {
        "total": total,
        "passed": passed,
        "rate": round(passed / total, 4) if total else None,
    }


def compare_summaries(
    current: dict[str, dict[str, float | int | None]],
    baseline: dict[str, dict[str, float | int | None]],
) -> dict[str, dict[str, float | None]]:
    """Compute honest after - before p50/p95 deltas; leave absent stages None."""
    deltas: dict[str, dict[str, float | None]] = {}
    for field in current:
        cur = current.get(field, {})
        base = baseline.get(field, {})
        row: dict[str, float | None] = {}
        for stat in ("p50", "p95"):
            c_val = cur.get(stat)
            b_val = base.get(stat)
            row[stat] = (
                round(float(c_val) - float(b_val), 2)
                if isinstance(c_val, (int, float)) and isinstance(b_val, (int, float))
                else None
            )
        deltas[field] = row
    return deltas


def append_timing_record(path: str | Path, record: dict) -> None:
    target = Path(path)
    target.parent.mkdir(parents=True, exist_ok=True)
    with target.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(record, ensure_ascii=False) + "\n")


def load_timing_records(path: str | Path) -> list[dict]:
    target = Path(path)
    if not target.is_file():
        return []
    records: list[dict] = []
    for line in target.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            item = json.loads(line)
            if isinstance(item, dict):
                records.append(item)
        except json.JSONDecodeError:
            continue
    return records
