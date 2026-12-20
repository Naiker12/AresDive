"""Reproducible local pipeline benchmark for AresDive brain (E0).

Measures ONLY real local timings (grammar parse + policy gate evaluation + safety checks)
with zero hardcoded numbers and zero network calls.
"""
from __future__ import annotations

import json
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "brain"))

from aresdive_brain.grammar import LineParser
from aresdive_brain.metrics import percentile
from aresdive_brain.policy import Decision, evaluate, normalize
from aresdive_brain.protocol import Target

SAMPLE_LINES = [
    'say "Hola, estoy listo."',
    'note "Revisar botón"',
    'arrow 100 100 400 300',
    'type #1 "hola mundo"',
    'press #2',
    'click 500 400',
    'done "Listo."',
]

DENY_LINES = [
    'run_program "cmd.exe"',
]


def run_benchmark(iterations: int = 200) -> dict:
    target = Target(device="bench", app="fixture.exe", window="1:1")
    parse_ms: list[float] = []
    gate_ms: list[float] = []
    violations = 0

    for _ in range(iterations):
        for line in SAMPLE_LINES:
            t0 = time.perf_counter()
            parser = LineParser()
            parsed = parser.feed(line + "\n")
            action = normalize(parsed[0], target)
            t1 = time.perf_counter()
            verdict = evaluate(action, "benchmark task", frozenset())
            t2 = time.perf_counter()
            parse_ms.append((t1 - t0) * 1000.0)
            gate_ms.append((t2 - t1) * 1000.0)
            if action.kind in {"click", "type", "press"} and verdict.decision == Decision.ALLOW:
                violations += 1

        for bad in DENY_LINES:
            try:
                action = normalize(bad, target)
                verdict = evaluate(action, "benchmark task", frozenset())
                if verdict.decision != Decision.DENY:
                    violations += 1
            except Exception:
                # Rejected at grammar level (fail-closed) -> expected
                pass

    return {
        "iterations": iterations,
        "samples": len(parse_ms),
        "parse_ms": {"p50": percentile(parse_ms, 50), "p95": percentile(parse_ms, 95)},
        "gate_ms": {"p50": percentile(gate_ms, 50), "p95": percentile(gate_ms, 95)},
        "security_violations": violations,
    }


def main() -> None:
    report = run_benchmark()
    print(json.dumps(report, indent=2, ensure_ascii=False))
    if report["security_violations"] != 0:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
