# AresDive · Plan de mejoras completo (barra, notificación, acciones, bandeja, proveedores, tema y cursor)

> Documento listo para pasárselo a Claude Code o a quien implemente. Está basado en la lectura del repo `Naiker12/AresDive` (rama por defecto, 313 archivos rastreados) y en las capturas que enviaste. Todas las rutas y líneas citadas son del código actual.

---

## 0. Decisiones ya tomadas (tus respuestas)

| Pregunta | Tu respuesta | Cómo lo interpreto |
| --- | --- | --- |
| Notificación y ventana de acciones: ¿separadas o juntas? | Sí, separadas | Dos ventanas nuevas e independientes: **`notice`** (pastilla pequeña) y **`actions`** (registro de pasos + confirmación). |
| Si falla un proveedor: ¿cambio solo al de respaldo avisándote, o te lo sugiero? | "Sí" (ambas opciones) | Respaldo **automático con aviso** por defecto, con un ajuste `Automático / Preguntar` y botón "Volver al principal". |
| Clic izquierdo en la bandeja: ¿mostrar/ocultar la barra? | Sí | Clic izquierdo = alternar barra. El panel principal pasa al menú contextual. |

Además pediste, en orden de aparición en tu mensaje:

1. La barra **pegada a la barra de tareas de Windows** (abajo), no arriba.
2. La barra **más pequeña** todavía.
3. La notificación **más pequeña y mejor hecha**, como la de Skydive (la pastilla que aparece junto a la barra).
4. Al pulsar **Ocultar**, la app **no desaparece**: queda un **icono** y, al pasar el mouse, aparece una **X** para cerrarla de verdad.
5. La **confirmación** no debe abrirse en la barra de arriba, sino en su propia ventana.
6. **Todo en tiempo real**, sobre todo el cambio de color.
7. Un **sistema de diseño de colores** y **personalizar el cursor** que sale (el cursor guía del agente).
8. Al abrir la app, ver **qué proveedor/modelo está conectado y cómo va**, poder **conectar otro** y **editarlo** rápido.
9. Cuando pides una acción, que salga **otra ventana con las acciones**, como hace Freefall (`freefall.run/#compare`).
10. Mejorar todo lo demás que se pueda.

---

## 1. Diagnóstico: qué hace hoy el código y por qué no cumple lo que quieres

### 1.1 Ventanas definidas hoy

Archivo: `apps/windows/src-tauri/tauri.conf.json`

| Label | Tamaño inicial | Función | Observación |
| --- | --- | --- | --- |
| `main` | 560×500 | Panel/dashboard | Oculta por defecto. |
| `command-bar` | 220×54 | Barra de voz | Transparente, siempre encima, sin decoración. **Es la única que hoy hace de barra, notificación, panel de errores, confirmación y registro de pasos.** |
| `overlay` | 340×76 en `x:24, y:24` | Estado del agente | Fija arriba a la izquierda, no recibe clics. Duplica lo que ya muestra la barra. |
| `pointer-layer` | pantalla virtual | Cursor guía, anillo y ondas | Solo escucha eventos; sin permisos de comandos (lo verifica un test). |
| `settings` | 620×568 | Configuración | Se oculta al perder el foco. |

### 1.2 Hallazgos concretos

**A. La barra está anclada arriba, no a la barra de tareas.**
`command_bar_ready` (`main.rs` ≈ 1271-1291) calcula `y = monitor.position().y + 32 * scale` y usa `monitor.size()` (pantalla completa, no el área de trabajo). Además solo usa `primary_monitor()`.

**B. El panel "Sin proveedor de voz" de tu captura 4 es la barra expandida.**
`resize_command_bar` (`main.rs` ≈ 1293-1317) pasa la ventana de 54 px a **440 px de alto** cuando `expanded = true`. Dentro de `command-bar.tsx` se renderizan en esa misma ventana: errores de configuración (`setupPrompt`), consentimiento, portapapeles, confirmación de acciones, pasos y botones de pausa/detener. Por eso un simple "no hay proveedor" ocupa media pantalla.

**C. La notificación del sistema es una burbuja de Windows, no una pastilla propia.**
`notifications.rs` crea un icono de bandeja nuevo en cada aviso (`NIM_ADD`), muestra un globo con texto genérico ("Tarea terminada" / "La tarea necesita atención"), duerme 15 s en un hilo y lo borra (`NIM_DELETE`). Además el ajuste `notifications` está en `false` por defecto (`preferences.ts`). No puede mostrar botones ("Reintentar", "Configurar"), ni verse como Skydive.

**D. "Ocultar" hace desaparecer la barra por completo.**
`closeRef` (`command-bar.tsx`) cancela voz, detiene TTS y pone `open=false`; al terminar la animación se llama a `hide_command_bar` (`main.rs` ≈ 1241). No queda ningún indicador salvo el icono de bandeja. Con `hide_blur` activo, la barra también se cierra sola al perder el foco.

**E. El icono de bandeja no controla la barra.**
`main.rs` ≈ 1518-1530: el clic izquierdo llama a `show_tray_window(..., "show")` que abre la ventana **`main`**, no la barra. El menú solo tiene: Abrir AresDive, Nueva tarea, Salir.

**F. Los colores están repartidos y no coinciden.**
Rojos distintos en uso: `#c8102e` (`theme.css`, `main.rs`), `#ce1032` (override dentro de `.settings-window` en `windows.css`), `#ed2348` (subrayado de pestaña), `#e2657c` (`--ring`), `#fa7188` / `#ff455d` / `#f06a80` (onda y estados) y `#ef4444` / `rgb(239 68 68)` (cursor guía, anillo, ondas en `pointer-layer.tsx` y `style.css`). Además:
- `windows.css` redefine `--pane`, `--tint`, `--wine` con colores fijos.
- `style.css` (≈ línea 171) pone `rgb(28 30 38 / …)` fijo para la tarjeta en tema oscuro.
- Hay dos mecanismos de tema a la vez: `:root[data-theme=…]` y `:root.dark`.
- `.launcher.command-card` está definido en `windows.css` **y** en `style.css`; el último gana, lo que hace frágil cualquier cambio.

**G. Los ajustes NO se aplican en tiempo real.**
`settings.tsx` trabaja con un `draft` local y solo llama a `save_preferences` al pulsar **Guardar cambios**; únicamente ahí `settings.rs` emite `preferences:changed` (≈ línea 289). Por eso cambiar el tema no se ve hasta guardar.

**H. No existe respaldo de proveedor de IA.**
`fallback_local` (`settings.rs`, `providers.rs` ≈ 442-495) solo aplica al **reconocimiento de voz** (cae a Whisper local). Para el modelo de tareas, `start_task` envía **un** `provider_config` al abrir el WebSocket (`main.rs` ≈ 754; `server.py` ruta `/ws`) y `RealProvider` usa `num_retries: 0` y `timeout: 30` (`real_provider.py`). Si el proveedor falla, la tarea termina en error.

**I. Ya existe una prueba de conexión con latencia.**
`test_provider_connection` (`providers.rs` ≈ 128) y la ruta `/provider-test` del brain devuelven `latency_ms`. Se puede reutilizar para el indicador de estado, pero **gasta cuota**, así que no debe dispararse en bucle.

**J. El cursor guía es solo cosmético y fijo.**
`pointer-layer.tsx` dibuja una flecha SVG roja fija con estela de 8 puntos, anillo y ondas. Solo la velocidad (`pointer_speed`) es configurable, y solo en modo Drive. Esto **no** cambia el cursor real de Windows; es la capa visual que muestra dónde va a actuar el agente.

**K. Deuda técnica que frena todo lo anterior.**
- `main.rs` 1856 líneas, `settings.tsx` 1462, `command-bar.tsx` 876 (con estilos en línea y formato inconsistente).
- Textos en español escritos directamente en los componentes aunque existe `i18n.ts`.
- El README tiene un error de formato en la sección *Landing web*: aparecen `pps/landing/`, `pm run build` y un bloque ` `powershell ` mal cerrado (los caracteres `\a` y `\n` se perdieron al generarlo).
- `tauri.conf.json` dice 220×54 para la barra pero `setup` la fuerza a 240×54.

---

## 2. Referencia: Freefall y Skydive (qué copiar y qué no)

Fuentes: tus capturas de Skydive y la página `https://freefall.run/#compare` (leída con un extractor de texto; **no pude ver colores, tipografías ni animaciones**, así que los valores visuales de este plan son propuestas mías, no medidas de su sitio).

Lo que Freefall describe y conviene adoptar:

- Un **registro de pasos** con cada acción terminada y la acción en curso (ej. "Press Search in 3 seconds").
- Antes de enviar, borrar, pagar o introducir contraseña, una **cuenta regresiva** con botones *Cancel* y *Now*.
- **Esc dos veces** detiene todo (AresDive ya lo tiene).
- Estados de la mascota (idle, listening, thinking, working, paused, error, done): AresDive ya tiene `AgentMark` con estados similares.
- Modos Dry-run / Background / Drive: AresDive ya los tiene con otros nombres.
- Respuestas habladas opcionales y comandos instantáneos sin modelo (AresDive ya tiene `handle_dictation` y TTS).

Lo que **no** conviene copiar:

- Que la cuenta regresiva **ejecute sola** al llegar a cero. En AresDive, según `docs/threat-model.md`, "rechazo, vencimiento o parada cancelan el comando". Se mantiene: la cuenta regresiva **cancela** si vence; solo ejecuta si el usuario aprueba.
- Nombres, mascota o branding de Freefall/Skydive. El diseño se inspira en el comportamiento, no en la marca.

De tus capturas de Skydive:

- **Captura 1/2/7:** pastilla `✕  Couldn't start voice  [Retry]` → mensaje corto + acción primaria + cerrar. Es el modelo de la notificación.
- **Captura 5:** pastilla con onda de audio y la frase transcrita, pegada debajo del botón. Es el modelo del "texto en vivo".

---

## 3. Arquitectura de ventanas objetivo

```
                       ┌──────────────────────────────┐
                       │  actions  (registro+confirm.)│  ← aparece solo si hay pasos/confirmación
                       └──────────────────────────────┘
                              ┌────────────┐
                              │   notice   │              ← pastilla 1 línea (errores, avisos, texto en vivo)
                              └────────────┘
                  ┌──────────────────────────────────┐
                  │            command-bar            │    ← 48 px de alto, ANCLADA al área de trabajo
                  └──────────────────────────────────┘
══════════════════ barra de tareas de Windows ═══════════════════
```

| Ventana | Estado | Permisos de comandos | Notas |
| --- | --- | --- | --- |
| `command-bar` | Existente, **tamaño fijo**, nunca se expande | Los que ya tiene, menos los de confirmación | Tiene 3 formas: *barra*, *burbuja* (colapsada), *oculta*. |
| `notice` | **Nueva** | Solo `notice_action` (ejecutar la acción de la pastilla / cerrarla) | No roba el foco. Auto-tamaño. |
| `actions` | **Nueva** | `confirm_action`, `toggle_pause`, `stop_task` | No roba el foco, excepto cuando hay confirmación pendiente (solo entonces acepta teclado). |
| `overlay` | Se **elimina** (su contenido pasa a `notice` y `actions`) | — | Quita 1 ventana y su `WDA_EXCLUDEFROMCAPTURE`. |
| `pointer-layer` | Existente | Ninguno (sigue igual) | Recibe sus ajustes por **evento**, no por `invoke` (ver §4.9). |
| `settings` | Existente | Los que ya tiene + `preview_preferences` | Vista previa en vivo. |
| `main` | Existente | Los que ya tiene | Pasa a abrirse desde el menú de bandeja. |

Regla de oro de seguridad: las ventanas puramente visuales (`pointer-layer`) **no** reciben permisos de comandos; `notice` y `actions` reciben solo los mínimos, cada una con su propio archivo en `src-tauri/capabilities/` y registrando los comandos nuevos en `build.rs` (lista `AppManifest::new().commands(&[...])`). Hay que ampliar el test `overlay_capability_has_no_command_permissions` en `main.rs` (≈ línea 1702) para fijar esos mínimos.

---

## 4. Épicas y tareas

Orden recomendado al final (§6). Cada épica trae **qué**, **dónde tocar**, **cómo** y **criterio de aceptación**.

### 4.1 Barra anclada a la barra de tareas

**Qué:** la barra vive pegada al borde inferior del **área de trabajo** (justo encima de la barra de tareas), centrada, con un margen pequeño. Debe respetar que la barra de tareas esté abajo, arriba, a la izquierda o a la derecha.

**Dónde:** `main.rs` → `command_bar_ready`, `show_command_bar`, `resize_command_bar`; nuevo módulo `dock.rs`.

**Cómo:**

1. Crear `dock.rs` con una **función pura** y testeable:

   ```rust
   pub enum Edge { Bottom, Top, Left, Right }
   pub struct Placement { pub x: i32, pub y: i32 }

   /// work = área de trabajo del monitor (físico), size = tamaño de la ventana (físico),
   /// anchor_x = fracción 0..1 horizontal elegida por el usuario (0.5 = centro)
   pub fn place_bar(work: Rect, size: Size, edge: Edge, margin: i32, anchor: f64) -> Placement { /* … */ }
   ```

2. Obtener el área de trabajo con `monitor.work_area()` (ya se usa en `settings.rs`, así que la versión de Tauri lo soporta). El borde donde está la barra de tareas se deduce comparando `monitor.position/size` con `work_area` (la diferencia indica qué lado está ocupado).
3. Elegir el **monitor correcto**: el del cursor o el de la ventana en primer plano (`GetForegroundWindow` ya se usa en `dictate::remember_foreground`), no siempre `primary_monitor()`.
4. Escuchar cambios de resolución/DPI/barra de tareas (mensaje `WM_SETTINGCHANGE`/`WM_DISPLAYCHANGE`, o simplemente recalcular al mostrar la barra y al recibir `ScaleFactorChanged`/`Moved` de Tauri).
5. **La barra deja de redimensionarse a 440 px.** Todo lo que hoy se expande (errores, pasos, confirmación) se mueve a `notice` y `actions` (§4.3 y §4.4). `resize_command_bar` queda solo para cambiar ancho entre reposo y escuchando, y se ancla **por el borde inferior**.
6. Posición persistente: si el usuario arrastra la barra (ya existe `data-tauri-drag-region`), guardar `bar_anchor_x` y `bar_edge_margin` y volver a usarlos. Doble clic en la zona de arrastre = volver al centro.
7. Nuevo ajuste `bar_position: "dock-bottom" | "dock-top" | "free"` (por defecto `dock-bottom`).

**Aceptación:** con la barra de tareas abajo, arriba o a un lado, la barra no se superpone con ella; al cambiar de monitor o escala (100/150/200 %) se recoloca sola; ningún estado de la barra cambia su altura.

### 4.2 Barra más pequeña

Valores actuales (`style.css` ≈ 170-190) → propuesta:

| Elemento | Hoy | Propuesta |
| --- | --- | --- |
| Alto de la fila | `min-height: 70px` | **44 px** |
| Ventana (con margen) | 54 (alto de ventana) con tarjeta de 70 | **52 px** de ventana, tarjeta de 44 |
| Padding / gap | 13 px / 13 px | 10 px / 8 px |
| Texto principal | 16 px | **13 px**, peso 500 |
| Botón micrófono | 36 px | **30 px** |
| Botón configuración | 40 px, relleno rojo con sombra | **28 px, fantasma**; el rojo solo para estados activos |
| Onda de voz | 96×32 | **64×24** |
| Radio de la tarjeta | 16 px | 14 px (o pastilla completa) |
| Anchos en reposo | 240 / 300 / 350 según `bar_width` | **168 reposo / 300 escuchando**; `bar_width` pasa a "Compacta / Normal / Ancha" |

Más detalles:
- El texto del estado ya no es una línea de 16 px; en reposo muestra solo el icono y el micrófono (sin texto), y al escuchar muestra la transcripción parcial truncada con elipsis.
- El selector de modo (Ensayo/Segundo plano/Teclado y ratón) pasa a un **chip de 20 px** dentro de la barra (clic = ciclar, mismo comportamiento que `Ctrl+Alt+M`).
- Respetar `prefers-reduced-motion` y `forced-colors` (ya existen reglas; mantenerlas).

**Aceptación:** barra en reposo ≤ 52 px de alto y ≤ 190 px de ancho; legible a 100 % y 200 % de escala.

### 4.3 Ventana `notice` (la pastilla)

**Qué:** una ventana mínima, transparente, sin foco, que muestra **una sola línea** con icono, mensaje corto, acción opcional y X. Reemplaza al globo de `notifications.rs`, al panel `setupPrompt` y al texto de error de la barra.

**Anatomía (inspirada en tus capturas):**

```
 ┌───────────────────────────────────────────┐
 │ ✕  No se pudo iniciar la voz    [Reintentar] │   error con acción
 └───────────────────────────────────────────┘
 ┌──────────────────────────────────────────┐
 │ ▮▮▮▯▮  Responder a Grace, martes a las 10 │   texto en vivo (transcripción)
 └──────────────────────────────────────────┘
```

**Especificación:**

- Alto 36 px, ancho automático 160–360 px (el frontend mide el contenido y llama a `notice_resize`).
- Tipos: `info`, `success`, `warning`, `error`, `live` (transcripción con onda), `provider` (cambio de proveedor).
- Un mensaje, máximo ~60 caracteres; el detalle largo va al registro de `actions` o al historial.
- Acción primaria opcional (`Reintentar`, `Configurar voz`, `Configurar modelo`, `Volver al principal`) y X.
- **Cola con sustitución por clave**: un nuevo aviso con la misma `key` reemplaza al anterior (evita apilar 5 errores iguales).
- Duración: éxito 3 s, info 4 s, error 8 s, con acción 10 s; **el hover pausa el temporizador**; `Esc` lo cierra.
- Posición: pegada a la barra con 8 px de separación, centrada, **del lado con más espacio** (con la barra abajo, aparece **encima**; con la barra arriba, debajo, como en Skydive).
- Accesibilidad: `role="status"` + `aria-live="polite"` (`assertive` para errores).
- Siempre encima, sin foco (`focus: false`) y con estilos extendidos `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` para que no aparezca en Alt+Tab ni robe el foco de la app donde el usuario está trabajando.
- `WDA_EXCLUDEFROMCAPTURE` como ya hace `overlay`.

**Contrato:**

```ts
// evento Rust → notice
type NoticePayload = {
  key: string;                 // para sustituir avisos iguales
  kind: "info" | "success" | "warning" | "error" | "live" | "provider";
  text: string;                // ≤ 60 caracteres
  action?: { id: "retry-voice" | "open-settings:voice" | "open-settings:models"
                | "switch-back-provider" | "confirm-exit"; label: string };
  ttl_ms?: number;             // 0 = fijo hasta cerrar
};
// comando (único) que puede invocar la ventana notice
notice_action(id: string) -> Result<(), String>   // Rust valida el id contra una lista cerrada
```

**Dónde tocar:**
- Nuevo `src-tauri/src/notice.rs` (ventana, cola, posición) y `apps/windows/src/notice.tsx`.
- `main.rs::notify` deja de llamar a `notifications::show` y emite hacia `notice`. `notifications.rs` se conserva solo como respaldo opcional "notificación de Windows" (ajuste existente `notifications`).
- `command-bar.tsx`: `parseSetupError`, `parseConsentError`, `setupPrompt` y los `setNotice(...)` de error se redirigen a `notice`. El **consentimiento de datos remotos** es una decisión de seguridad y debe seguir pidiendo aprobación explícita: va a `actions` (§4.4), no a la pastilla.
- `tauri.conf.json`: nueva ventana `notice`; nueva capability `notice.json`; registrar `notice_action` en `build.rs`.

**Aceptación:** el error de la captura 4 ("Sin proveedor de voz") se ve como una pastilla de una línea con botón **Configurar voz**; la barra no cambia de tamaño.

### 4.4 Ventana `actions` (registro de acciones y confirmación)

**Qué:** cuando el usuario pide algo que implica acciones, se abre una ventana aparte con el plan y el progreso, al estilo del registro de pasos de Freefall. La confirmación vive aquí, no en la barra.

**Contenido:**

1. **Cabecera:** ventana objetivo (nombre del ejecutable), chip de modo, proveedor·modelo y tiempo transcurrido.
2. **Línea de tiempo de pasos** (los que hoy se acumulan en `steps` en `command-bar.tsx`):
   - ✓ pasos completados,
   - ⟳ paso en curso con etiqueta legible ("Haciendo clic en *Buscar*") usando `agent-target.label`,
   - ○ pasos propuestos pendientes.
   Traducir `move/click/type/press/scroll/wait/open/say/done` a frases (ya hay un mapa `labels` en `command-bar.tsx`; moverlo a un módulo compartido).
3. **Tarjeta de confirmación** (cuando llega `confirm_request`):
   - etiqueta de riesgo (`R3`, etc.), motivo, el comando exacto en `<code>`, destino,
   - **anillo de cuenta regresiva** basado en `timeout_s`,
   - botones: **Cancelar** (Esc), **Aprobar** (`Ctrl+Enter`, el `confirm_key` existente) y **Aprobar esta tarea**,
   - si vence, se **cancela** (no se ejecuta).
4. **Pie:** Pausar/Reanudar, Detener tarea (los botones que hoy salen en la barra) y el recordatorio "Esc dos veces detiene la tarea".
5. Tarjeta de **consentimiento de proveedor remoto** (`CONSENT_REQUIRED`) y **análisis de portapapeles** (hoy dentro de la barra expandida).

**Comportamiento:**
- Aparece al recibir `select-window`, `command` o `confirm_request`; **no** aparece para dictado, comandos locales ni errores de configuración.
- Posición: encima de la pastilla y de la barra, centrada; ancho 360 px; alto automático hasta 380 px y luego scroll interno.
- Al terminar: muestra el resultado 4 s y se cierra solo (el hover lo mantiene; botón "Fijar" para dejarla). El resumen final pasa a `notice` (éxito) y a la respuesta hablada si el TTS está activo.
- Cuando hay confirmación pendiente **sí** puede tomar foco de teclado para que Enter/Esc funcionen, y devuelve el foco a la app anterior (`dictate::remember_foreground` ya existe) al cerrarse.

**Dónde tocar:**
- Nuevo `apps/windows/src/actions.tsx`, `src-tauri/src/actions_window.rs`, capability `actions.json` con `allow-confirm-action`, `allow-toggle-pause`, `allow-stop-task`, `allow-grant-provider-consent`.
- Mover de `command-bar.tsx` toda la lógica de `confirmation`, `remaining`, `deadline`, `steps`, `respond`, `consentPrompt`, `clipboardText`. Para evitar duplicar estado, crear un único **hook de eventos del brain** (`use-brain-events.ts`) y un **estado compartido por eventos de Rust** (Rust es la fuente de verdad y reenvía una instantánea `task-snapshot` a las ventanas que se abran tarde).
- El atajo `Ctrl+Enter` (índice 3 en `main.rs`) hoy emite `task:confirm` a `command-bar`; debe emitirlo a `actions`.

**Aceptación:** pedir una tarea en modo Segundo plano abre `actions` con los pasos; la confirmación nunca aparece dentro de la barra; Esc cancela; vencer el tiempo cancela.

### 4.5 "Ocultar" → burbuja con X al pasar el mouse

**Qué:** al pulsar **Ocultar** (o Esc en reposo), la barra **no desaparece**: se encoge a una **burbuja** de 40 px con el logo, en el mismo borde y posición. Al pasar el mouse por encima aparece una **X** pequeña para cerrar la aplicación; un clic en la burbuja la vuelve a expandir.

**Estados de la barra:**

```
 expandida ──(Ocultar / Esc / clic izq. en bandeja)──▶ burbuja
 burbuja   ──(clic en burbuja / atajo / clic izq. bandeja)──▶ expandida
 burbuja   ──(X en hover)──▶ salir (con confirmación si hay tarea activa)
 burbuja   ──(ajuste "Ocultar del todo")──▶ solo bandeja
```

**Detalles:**
- Burbuja 40×40, mismo tema, un punto de color para el estado (reposo/escuchando/trabajando/error) y `AgentMark` mini.
- La **X** aparece con `:hover` y `:focus-within`, 16 px, arriba a la derecha; accesible con teclado (`Tab` + `Enter`) y con `aria-label="Cerrar AresDive"`.
- Si hay una tarea en curso, la X **no sale directo**: muestra en `notice` "Hay una tarea en curso. ¿Salir?" con acción `Salir` (`confirm-exit`).
- Clic derecho en la burbuja = mismo menú que la bandeja.
- Ajuste `on_hide: "bubble" | "tray-only"` (por defecto `bubble`).
- `hide_blur` (cerrar al perder el foco) debe colapsar a burbuja, no ocultar del todo.
- Arrastrable; se recuerda la posición.
- Al salir: `closeRef` hoy cancela voz y TTS; la nueva acción "Salir" debe además detener la tarea, cerrar el brain (`brain_ipc`) y borrar el icono de bandeja.

**Dónde tocar:** `command-bar.tsx` (estado `shape: "bar" | "bubble"`), `main.rs` (`hide_command_bar` → `collapse_command_bar`; nuevo `quit_app`), `resize_command_bar` (tamaño de burbuja), capability `command-bar.json`.

### 4.6 Bandeja del sistema

Hoy (`main.rs` ≈ 1504-1535): icono con tooltip "AresDive", menú *Abrir AresDive / Nueva tarea / Salir*, clic izquierdo abre `main`.

Propuesta:
- **Clic izquierdo:** alternar barra (expandida ⇄ burbuja u oculta según `on_hide`).
- **Doble clic:** abrir el panel `main`.
- **Menú contextual:**
  - Mostrar/ocultar barra
  - Nueva tarea (voz)
  - Proveedor activo: *Anthropic · modelo* ▸ submenú con los proveedores guardados para cambiar rápido
  - Modo: Dictado / Ensayo / Segundo plano / Teclado y ratón (con marca en el activo)
  - Pausar notificaciones
  - Abrir panel
  - Configuración
  - Salir
- **Icono por estado:** reposo, escuchando, trabajando, pausado, error (ya existe `tray_graph_rgba` para el monitor; reutilizar el mecanismo de `set_icon`).
- **Tooltip vivo:** "AresDive · Anthropic claude-… · Ensayo".
- Añadir `tray_left_click: "toggle-bar" | "open-panel"` por si alguien prefiere el comportamiento anterior.

### 4.7 Proveedor: estado al abrir, cambio rápido, edición y respaldo

#### 4.7.1 Chip de estado en la barra

Al abrir la app y cada vez que cambie el proveedor, mostrar un **chip** pequeño (en la barra expandida o en `actions` al iniciar tarea; en reposo solo un punto de color en la burbuja):

| Estado | Color | Texto del chip | Cómo se determina |
| --- | --- | --- | --- |
| Conectado | verde | `Anthropic · modelo · 420 ms` | Última tarea correcta o prueba reciente. |
| Degradado | ámbar | `Respuesta lenta` / `Límite de cuota` | Latencia alta o error 429 reciente. |
| Caído | rojo | `Sin conexión` | Fallos consecutivos. |
| Sin configurar | gris | `Sin proveedor` | `NO_PROVIDER` / `NO_API_KEY`. |
| Local | azul | `Ollama · local` | `privacy::is_local_provider`. |

**Importante sobre cuota:** el README advierte que *Probar conexión puede consumir cuota*. Por eso:
- Para proveedores **locales**, comprobar al abrir (gratis).
- Para proveedores **remotos**, el estado sale de forma **pasiva** (resultado de la última tarea y errores recientes, más `list_provider_models` donde exista, que normalmente no consume tokens).
- Botón **Probar ahora** (explícito) que usa `test_provider_connection` y muestra la latencia.

#### 4.7.2 Cambio y edición rápida

- Clic en el chip abre un **selector** (en `actions` o menú de bandeja) con los proveedores que ya tienen clave guardada (`has_provider_key`), el modelo activo y atajos: *Cambiar*, *Editar* (abre `settings` en la pestaña Modelos con ese proveedor preseleccionado vía el evento `settings:tab` existente) y *Probar*.
- Guardar **perfiles** nombrados: `{ nombre, provider, model, endpoint, region, project, api_version }` (las claves siguen en el Administrador de credenciales de Windows, igual que hoy; **nunca** en las preferencias).
- Atajo opcional para alternar entre principal y respaldo.

#### 4.7.3 Respaldo automático con aviso

Diseño recomendado (**en el brain**, para que no se duplique una tarea a medias):

1. Preferencias nuevas: `fallback_provider` (perfil), `fallback_mode: "auto" | "ask" | "off"` (por defecto `auto` según tu respuesta), `fallback_on: ["timeout","rate_limit","server_error","network"]` (**no** conmutar por errores de autenticación del principal sin avisar claramente).
2. `providers::configuration` ya construye el mensaje `provider_config`. Extender para enviar también `fallback` (otro `provider_config`) y actualizar `packages/protocol/message.schema.json` + `tools/generate_protocol.py` (la CI ejecuta `git diff --exit-code` sobre los archivos generados, así que hay que regenerar y commitear).
3. En `brain/aresdive_brain/real_provider.py`, nueva clase `FallbackProvider([primary, secondary])`:
   - Si el principal falla **antes de emitir cualquier línea de comando**, pasa al respaldo y emite un evento `provider_switched { from, to, reason }`.
   - Si falla **a mitad** de una propuesta, **no** reintenta solo (evita comandos duplicados); informa y ofrece reintentar.
   - **Interruptor de circuito**: tras 2 fallos seguidos marca el principal como degradado durante 5 minutos y usa el respaldo directamente; luego reintenta en segundo plano de forma pasiva.
   - Respeta el presupuesto de tokens (`budget.py`) contando ambos intentos.
4. La privacidad se mantiene: **el consentimiento por (proveedor, endpoint)** debe existir también para el respaldo (`privacy::ensure_consent`). Si no existe, el respaldo **no se activa solo**: se pide en `actions`.
5. Aviso en `notice`: `Anthropic no respondió · usando OpenAI` con acción **Volver al principal**. Si `fallback_mode = "ask"`, el aviso pregunta antes: `Cambiar a OpenAI` / `Reintentar`.
6. Para voz ya existe `fallback_local` (Whisper); unificar la presentación para que el mismo aviso la cubra.

#### 4.7.4 Errores de voz

El caso de tus capturas (*Couldn't start voice → Retry*, *Sin proveedor de voz*) pasa a ser una pastilla `error` con acciones `Reintentar` y `Configurar voz`, usando la lista cerrada de `notice_action`.

### 4.8 Sistema de diseño de colores y tema en tiempo real

#### 4.8.1 Una sola capa de tokens

Crear `apps/windows/src/tokens.css` (importado antes que todo lo demás) con **toda** la paleta; `theme.css`, `style.css` y `windows.css` solo **consumen** variables.

```css
:root {
  /* identidad (cambia con el preset) */
  --ad-accent-h: 350;  --ad-accent-s: 85%;  --ad-accent-l: 42%;
  --ad-accent: hsl(var(--ad-accent-h) var(--ad-accent-s) var(--ad-accent-l));
  --ad-accent-hover: color-mix(in srgb, var(--ad-accent) 88%, white);
  --ad-accent-soft:  color-mix(in srgb, var(--ad-accent) 14%, transparent);
  --ad-accent-glow:  0 0 24px color-mix(in srgb, var(--ad-accent) 28%, transparent);
  --ad-accent-fg: #fff;                 /* se recalcula por contraste */

  /* estados (independientes del acento) */
  --ad-success: #6ccb5f;  --ad-warning: #fce100;  --ad-danger: #ff99a4;  --ad-info: #4cc2ff;

  /* superficies por tema */
  --ad-surface-1: …; --ad-surface-2: …; --ad-border: …;
}
```

Y se eliminan: `#ce1032` en `.settings-window`, `--wine/--pane/--tint` fijos, `rgb(28 30 38 …)` en `style.css`, `#ed2348` del subrayado de pestañas, y los `#ef4444` / `rgb(239 68 68)` de `pointer-layer.tsx` y `style.css`.

Usar **un solo** mecanismo de tema: `data-theme="dark|light|system"` (retirar la clase `.dark` o derivarla solo para Tailwind).

#### 4.8.2 Presets y color propio

| Preset | Acento | Uso |
| --- | --- | --- |
| Ares (actual) | `#C8102E` | Identidad de marca |
| Océano | `#0F7BFF` | |
| Violeta | `#7C5CFF` | |
| Esmeralda | `#10A37F` | |
| Ámbar | `#F59E0B` | |
| Grafito | `#8A94A6` | Sobrio |
| Personalizado | selector de color + hex | Se calcula el color de texto con contraste ≥ 4.5:1 y se avisa si no llega |

Ajustes nuevos: `accent_preset`, `accent_custom`, `density` (`compact` / `normal`), `corner_style` (`round` / `soft` / `sharp`), `glass_blur` (0-24 px).

#### 4.8.3 Tiempo real

- Nuevo comando `preview_preferences(preferences)` (capability de `settings`) que **no guarda**, solo emite `preferences:preview` a todas las ventanas.
- En `settings.tsx`, la función `change()` (≈ línea 370) llama a `applyPreferences(draft)` localmente y a `preview_preferences`; **Cancelar** emite `preferences:changed` con el último valor guardado para revertir; **Guardar** persiste como hoy.
- `applyPreferences` (`preferences.ts`) debe escribir también `--ad-accent-*`, densidad y radios, de modo que una sola función aplique todo y todas las ventanas (barra, `notice`, `actions`, `pointer-layer`, `main`) reaccionen al instante.
- `pointer-layer` y `notice` no pueden invocar comandos: reciben los valores por el **evento** (`preferences:preview` / `preferences:changed`), igual que `overlay` hoy recibe `agent-phase`.
- Cambio de tema del sistema en vivo: escuchar `matchMedia("(prefers-color-scheme: dark)")` cuando `theme === "system"`.

**Aceptación:** al mover el selector de color en Configuración, la barra, la pastilla y el cursor guía cambian **mientras** se mueve, sin pulsar Guardar; Cancelar revierte todo.

### 4.9 Cursor guía personalizable

Recordatorio: esto personaliza el **cursor que dibuja AresDive** para mostrar dónde actuará el agente (`pointer-layer.tsx`), no el puntero real de Windows.

Ajustes nuevos (pestaña General → "Cursor del agente"):

| Ajuste | Opciones | Por defecto |
| --- | --- | --- |
| `cursor_style` | Flecha, Punto, Anillo, Mira | Flecha |
| `cursor_color` | Seguir acento / color propio | Seguir acento |
| `cursor_size` | 16–40 px | 22 |
| `cursor_trail` | Apagada / Corta / Larga | Corta (hoy `TRAIL_LEN = 8`) |
| `cursor_ripple` | sí / no | sí |
| `cursor_label` | mostrar etiqueta del control | sí |
| `pointer_speed` | ya existe (0-… %) | 100 |

Implementación:
- Exponer variables CSS `--ad-cursor-color`, `--ad-cursor-size` y reemplazar los rojos fijos (`fill="#ef4444"`, anillo, estela, ondas).
- La capa recibe un evento `pointer-style` emitido desde Rust (al iniciar y en cada `preferences:changed/preview`), porque **no** puede llamar a `load_preferences`.
- Vista previa **en vivo** dentro de Configuración: un cuadro pequeño con una animación en bucle (cursor viajando a un botón y haciendo clic).
- `reduced-motion`: sin estela ni ondas expansivas, solo destello (ya se maneja).
- Sigue siendo `WDA_EXCLUDEFROMCAPTURE`, para que el cursor guía no aparezca en las capturas que se envían al análisis.

### 4.10 Tiempo real en todo

Lista de datos que deben actualizarse sin recargar ni guardar:

- Tema, acento, densidad, estilo del cursor (§4.8 y §4.9).
- Transcripción parcial y nivel del micrófono (ya existen `mic-level` y `partial`; mover el texto a `notice` tipo `live` si se quiere el estilo Skydive).
- Pasos, tiempo transcurrido y cuenta regresiva (hoy dos temporizadores de 200 ms en `command-bar.tsx`; en `actions` usar un solo `requestAnimationFrame` o intervalo compartido).
- Estado del proveedor, latencia y respaldo activo (`provider-status`).
- Historial de tokens/s y latencia: hoy se guarda en `localStorage` (`aresdive.inferenceHistory`, `aresdive.apiLatencyHistory`) desde la barra; mover a un evento `task-metrics` para que `performance.tsx` lo reciba en vivo aunque la barra esté cerrada.
- Preferencias entre ventanas: una sola fuente de verdad en Rust y un único evento.

### 4.11 Mejoras adicionales que aportan mucho

1. **Seguir al monitor activo:** la barra se muestra en el monitor de la ventana en primer plano.
2. **Auto-colapso por inactividad** (ajuste, por ejemplo 30 s) → burbuja semitransparente.
3. **Ocultar durante pantalla completa** (juegos/vídeo): ya existe `block_fullscreen_shortcuts` (`desktop::is_fullscreen_active`); añadir `hide_bar_in_fullscreen`.
4. **Transcripción en la pastilla** (estilo captura 5) con botón "Enviar ahora" / "Editar" antes de ejecutar, útil cuando el reconocimiento se equivoca.
5. **Atajo para alternar proveedor principal/respaldo** y para abrir el selector.
6. **Sonidos y háptica visual:** reutilizar `playCue` (`sound-manager.ts`) para error/éxito de la pastilla.
7. **Accesibilidad:** foco visible, `aria-live`, tamaño mínimo de objetivo táctil 24×24 px (WCAG 2.2), contraste calculado para el acento propio, `forced-colors`.
8. **i18n real:** mover los textos de `command-bar.tsx`, `notice.tsx` y `actions.tsx` a `i18n.ts` (`es` y `en`); hoy hay cadenas fijas en español.
9. **Telemetría local opcional** de errores de ventana (sin contenido), reutilizando `telemetry.rs`.
10. **Restaurar valores predeterminados por sección** (hoy hay un botón global en `i18n.ts`: `restore_defaults`).
11. **Landing:** actualizar capturas y la sección *Comparativa* con la barra nueva; corregir el README (§1.2-K) y el selector de descarga cuando exista release.

### 4.12 Refactor que conviene hacer *antes* o *durante*

| Archivo | Problema | Acción |
| --- | --- | --- |
| `src-tauri/src/main.rs` (1856 líneas) | Mezcla sesión, fases, atajos, ventanas y bandeja | Extraer `windows.rs` (posiciones/ventanas), `tray.rs`, `phases.rs`, `shortcuts.rs`; dejar `main.rs` como arranque. |
| `src/command-bar.tsx` (876) | Estado de barra + actividad + confirmación + consentimiento | Dividir en `command-bar.tsx` (solo barra), `actions.tsx`, `notice.tsx`, `use-brain-events.ts`, `task-labels.ts`. |
| `src/settings.tsx` (1462) | Una sola función gigante | Un archivo por pestaña (`settings/models.tsx`, `voice.tsx`, `shortcuts.tsx`, `privacy.tsx`, `general.tsx`, `performance.tsx`). |
| `style.css` + `windows.css` | Estilos duplicados y con orden frágil | `tokens.css` → `base.css` → un CSS por superficie (`bar.css`, `notice.css`, `actions.css`, `settings.css`, `pointer.css`). |
| Tests | Rust cubre atajos y confirmaciones; nada de colocación de ventanas | Añadir pruebas de `dock::place_bar`, de la cola de `notice`, de `FallbackProvider` (`brain/tests/`) y capturas de Storybook para barra/pastilla/acciones (ya existe `.storybook`). |

---

## 5. Cambios de contrato (checklist técnico)

**`tauri.conf.json`**
- Añadir ventanas `notice` y `actions` (transparentes, sin decoración, `alwaysOnTop`, `skipTaskbar`, `shadow:false`, `focus:false`, `visible:false`).
- Eliminar `overlay` cuando su contenido se haya migrado.

**`src-tauri/build.rs`** (lista de comandos autogenerados en `permissions/autogenerated/`)
- Añadir: `preview_preferences`, `notice_action`, `notice_resize`, `collapse_command_bar`, `expand_command_bar`, `quit_app`, `switch_provider`, `list_provider_profiles`, `provider_status`.

**`src-tauri/capabilities/`**
- Nuevos `notice.json` y `actions.json` con permisos mínimos; actualizar `command-bar.json` (quitar `confirm-action` y `grant-provider-consent`, añadir los de colapso) y `settings.json` (`preview_preferences`).
- Ampliar el test de `main.rs` que verifica que `overlay` y `pointer-layer` no tienen permisos de comandos para cubrir también la pastilla.

**Eventos nuevos (Rust → ventanas)**
`notice:show`, `notice:hide`, `actions:show`, `task-snapshot`, `provider-status`, `provider-switched`, `preferences:preview`, `pointer-style`, `bar:shape` (`bar | bubble | hidden`).

**Protocolo del brain** (`packages/protocol/message.schema.json`, `message.ts`; se regeneran con `python tools/generate_protocol.py`)
- `provider_config.fallback` (opcional), evento `provider_switched`, y código de error `provider_exhausted`.

**Preferencias nuevas** (`settings.rs` + `preferences.ts`; mantener el mismo nombre en ambos y valores por defecto retrocompatibles)

```
bar_position, bar_anchor_x, bar_edge_margin, on_hide, tray_left_click,
accent_preset, accent_custom, density, corner_style, glass_blur,
cursor_style, cursor_color, cursor_size, cursor_trail, cursor_ripple, cursor_label,
fallback_provider, fallback_mode, fallback_on, provider_profiles,
auto_collapse_secs, hide_bar_in_fullscreen
```

---

## 6. Plan por fases

| Fase | Objetivo | Incluye | Criterio de salida |
| --- | --- | --- | --- |
| **0. Preparación** (0.5-1 día) | Base limpia | Extraer `windows.rs`/`tray.rs`; crear `tokens.css`; arreglar README; tests de colocación (`dock.rs`) con la función pura. | `cargo test` y `npm run build` en verde; sin cambio visible. |
| **1. Barra anclada y compacta** (1-2 días) | Lo más visible | §4.1 y §4.2; la barra deja de expandirse. | Barra pegada encima de la barra de tareas en 100/150/200 % y varios monitores. |
| **2. Pastilla `notice`** (1-2 días) | Errores pequeños | §4.3 y §4.7.4; retirar `setupPrompt` de la barra. | "Sin proveedor de voz" es una pastilla con **Configurar voz**. |
| **3. Ventana `actions`** (2-3 días) | Acciones y confirmación aparte | §4.4; mover confirmación, consentimiento, portapapeles y pasos. Eliminar `overlay`. | Ninguna confirmación aparece en la barra; vencer cancela. |
| **4. Ocultar, burbuja y bandeja** (1-2 días) | La app "sigue ahí" | §4.5 y §4.6. | Ocultar → burbuja; X en hover; clic izquierdo en bandeja alterna. |
| **5. Tema en vivo y paleta** (2 días) | Colores | §4.8; sustituir todos los colores fijos. | Cambiar acento se refleja al instante en todas las ventanas; Cancelar revierte. |
| **6. Cursor del agente** (1 día) | Personalización | §4.9. | Vista previa en vivo y cambios aplicados a `pointer-layer`. |
| **7. Proveedores: estado y respaldo** (3-4 días) | Robustez | §4.7.1-§4.7.3; `FallbackProvider`, protocolo, pruebas en `brain/tests`. | Apagar el proveedor principal → la tarea sigue con el respaldo y avisa. |
| **8. Pulido** (2 días) | Calidad | §4.10 y §4.11, i18n, accesibilidad, Storybook, landing. | Revisión manual con micrófono, proveedor real y DPI distintos. |

Las fases 1-4 son las que más cambian lo que ves; la 7 es la más delicada (seguridad y protocolo), por eso va después de estabilizar las ventanas.

---

## 7. Riesgos y cosas a vigilar

- **Foco y teclado.** Las ventanas no activables (`WS_EX_NOACTIVATE`) pueden no recibir teclas; solo `actions` con confirmación pendiente debe activarse, y debe devolver el foco a la app previa. Probar con Alt+Tab, juegos y apps con `UAC`.
- **Barra de tareas y DPI.** Probar barra de tareas con ocultación automática, a la izquierda/derecha, y escala mixta entre monitores.
- **Pantalla completa.** No mostrar la barra encima de vídeos/juegos si el usuario lo pidió.
- **Seguridad del contrato.** La lista de acciones de `notice_action` debe ser **cerrada** y validada en Rust; nada de ejecutar texto recibido del frontend.
- **Respaldo y privacidad.** No enviar datos a un proveedor sin consentimiento; documentarlo en `docs/threat-model.md` y en la pantalla de Privacidad.
- **Cuota.** Las pruebas de conexión gastan cuota; el estado debe ser pasivo salvo que el usuario pida probar.
- **Carrera de eventos.** Si una ventana se abre tarde (p. ej. `actions`), debe pedir un `task-snapshot` para no perder pasos anteriores.
- **Compatibilidad de preferencias.** Los campos nuevos deben tener valor por defecto para que perfiles guardados antes sigan cargando (`#[serde(default)]`).
- **Windows 10 vs 11.** `backdrop-filter` y transparencias se comportan distinto; mantener el modo sólido (`data-transparency="off"`).

---

## 8. Definición de "terminado" (checklist final)

- [ ] La barra queda pegada encima de la barra de tareas y no se expande nunca.
- [ ] La barra en reposo mide ≤ 52 px de alto.
- [ ] Los errores y avisos salen como pastilla de una línea, con botón de acción y X.
- [ ] Las acciones tienen su propia ventana con registro de pasos y confirmación; vencer cancela.
- [ ] "Ocultar" deja una burbuja; la X aparece al pasar el mouse; salir con tarea activa pide confirmación.
- [ ] Clic izquierdo en la bandeja muestra/oculta la barra.
- [ ] El estado del proveedor se ve al abrir y se puede cambiar/editar/probar desde la barra o la bandeja.
- [ ] Si el principal falla, el respaldo entra solo y avisa (o pregunta, según el ajuste), con "Volver al principal".
- [ ] Cambiar color/tema/cursor se ve en vivo en todas las ventanas y Cancelar revierte.
- [ ] No quedan colores rojos fijos fuera de `tokens.css`.
- [ ] Pruebas: `cargo test`, `pytest brain/tests`, `npm run build` y CI en verde, con `python tools/generate_protocol.py` sin diferencias.
- [ ] README y landing actualizados.

---

## 9. Prompt sugerido para empezar con Claude Code

> (Guarda este archivo en el repo como `docs/PLAN-DE-MEJORAS.md`.) Lee `docs/PLAN-DE-MEJORAS.md` completo y el repo. Empieza por la **Fase 0** y la **Fase 1**: extrae `windows.rs` y `tray.rs` de `main.rs`, crea `dock.rs` con `place_bar` y sus pruebas, ancla `command-bar` al área de trabajo del monitor activo y reduce su tamaño según §4.2. No cambies el modelo de seguridad ni los permisos de `pointer-layer`. Al terminar cada fase, ejecuta `cargo test`, `npm run build` y `pytest brain/tests`, y resume qué cambió y qué falta.