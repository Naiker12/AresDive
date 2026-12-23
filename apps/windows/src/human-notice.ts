// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
export type HumanNotice = { short: string; full: string; nextStep: string; action?: "open-settings:models" };
const messages: Record<string, HumanNotice> = {
  incomplete_task: { short: "No pude terminar la tarea", full: "El modelo terminó sin completar la tarea.", nextStep: "Prueba de nuevo o elige otro modelo." },
  command_failed: { short: "No pude realizar ese paso", full: "La aplicación rechazó la acción o no devolvió el resultado esperado.", nextStep: "Revisa la ventana y vuelve a intentarlo." },
  client_timeout: { short: "Tardó demasiado, me detuve", full: "Se agotó el tiempo esperando el resultado del paso.", nextStep: "Comprueba la aplicación y vuelve a intentarlo." },
  confirmation_timeout: { short: "La confirmación venció", full: "No se recibió una aprobación a tiempo; la acción se canceló.", nextStep: "Inicia de nuevo la tarea si quieres continuar." },
  confirmation_denied: { short: "Acción cancelada", full: "La confirmación fue rechazada o no era válida; la acción se canceló.", nextStep: "Puedes cambiar la petición y volver a intentarlo." },
  policy_denied: { short: "No pude realizar la acción", full: "La acción fue bloqueada por las reglas de seguridad.", nextStep: "Revisa el motivo en la actividad o solicita otra acción." },
  invalid_command: { short: "Recibí una acción no válida", full: "El modelo propuso una acción que no se pudo interpretar y fue descartada.", nextStep: "Prueba otra petición o modelo." },
  provider_required: { short: "Falta configurar un modelo", full: "No hay un proveedor de IA configurado para esta tarea.", nextStep: "Configura un proveedor y modelo en Ajustes.", action: "open-settings:models" },
  budget_exceeded: { short: "Se alcanzó el límite de uso", full: "La tarea superó el presupuesto configurado.", nextStep: "Revisa los límites antes de volver a intentarlo." },
  provider_error: { short: "Error del proveedor", full: "El proveedor devolvió un error durante la tarea.", nextStep: "Revisa la conexión y la configuración del modelo.", action: "open-settings:models" },
};
export const knownNoticeCodes = Object.keys(messages);
export function noticeFor(code: string, message: string): HumanNotice {
  if (code === "provider_error") {
    if (/\b(?:401|403)\b|authentication|unauthorized|forbidden|invalid.api.key/i.test(message)) return { short: "La clave fue rechazada", full: "El proveedor rechazó las credenciales o los permisos.", nextStep: "Revisa la clave y los permisos en Ajustes → Modelos.", action: "open-settings:models" };
    if (/\b429\b|rate.?limit|quota|cuota/i.test(message)) return { short: "Límite de cuota alcanzado", full: "El proveedor indicó que se alcanzó un límite de uso.", nextStep: "Espera o revisa la cuota del proveedor.", action: "open-settings:models" };
    if (/timeout|timed out/i.test(message)) return { short: "El proveedor tardó demasiado", full: "Se agotó el tiempo de espera del proveedor.", nextStep: "Vuelve a intentarlo o elige otro modelo.", action: "open-settings:models" };
  }
  const known = messages[code];
  if (known) return { ...known };
  return { short: "No pude completar la tarea", full: message.trim() || "La tarea terminó con un error.", nextStep: "Revisa la actividad e inténtalo de nuevo." };
}

/** Keep technical errors, URLs and provider payloads out of the floating pill. */
export function voiceSummary(message: string): string {
  if (/no detecté voz|sin voz|silencio|audio vacío/i.test(message)) return "No se oyó tu voz";
  if (/permite el micrófono|permiso|denegad|NotAllowedError/i.test(message)) return "Sin permiso de micrófono";
  if (/ocupado|NotReadableError/i.test(message)) return "Micrófono ocupado";
  if (/no se encontró un micrófono|NotFoundError|OverconstrainedError/i.test(message)) return "Sin micrófono conectado";
  if (/desconect/i.test(message)) return "Micrófono desconectado";
  if (/demasiado grande/i.test(message)) return "Prueba una frase más corta";
  if (/tiempo|tardó|timeout|timed out/i.test(message)) return "La voz tardó demasiado";
  if (/cuota|429|rate.limit/i.test(message)) return "Límite de voz alcanzado";
  if (/\bred\b|network|conexión|offline/i.test(message)) return "Sin conexión de voz";
  if (/transcri/i.test(message)) return "No pude transcribir el audio";
  return "No se pudo iniciar la voz";
}
