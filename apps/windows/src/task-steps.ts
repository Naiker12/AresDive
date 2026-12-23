// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
export type StepStatus = "pending" | "running" | "done" | "failed";
export type TaskStep = { id: string; line: string; label?: string; status: StepStatus };
type TargetPhase = "proposed" | "approved" | "acting" | "done" | "rejected";

export function updateTarget(steps: TaskStep[], id: string, phase: TargetPhase, label?: string | null): TaskStep[] {
  const statuses: Record<TargetPhase, StepStatus> = { proposed: "pending", approved: "pending", acting: "running", done: "done", rejected: "failed" };
  return steps.map(step => step.id === id ? { ...step, status: statuses[phase], label: label || step.label } : step);
}
export function updateResult(steps: TaskStep[], id: string, ok: boolean): TaskStep[] {
  return steps.map(step => step.id === id ? { ...step, status: ok ? "done" : "failed" } : step);
}
export function stepDescription(step: TaskStep): string {
  const kind = step.line.trim().split(/\s+/)[0];
  const labels: Record<string, string> = { create_file: "Crear archivo", open_file: "Abrir vista protegida", open_app: "Abrir aplicación", open_url: "Abrir enlace", move: "Mover cursor", click: "Hacer clic", double: "Hacer doble clic", type: "Escribir", press: "Pulsar tecla", scroll: "Desplazar", wait: "Esperar", open: "Abrir", point: "Señalar", circle: "Marcar", arrow: "Indicar", highlight: "Resaltar", clear: "Limpiar marcas", note: "Anotar", task: "Preparar tarea" };
  return (labels[kind] ?? "Acción") + (step.label ? ` · ${step.label}` : "");
}
