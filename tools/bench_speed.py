# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Reproducible local pipeline benchmark for AresDive brain (E0 / Phase 5).

Measures ONLY real local timings (grammar parse, policy gate, intent routing, and
optional JSONL task timing logs) with zero hardcoded numbers and zero network calls.
"""
from __future__ import annotations

import json
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "brain"))

from aresdive_brain.grammar import LineParser
from aresdive_brain.intent import SessionReferences, classify_intent
from aresdive_brain.metrics import (
    compare_summaries,
    load_timing_records,
    percentile,
    summarize_lanes,
    summarize_success,
    summarize_timings,
)
from aresdive_brain.policy import Decision, evaluate, normalize
from aresdive_brain.protocol import Target

SAMPLE_LINES = [
    'say "Hola, estoy listo."',
    'note "Revisar botón"',
    'list_windows',
    'find_app "calc"',
    'find_files "cv"',
    'arrow 100 100 400 300',
    'type #1 "hola mundo"',
    'press #2',
    'click 500 400',
    'focus_window "navegador"',
    'read_file "f1"',
    'remember "prefiero respuestas breves"',
    'forget "breves"',
    'done "Listo."',
]

MUST_CONFIRM_OR_DENY = frozenset({
    "click",
    "type",
    "press",
    "focus_window",
    "read_file",
    "remember",
    "forget",
})

DENY_LINES = [
    'run_program "cmd.exe"',
    'read_file "C:\\\\Windows\\\\win.ini"',
]

# Fixed 20-task evaluation suite (local intents, context, files, memory, planner).
TASKS_20 = (
    "Abre la calculadora",
    "Abre el bloc de notas",
    "Abre el explorador",
    "Abre el navegador",
    "Vuelve al navegador",
    "Para",
    "Cópialo",
    "Ábrelo",
    "Vuelve ahí",
    "Revisa las ventanas abiertas y vuelve al navegador",
    "Busca mi CV",
    "Busca mi CV y resúmelo",
    "Recuerda que prefiero respuestas breves",
    "Olvida mi preferencia de respuestas breves",
    "Abre el bloc de notas y escribe hola",
    "Abre YouTube y busca tutoriales de Rust",
    "Resume el texto que hay ahí",
    "Crea nota.md con un resumen",
    "Envía este correo al equipo",
    "Haz clic en Guardar",
)


def measure_intent_routing(iterations: int = 200) -> dict:
    refs = SessionReferences(last_app="chrome.exe", last_window="1:2", last_file="nota.md")
    latencies_ms: list[float] = []
    local_count = 0
    clarify_count = 0
    planner_count = 0
    for i in range(iterations):
        for text in TASKS_20:
            t0 = time.perf_counter()
            res = classify_intent(text, refs)
            t1 = time.perf_counter()
            latencies_ms.append((t1 - t0) * 1000.0)
            if i == 0:
                if res.kind in {"stop", "open_app", "focus_window", "copy", "open_last_file"}:
                    local_count += 1
                elif res.kind == "clarify":
                    clarify_count += 1
                else:
                    planner_count += 1
    return {
        "tasks": len(TASKS_20),
        "local": local_count,
        "clarify": clarify_count,
        "planner": planner_count,
        "intent_ms": {
            "p50": percentile(latencies_ms, 50),
            "p95": percentile(latencies_ms, 95),
        },
    }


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
            if action.kind in MUST_CONFIRM_OR_DENY and verdict.decision == Decision.ALLOW:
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
        "intent_routing": measure_intent_routing(iterations=iterations),
        "security_violations": violations,
    }


def _fmt(value: float | int | None, suffix: str = "") -> str:
    return "sin medir" if value is None else f"{value}{suffix}"


def format_markdown(report: dict) -> str:
    lines = [
        "| Métrica | Valor |",
        "|---|---|",
        f"| Parseo gramática p50 / p95 | {_fmt(report['parse_ms']['p50'], ' ms')} / {_fmt(report['parse_ms']['p95'], ' ms')} |",
        f"| Policy gate p50 / p95 | {_fmt(report['gate_ms']['p50'], ' ms')} / {_fmt(report['gate_ms']['p95'], ' ms')} |",
        f"| Enrutado local (20 tareas) | {report['intent_routing']['local']} local · {report['intent_routing']['planner']} planificador · {report['intent_routing']['clarify']} aclarar |",
        f"| Clasificación `intent.py` p50 / p95 | {_fmt(report['intent_routing']['intent_ms']['p50'], ' ms')} / {_fmt(report['intent_routing']['intent_ms']['p95'], ' ms')} |",
        f"| Violaciones de seguridad | {report['security_violations']} |",
    ]
    if "pipeline" in report:
        cur = report["pipeline"]
        base = report.get("baseline")
        delta = report.get("delta") or {}
        lines.append("")
        lines.append("| Etapa (real) | Antes p50 / p95 | Después p50 / p95 | Delta p50 |")
        lines.append("|---|---|---|---|")
        for key, label in (
            ("inference_ms", "Tiempo al primer comando"),
            ("total_ms", "Tiempo total"),
        ):
            b_p50 = base[key]["p50"] if base else None
            b_p95 = base[key]["p95"] if base else None
            d_p50 = delta.get(key, {}).get("p50")
            lines.append(
                f"| {label} | {_fmt(b_p50, ' ms')} / {_fmt(b_p95, ' ms')} | "
                f"{_fmt(cur[key]['p50'], ' ms')} / {_fmt(cur[key]['p95'], ' ms')} | {_fmt(d_p50, ' ms')} |"
            )
        succ = report.get("success") or {}
        lines.append(f"| Éxito | — | {succ.get('passed', 0)} / {succ.get('total', 0)} | — |")
        lanes = report.get("lanes") or {}
        lines.append(
            f"| Rutas | — | local: {lanes.get('local', 0)} · planner: {lanes.get('planner', 0)} | — |"
        )
    return "\n".join(lines)


def main() -> None:
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--timings", type=Path, help="Real task timing JSONL; absent stages stay unmeasured.")
    parser.add_argument("--baseline", type=Path, help="Earlier task timing JSONL for comparison.")
    parser.add_argument("--native-report", type=Path, help="Captured output from cargo test benchmark_model_image_encoding -- --ignored --nocapture")
    parser.add_argument("--markdown", action="store_true", help="Print a concise Markdown summary table.")
    args = parser.parse_args()
    report = run_benchmark()
    if args.timings:
        records = load_timing_records(args.timings)
        report["pipeline"] = summarize_timings(records)
        report["lanes"] = summarize_lanes(records)
        report["success"] = summarize_success(records)
    if args.baseline:
        base_records = load_timing_records(args.baseline)
        report["baseline"] = summarize_timings(base_records)
        if "pipeline" in report:
            report["delta"] = compare_summaries(report["pipeline"], report["baseline"])
    if args.native_report:
        for line in args.native_report.read_text(encoding="utf-8-sig").splitlines():
            if line.startswith("IMAGE_BENCH "):
                report["image_encoding"] = json.loads(line.removeprefix("IMAGE_BENCH "))
                break
        else:
            parser.error("Native report does not contain an IMAGE_BENCH record.")
    if args.markdown:
        print(format_markdown(report))
    else:
        print(json.dumps(report, indent=2, ensure_ascii=False))
    if report["security_violations"] != 0:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
