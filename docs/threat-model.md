# Modelo de amenazas de AresDive para Windows

## Alcance

El cliente Tauri arranca el cerebro como proceso hijo en un puerto efímero de `127.0.0.1` (`SO_EXCLUSIVEADDRUSE` en Windows) con un token aleatorio de al menos 32 bytes por sesión. El token nunca viaja por el cable: ambos lados completan un desafío-respuesta mutuo HMAC-SHA256 vinculado al rol (`brain` / `client`) antes de intercambiar `provider_config` o claves de API, y el servidor rechaza encabezados `Origin`. Las tareas comienzan en `dry-run`. `background` y `drive` requieren activación explícita, una ventana observada, identificadores del proceso y ventana, una época de observación y una confirmación separada para cada acción.

Antes del primer envío a un proveedor remoto se exige consentimiento persistente por `(proveedor, endpoint)`, revocable desde Configuración → Privacidad. Las observaciones envían nombres saneados (con tope de longitud y enmascarado de correos, secuencias largas de dígitos y patrones de token) y tipos de controles, nunca valores de campos. El audio viaja como carga binaria cruda por IPC y sus buffers se sobrescriben con `zeroize` en Rust (y ceros en `bytearray` en Whisper local) tras su uso. Los modelos de Whisper descargados se verifican con manifiesto SHA-256 (`checksums.sha256`) antes de cada carga en modo offline. El historial local se cifra con DPAPI (`history.dpapi`) y se purga al iniciar y al guardar ajustes.

Las capacidades de Tauri están declaradas en `build.rs` y separadas por ventana; las capas visuales (`overlay` y `pointer-layer`) no tienen permisos para invocar comandos de la aplicación. La CSP añade `object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'` manteniendo `connect-src ipc: http://ipc.localhost`.

Las ventanas `notice` y `actions` tienen capacidades separadas. `notice` solo puede leer el aviso pendiente y ejecutar una acción de una lista cerrada (`open-settings:voice`, `open-settings:models`, `retry-voice`, `resume-session`, `stop-session`, `switch-back-provider`, `confirm-exit`); no puede enviar comandos arbitrarios ni robar foco (`WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` y `SW_SHOWNOACTIVATE`). `actions` solo puede leer una instantánea, ajustar su tamaño acotado (`actions_resize`) y encolar peticiones permitidas. La barra consume la cola a través de `actions_take_requests`: las solicitudes caducan tras diez segundos y las decisiones deben coincidir con el identificador de confirmación o consentimiento vigente. El ejecutor vuelve a verificar la aprobación y su vencimiento. La cola está limitada a 32 solicitudes. Estas ventanas se excluyen de capturas mediante `WDA_EXCLUDEFROMCAPTURE` cuando Windows lo permite. La ventana `confirmation` muestra una vista de la misma solicitud: solo puede leer la instantánea y usar el puente limitado de decisiones. Su posición se calcula en Rust a partir del rectángulo observado de la ventana objetivo; si falta el rectángulo, no es válido o no cabe sin cubrir el objetivo, la confirmación permanece en `actions`. El identificador, la acción, el destino y el plazo se vuelven a validar en la sesión y el ejecutor. La ventana no puede invocar directamente el ejecutor y se excluye de capturas cuando Windows lo permite.

El respaldo automático de proveedor (`FallbackProvider`) solo conmuta antes de emitir la primera línea de comando (evitando duplicar acciones), no conmuta silenciosamente ante errores de autenticación, abre un circuito temporal tras dos fallos consecutivos y requiere consentimiento independiente por `(proveedor, endpoint)` para cualquier respaldo remoto.

## Modo manos libres (sesión continua)

El modo `session` (opcional y apagado por defecto; `push` sigue siendo el predeterminado) mantiene un `AudioWorklet` local con búfer circular PCM16 a 16 kHz mono:

- **El silencio y el ruido ambiente nunca salen del equipo.** Solo se envía un WAV (máx. 20 s / 2 MB) cuando el detector RMS local confirma ≥ 5 fotogramas con voz y la frase cierra por silencio (700–2000 ms, histéresis del 70 %) con ≥ 400 ms de duración.
- **Sin aprobaciones por voz.** Durante una confirmación pendiente solo se aceptan órdenes explícitas de parada/cancelación (`cancela`, `detente`, `para`). Ninguna frase puede aprobar acciones reales; siempre se requiere clic o `Ctrl+Enter`.
- **Control durante tareas y pausa durante TTS.** Con una tarea activa solo se procesan comandos cortos de control (`para`, `detente`, `pausa`). La captura se pausa mientras el TTS habla y espera ~300 ms tras terminar para evitar autoescucha.
- **Límites y fin automático.** Topes configurables por minuto (`session_max_phrases_per_min`) y duración (`session_max_minutes`) aplicados en cliente y en `transcribe_audio`. Doble Esc global, botón Detener, bloqueo del escritorio (`OpenInputDesktop`), inactividad (`session_idle_minutes`), cambio de motor/micrófono o errores cierran la sesión con aviso. La transcripción parcial (`realtime`) se desactiva automáticamente en sesión con motores en la nube.

## Autorización de acciones

El policy gate del cerebro clasifica de forma conservadora las acciones de interfaz como R3. La UI muestra la acción, el destino y el riesgo. Rechazo, vencimiento o parada cancelan el comando. El cliente vuelve a comprobar el destino, la tarea, la época y la identidad exacta de la acción aprobada. Consume cada aprobación una sola vez.

`background` admite `type #N` mediante `ValuePattern` y `press #N` mediante `InvokePattern`. Antes de actuar, el ejecutor vuelve a inspeccionar el mapa de controles, exige un `AutomationId` único y verifica ventana, PID, hora de creación del proceso, estado habilitado y campo no protegido. El texto se verifica con lectura posterior. `Invoke` no ofrece una prueba genérica de que la acción haya producido el resultado esperado.

`drive` admite un clic sencillo dentro del área útil de la ventana seleccionada, texto literal JSON de hasta 512 caracteres y teclas de una lista acotada. Verifica el proceso y el foco antes de enviar entradas. Esc dos veces, el botón Detener o una entrada física sobre el proceso objetivo detienen la tarea. La detección de intervención humana depende de los hooks de teclado y ratón de Windows.

`run_program` y comandos que quedan fuera de las capacidades de cada modo se rechazan. No existe un ejecutor genérico para shell, archivos, API, red externa o programas arbitrarios. El carril local sin LLM (`dictate.rs`) admite únicamente una lista blanca cerrada de utilidades (`notepad.exe`, `calc.exe`, `explorer.exe`), escritura literal Unicode en el Bloc de notas recién abierto (`OpenNotepadAndType`, hasta 512 caracteres, verificando que el proceso en primer plano sea `notepad.exe`), apertura en modo incógnito de Chrome/Edge/Brave/Firefox desde rutas estándar con bandera fija y URL `https://`, sitios HTTPS prefijados (YouTube, Gmail, GitHub, WhatsApp Web), teclas fijas de volumen/multimedia/navegación, hora/fecha local y búsquedas `https://` en el navegador predeterminado mediante `ShellExecuteW`, sin pasar por consola ni permitir argumentos arbitrarios.

## Aislamiento y límites

Observación, captura y cada operación UIA corren en un proceso hijo separado. El hijo se asigna a un Windows Job Object con terminación al cerrarse el Job. Detener la tarea o alcanzar 15 segundos finaliza el proceso, lo que evita que un proveedor UIA bloqueado retenga la sesión de AresDive. La terminación no revierte cambios que la aplicación ya haya aplicado.

La captura rechaza ventanas con protección de visualización, árboles incompletos y controles de contraseña que UIA expone. Estas señales no reconocen todo dato privado visible. El overlay usa `WDA_EXCLUDEFROMCAPTURE` cuando Windows lo permite.

El cerebro limita cada tarea a 40 líneas, 60 segundos, 32768 caracteres de salida y presupuesto de tokens por tarea y diario (`ARESDIVE_MAX_TASK_TOKENS` / `ARESDIVE_MAX_DAILY_TOKENS`). Una tercera repetición consecutiva detiene la tarea. El registro JSONL opcional omite el texto de las acciones y el contenido de pantalla. El registro append-only es una protección de aplicación y no impide alteraciones de otros procesos.

## Riesgos y trabajo pendiente

- La captura usa `PrintWindow` con redacción local opcional (rostros/texto). Por defecto no se envía al cerebro; el usuario puede activar explícitamente `send_screenshots` en **Privacidad** para adjuntar una imagen PNG (máx. 2 MB) solo en modos `background`/`drive`, manteniendo exclusiones, bloqueo de contraseñas y afinidad de pantalla. Si la captura falla, la tarea continúa solo con UI Automation.
- El saneamiento de nombres de controles reduce exposición accidental, pero no reemplaza el consentimiento ni la aprobación por acción.
- Un proceso malicioso con los mismos permisos de usuario puede inspeccionar memoria o variables de entorno.
- Falta firma **Authenticode** / actualizador firmado (`bundle.active: false`) y verificación manual interactiva en múltiples escalas DPI (100/150/200 %) y distribuciones de teclado.
