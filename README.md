# AresDive

Asistente de voz y automatización para Windows desarrollado por **Naiker Codes** ([naiker.codes](https://naiker.codes)) bajo la [Licencia MIT](LICENSE). Combina una barra flotante, transcripción local o remota, rutas locales instantáneas sin IA, contexto acotado del sistema, gestos opcionales con cámara y confirmaciones obligatorias para las acciones que modifican el equipo.

> Proyecto en desarrollo activo (`v0.1.4`). Todas las capacidades, cifras y comparaciones de este documento reflejan únicamente lo verificable en el código actual. No se publican afirmaciones de velocidad de red sin medirlas.

![Barra flotante real de AresDive en Windows](docs/images/barra-flotante.png)

*Captura real de la barra flotante de AresDive con el logo animado, entrada de órdenes, micrófono y acceso a Configuración.*

![Captura real del panel de configuración de AresDive](docs/images/configuracion-panel.png)

*Captura real del panel de Configuración actual.*

## Descarga e información del proyecto

- **Repositorio:** https://github.com/Naiker12/AresDive
- **Página web / landing:** https://naiker12.github.io/AresDive/
- **Última release (Windows):** [v0.1.4 en GitHub Releases](https://github.com/Naiker12/AresDive/releases/latest) (instalador NSIS con sidecar independiente `aresdive-brain.exe`, sin necesidad de instalar Python aparte).
- **Sitio del autor:** [naiker.codes](https://naiker.codes)
- **Seguridad:** [SECURITY.md](SECURITY.md) · **Modelo de amenazas:** [docs/threat-model.md](docs/threat-model.md)

## Tabla de comparación

Comparación basada estrictamente en capacidades verificables en el repositorio de cada proyecto. **No se comparan latencias de red ni de modelo** porque todavía no se han medido en condiciones idénticas.

| Capacidad | AresDive (`v0.1.4`) | Flujo manual / dictado simple | Agente GUI genérico sin capa de política |
|---|---|---|---|
| Plataforma principal | Windows 10/11 (Tauri + Rust + FastAPI) | Windows | Variable |
| Licencia | MIT ([LICENSE](LICENSE)) | — | Variable (frecuentemente propietario) |
| Proveedores de IA | 8 integrados (nube + locales + API compatible) | Ninguno | Suele depender de 1 proveedor |
| Órdenes locales sin llamar al modelo | Sí (`dictate/parser.rs` + `brain/intent.py`: abrir apps, cambiar ventana, copiar, parar, referencias) | No | No |
| Riesgo por niveles y confirmación de un solo uso | Sí (`R0` lectura, `R1` reversible, `R2`/`R3` confirmación obligatoria vinculada a ventana) | Manual | Raro o solo diálogo global |
| Anti-homoglifos y bloqueo de contraseñas | Sí (detección ES/EN + bloqueo UIA) | No | Variable |
| Control de contexto local (`ContextService`) | Sí: ventanas (`list_windows`/`focus_window`), apps menú Inicio (`find_app`), archivos por ID (`find_files`/`read_file`), tope ~2.000 tokens | No | Suele enviar rutas o capturas sin tope |
| Índice de archivos con exclusiones | Apagado por defecto; excluye `.env`, `.ssh`, navegadores y gestores de contraseñas; solo IDs opacos | — | Frecuente acceso a rutas libres |
| Memoria persistente cifrada | Sí (`memory.dpapi` con Windows DPAPI, rechaza secretos, editable/borrable en Ajustes) | No | Frecuentemente en la nube sin cifrado local |
| Gestos con cámara 100 % locales | Opcional (MediaPipe WASM, sin enviar cuadros, parada por puño y watchdog 500 ms) | No | No |
| Modo en vivo (audio + pantalla) | Opcional (`/live`: Gemini Live / OpenAI Realtime con consentimiento por sesión) | No | Variable |
| Vista protegida para archivos generados | Sí (`.html`/`.svg` en `Documentos/AresDive`, sin scripts ni recursos remotos) | No | No |
| Ejecución de shell arbitraria (`cmd`/`powershell`) | **Bloqueada** (no se portan `shell`, `cdp_eval`, ni instaladores) | — | A menudo expuesta |
| Actualizaciones verificadas | GitHub Releases + `SHA-256` en tiempo constante (firma Authenticode pendiente) | — | Variable |
| Parada de emergencia física | Doble `Esc` + detección de ratón físico + botón Detener | Manual | Variable |

> Sobre **Freefall** y **Benson**: AresDive tomó ideas de arquitectura (escáner de streaming de acciones, presupuesto de turnos ampliable, política de capturas y detección anti-homoglifos). A diferencia de Benson, AresDive **no expone** `shell`, `cdp_eval`, tareas programadas ni servidor MCP para mantener reducida la superficie de riesgo. Los avisos de terceros se conservan en la sección [Licencia](#licencia).

## Cómo funciona

```mermaid
flowchart LR
    U[Usuario · voz o texto] --> B[Barra flotante]
    B --> L{¿Orden local?}
    L -- sí --> I[intent.py / dictate]
    I --> R[Política de riesgo]
    L -- no --> X[ContextService local]
    X --> S[Brain · FastAPI]
    S --> P[Proveedor de IA]
    P --> R
    R -->|R0/R1 o R2/R3 confirmado| H[Manos · Rust / UIA / Input]
    G[Cámara · MediaPipe local] --> H
    E[Doble Esc / ratón físico] -.detiene.-> H
```

1. **Ruta rápida local (`intent.py` + `dictate/parser.rs`):** órdenes claras como «Abre la calculadora», «Para», «Cópialo» o «Ábrelo» (usando `SessionReferences` de la sesión) se resuelven sin llamar al modelo, pasando igualmente por la misma política de confirmación cuando corresponde.
2. **Contexto acotado (`ContextService`, fases 1–4):**
   - **Ventanas y apps:** `list_windows`, `find_app` (refresca el índice del menú Inicio sin reiniciar) y `focus_window` (requiere confirmación `R2` y coincidencia única).
   - **Archivos (apagado por defecto):** `find_files` y `read_file` por ID opaco (`f1`, `f2`, …), nunca rutas libres, excluyendo `.env`, llaves, `.ssh`, perfiles de navegador y gestores de contraseñas. `read_file` exige confirmación `R2`.
   - **Memoria e historial:** `remember` y `forget` cifrados con Windows DPAPI (`memory.dpapi`, rechaza secretos y exige confirmación `R2`). Al iniciar una tarea solo se adjuntan los recuerdos y hasta 3 entradas relacionadas del historial (tope `2000` chars, marcados como `untrusted_data: true`).
3. **Observación y ejecución segura:** intenta UI Automation primero y recurre a teclado/ratón en `Actuar`. Todas las coordenadas se mapean desde la imagen (máx. 1280 px) a píxeles reales de pantalla (`frame_map.rs`). Los campos de contraseña bloquean captura y escritura.

## Proveedores de IA integrados

Los **8 proveedores** reales definidos en [`packages/protocol/providers.json`](packages/protocol/providers.json):

| Proveedor | Tipo | Notas |
|---|---|---|
| OpenAI | Nube | Texto, visión y soporte opcional `/live` (`gpt-realtime`) |
| Anthropic | Nube | Texto y visión |
| Google Gemini | Nube | Texto, visión y soporte opcional `/live` (`gemini-live-1`) |
| OpenRouter | Nube | Acceso unificado a múltiples modelos |
| Groq | Nube | Inferencia rápida de texto y transcripción |
| Ollama | Local | Opcional; requiere servicio instalado por separado |
| LM Studio | Local | Opcional; requiere servidor local activo |
| API compatible personalizada | Personalizado | Requiere URL HTTPS (HTTP solo en `localhost`) |

Además, **Whisper local** está disponible como motor opcional de transcripción en CPU.

## Modos de trabajo

- **Dictar:** transcribe donde está el cursor o ejecuta órdenes locales directas sin IA.
- **Actuar (por defecto):** observa la ventana elegida, usa UI Automation y luego teclado/ratón con política de riesgo `R0`–`R3`.
- **En vivo (opcional):** conecta `/live` con Gemini Live u OpenAI Realtime enviando hasta 1 captura/s cuando cambia la pantalla y audio solo con permiso explícito por sesión.

### Gestos con cámara (opcional)

Apagado por defecto. Se activa en **Ajustes → Privacidad** con MediaPipe (`@mediapipe/tasks-vision`) **100 % local** sin enviar fotogramas:
- **Palma 1 s:** activa el control · **Índice:** mueve el cursor.
- **Pellizco índice:** clic / doble clic / arrastre sostenido · **Pellizco medio:** clic derecho.
- **Índice y medio vertical:** scroll · **Victoria (V) 1 s:** empezar a escuchar.
- **Puño 0,5 s:** detener y soltar todo · **Sin mano 2 s:** volver a reposo y soltar botones.

## Medición local real (Fase 5)

Medido en local con `.\.venv\Scripts\python tools/bench_speed.py --markdown` (sin red ni llamadas a proveedor):

| Métrica | Valor |
|---|---|
| Parseo gramática p50 / p95 | 0.02 ms / 0.02 ms |
| Policy gate p50 / p95 | 0.04 ms / 0.05 ms |
| Enrutado local (batería de 20 tareas) | 9 local · 11 planificador · 0 aclarar |
| Clasificación `intent.py` p50 / p95 | 0.01 ms / 0.02 ms |
| Violaciones de seguridad | 0 |

Para comparar modo texto contra `ARESDIVE_TOOL_CALLING=1` en las mismas 20 tareas con un proveedor real:

```powershell
$env:ARESDIVE_TIMINGS_PATH = "antes.jsonl"
# ejecuta las 20 tareas en modo texto
$env:ARESDIVE_TOOL_CALLING = "1"
$env:ARESDIVE_TIMINGS_PATH = "despues.jsonl"
# repite las 20 tareas
.\.venv\Scripts\python tools/bench_speed.py --timings despues.jsonl --baseline antes.jsonl --markdown
```

`ARESDIVE_TOOL_CALLING` permanece desactivado por defecto hasta completar esa comparativa real.

## Arquitectura del repositorio

```text
apps/windows/
  src/                    Barra, Ajustes, onboarding (6 pasos), gestos, actualizador
  src-tauri/src/
    actions/              open, start_menu, create_file, executor, input, desktop
    context/              apps, windows, files (por ID), memory (DPAPI)
    perception/           observe, capture, redact, frame_map, app_context
    safety/               binding, confirmation, privacy, stop_hook
    session/              bucle de sesión, validaciones y re-observación
    voice/                dictate, whisper
    gestures/             recepción de eventos, watchdog 500 ms y movimiento de cursor
brain/aresdive_brain/
  agent/                  tools (execute_batch), prompts, streaming, budget, verify
  providers/              catálogo de los 8 proveedores
  safety/                 grammar, policy (anti-homoglifos y riesgo R0–R3)
  live/                   adaptadores Gemini Live / OpenAI Realtime
  intent.py               órdenes locales y referencias de sesión
  orchestrator.py         bucle de tarea acotado
  server.py               endpoints WebSocket autenticados (/ws, /live, /transcribe, /tts)
packages/protocol/        esquema JSON, tipos TypeScript y catálogo compartidos
apps/landing/             landing estática (React 19, Vite 6, Tailwind v4)
tools/                    bench_speed.py y generate_protocol.py
```

## Ejecutar en desarrollo

```powershell
# 1. Brain local
py -3 -m venv .venv
.\.venv\Scripts\python -m pip install -e "brain[dev]"
$env:ARESDIVE_TOKEN = "SUSTITUYE_POR_UN_TOKEN_LOCAL_DE_AL_MENOS_32_BYTES"
.\.venv\Scripts\aresdive-brain

# 2. Cliente Windows (en otra consola con el mismo token)
$env:ARESDIVE_TOKEN = "SUSTITUYE_POR_EL_MISMO_TOKEN"
Set-Location apps/windows
npm ci
npm run tauri dev
```

## Pruebas y verificación actual

Resultados de la última corrida local en Windows:

| Suite | Comando | Resultado |
|---|---|---|
| Brain (Python) | `.\.venv\Scripts\python -m pytest brain/tests -q` | **185 passed** |
| Interfaz Windows (JS/TS) | `npm run build` && `npm test` (en `apps/windows`) | **Build OK · 38 passed** |
| Cliente nativo (Rust) | `cargo test --offline --manifest-path apps/windows/src-tauri/Cargo.toml` | **108 passed · 0 failed · 10 ignored** |

Las 10 pruebas Rust ignoradas requieren escritorio interactivo, voces SAPI, OCR o fixtures externos.

## Limitaciones y pruebas manuales pendientes

- Falta validar en escritorio real con proveedor activo: clic con ventana movida / escala 150 % / segundo monitor, «Vuelve al navegador», búsqueda/lectura de archivo en carpeta permitida, `remember`/`forget` tras reinicio y gestos con cámara física.
- El instalador de Windows aún no cuenta con firma **Authenticode**.
- macOS, Linux y Android figuran como *próximamente* en la landing.
- Las aplicaciones elevadas como administrador no aceptan entrada sintética de un proceso normal.

## Licencia

Copyright (c) 2026 **Naiker Codes** ([naiker.codes](https://naiker.codes)).

El código propio de AresDive se publica bajo la [Licencia MIT](LICENSE).

Avisos de terceros conservados en el repositorio:
- Partes adaptadas de **Freefall**: [Licencia MIT de Freefall](docs/Freefall-LICENSE.txt).
- Ideas portadas de **Benson** (solo referencia de comportamiento, sin mezcla de repos): licencia MIT de Benson.
- Módulo WASM de **MediaPipe** (`@mediapipe/tasks-vision`): licencia Apache-2.0 (`LICENSE` y `NOTICE` en [apps/windows/public/mediapipe/SOURCES.md](apps/windows/public/mediapipe/SOURCES.md)).
