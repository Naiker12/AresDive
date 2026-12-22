# Auditoría de Freefall para AresDive en Windows

Referencia local [Freefall](../../freefall/README.md), revisión `67d3757`. Base de AresDive `eb80901`. Los vínculos al repositorio vecino suponen que ambas carpetas están una al lado de la otra.

**Decisión de producto.** Mantener Tauri, React, Rust y el motor Python de AresDive. La prioridad es que el usuario vea dónde se actuará, pueda intervenir y conozca el resultado. Freefall ofrece dos referencias distintas. La aplicación Swift enseña el comportamiento visual y el cliente Rust para Windows aporta controles del sistema. Su cliente Windows es preliminar y se maneja por línea de comandos. Este informe no atribuye a Skydive las técnicas internas de Freefall.

## Avance posterior a la auditoría

Los hallazgos de la tabla describen la revisión de partida. En la primera fase se aplicaron los siguientes cambios.

- [Control exclusivo](../apps/windows/src-tauri/src/desktop_control.rs). Un archivo con acceso exclusivo por usuario impide que dos instancias de AresDive actúen al mismo tiempo. El bloqueo dura lo que vive el identificador abierto. No impide abrir una segunda barra ni coordina programas de terceros. Una prueba usa un segundo proceso real y comprueba que el recurso puede reservarse de nuevo después de liberarlo.
- [Puntero](../apps/windows/src/pointer-layer.tsx). Las guías de flecha, punto, círculo y resaltado mueven solo la representación visual durante 1,8 segundos. Drive deja visible el ratón de Windows y el anillo de destino. Una onda requiere la respuesta correcta del ejecutor para el mismo clic. No certifica que la aplicación haya completado la tarea. Una cancelación retira la previsualización.
- [Protección del destino](../apps/windows/src-tauri/src/input.rs). El recorrido comprueba el foco y se interrumpe si la desviación supera 6 píxeles físicos entre muestras. Antes del clic se comprueba la posición exacta y la ventana bajo el puntero. Se eliminó la selección de la propia barra al expirar el plazo sin destino.
- [Escritura local](../apps/windows/src-tauri/src/dictate.rs). La vigilancia del teclado y de los clics se extiende al Bloc de notas y al dictado. Una escritura interrumpida ya no deriva automáticamente en una copia al portapapeles.
- Pruebas posteriores de AresDive, 82 de Rust aprobadas y 5 omitidas, 21 del frontend aprobadas. La compilación web generó un archivo principal de 851,14 kB, 275,87 kB con gzip. Las pruebas matemáticas del movimiento simulan intervalos de 20, 60 y 120 fotogramas por segundo. Queda pendiente observar la fluidez, el escalado mixto y la toma de control humana en el escritorio real.

## Alcance y evidencia

Inventario de los 770 archivos registrados en Freefall, análisis sintáctico de los 347 Python y revisión dirigida de las rutas críticas entre 193 archivos Swift, 82 Rust y los demás componentes. Hay 243 archivos en tests y 90 en app/Tests. Se examinó la separación entre plataformas, los contratos, las pruebas, la configuración de integración continua, las mediciones publicadas y el empaquetado. No se leyó manualmente cada línea. En Windows no se ejecutó la interfaz Swift, el instalador, el cliente Linux ni una sesión con proveedores reales. Las pruebas de biblioteca no demuestran la calidad visual ni la latencia de escritorio.

## Qué hace el puntero

1. [ClientSession.swift](../../freefall/app/Sources/FreefallClient/ClientSession.swift#L992) convierte la ubicación de la captura a coordenadas globales. Durante la evaluación puede adelantar la animación. Una petición rechazada retira la previsualización.
2. [BuddyModel.swift](../../freefall/app/Sources/FreefallClient/UI/BuddyModel.swift#L241) separa guía, previsualización y acción. En guía mueve una figura superpuesta y mantiene quieto el ratón real. La previsualización desactiva la onda de clic. En la ruta con una acción al aterrizar, el modelo programa la devolución de llamada 50 ms después de llegar. Ese valor pertenece al código Swift, no es una medición de Skydive.
3. [Windows](../../freefall/clients/windows/src/win/input.rs) separa las operaciones dirigidas a una ventana de la entrada física simulada de Drive. [UI Automation](../../freefall/clients/windows/src/uia.rs) es la primera opción para controles. Los atajos sin soporte en segundo plano deben rechazarse de forma explícita.
4. En la revisión inicial [AresDive](../apps/windows/src-tauri/src/main.rs) publicaba proposed y acting antes de ejecutar. [La capa visual](../apps/windows/src/pointer-layer.tsx) colocaba de golpe el puntero en el centro al recibir acting y activaba la onda. Puede parecer un clic aunque falle el paso. La ruta local de Bloc de notas tampoco pasa por esos eventos. Esto explica una diferencia de diseño, pendiente de validación visual.

**Propuesta.** Conservar la capa transparente. Asociar cada movimiento al identificador de acción, monitor, escala y versión de captura. Animar solo el puntero virtual en guía. En Drive seguir la trayectoria real con una sola representación visual del agente. Mostrar la onda al confirmar el evento de clic, nunca al escribir, proponer o cancelar. El estado final depende de la verificación posterior. Probar dos pantallas a 100 % y 150 %, una con origen negativo, y repetir con movimiento reducido. No ocultar globalmente el cursor del usuario.

## Prioridades y pruebas de aceptación

| Orden | Hallazgo y evidencia | Decisión para AresDive | Cómo se acepta |
|---|---|---|---|
| 1 | [Las órdenes rápidas de Freefall](../../freefall/src/freefall/instant.py) atraviesan las reglas del modo. En AresDive se intentaba la orden local antes de pasar el modo al planificador. | Corregido en Ensayo. Revisar también Segundo plano y la confirmación de órdenes locales de Drive. | En Ensayo, abrir, escribir, cerrar y borrar historial no cambian nada. Saludo y detener voz siguen disponibles. |
| 2 | [El bloqueo de actuación](../../freefall/src/freefall/safety/acting.py) excluye sesiones de otros procesos. La sesión de AresDive se guarda en el proceso y no encontré un bloqueo equivalente entre instancias. | Incorporar exclusión por usuario para acciones reales. La segunda instancia debe enfocar la primera y abandonar la acción. | Dos lanzamientos simultáneos producen una sola escritura. Tras un cierre anormal es posible volver a actuar. |
| 3 | [Segundo plano](../../freefall/clients/windows/src/background.rs) se limita al destino vinculado. En [dictate.rs](../apps/windows/src-tauri/src/dictate.rs) todavía hay atajos locales con SetForegroundWindow. | Vincular proceso, hora de creación y ventana. Evitar cambios de foco en Segundo plano. Ante incompatibilidad, pedir cambiar a Drive. | Escribir en otra app mientras el agente trabaja no desvía texto ni provoca cierres. |
| 4 | Un cambio en el título de una pestaña o una búsqueda coincidente no prueba que se cerró la pestaña correcta ni que el resultado sea privado. | Verificar identidad de pestaña, número de pestañas y contexto privado mediante accesibilidad. Si falta evidencia, indicar «No pude comprobarlo». | Probar dos pestañas con título idéntico, carga tardía y una ventana normal con la misma búsqueda. |
| 5 | [Los hooks de Freefall](../../freefall/clients/windows/src/hooks.rs) distinguen la entrada del agente. AresDive ya etiqueta eventos y detecta dos Escape. La vigilancia del proceso se configura en la ruta de tarea. | Extender la vigilancia explícita a la escritura local y comprobar modificadores físicos antes de enviar teclas. | Clic humano, cambio de destino o doble Escape detienen la escritura. Ninguna tecla queda retenida. |
| 6 | El puntero se adelanta al resultado y usa un solo factor de escala. | Sincronizar animación, clic y resultado según el apartado anterior. | Una acción denegada no dibuja onda. Cada clic real genera una sola onda. |
| 7 | [CompanionNotice](../../freefall/app/Sources/FreefallCore/CompanionNotice.swift) ofrece un resumen de 40 caracteres por palabras y una explicación larga. AresDive ya tiene [mensajes por código](../apps/windows/src/human-notice.ts). | Utilizar un único aviso anclado. Mantener el detalle bajo demanda. Reducir el texto por palabras y ancho disponible. | Sin solapamientos en español, con reintento visible. Error persistente hasta resolver o cerrar, éxito temporal. |
| 8 | [La transcripción anticipada](../../freefall/src/freefall/audio/early.py) aprovecha el silencio final. En AresDive existe [EarlyTranscriber](../brain/aresdive_brain/early_stt.py) sin consumidor de producción identificado. | Integrar detrás de una opción experimental o retirar tras decidir. Conservar la transcripción parcial actual. | Si el usuario continúa hablando se descarta la versión anterior y se ejecuta una sola frase final. |
| 9 | [Live](../../freefall/src/freefall/live/agent.py) coordina audio, pantalla y herramientas. [El servidor de AresDive](../brain/aresdive_brain/server.py#L168) tiene /live, pero la ruta de tareas Windows conecta a /ws. | Mantener Live experimental hasta integrar cliente, consentimiento, interrupción y desconexión. | Con Live desactivado no hay flujos de audio o pantalla de esa sesión. Desconectar cancela recursos y acciones pendientes. |
| 10 | [StreamGuard](../../freefall/src/freefall/brain/stream_guard.py) necesita posición e intento para distinguir reenvíos de repeticiones intencionales. | Verificar esos datos en cada adaptador de AresDive antes de prometer ejecución única. | Una reconexión no duplica clics. Dos desplazamientos solicitados se conservan. |

## Qué aprovechar y qué descartar por componente

| Componente de Freefall | Decisión |
|---|---|
| Swift, FreefallApp y FreefallClient | Adaptar recuperación, mensajes, animación y confirmación. Evitar una segunda interfaz o portar AppKit a Windows. |
| Windows Rust y núcleo común | Reutilizar como referencia la identificación de ventanas, las pruebas con entradas falsas, las reglas de privacidad y la liberación de teclas. Mantener el ejecutor de AresDive. |
| [Privacidad](../../freefall/clients/core/src/privacy.rs) y [captura](../../freefall/clients/windows/src/frame.rs) | En modo privado, si desaparece el destino, detener la captura. Nunca ampliar a todo el escritorio como recuperación. Probar campos de contraseña, ventanas ocultas y diálogos. |
| [Planificador](../../freefall/src/freefall/brain/loop.py), decisiones y proveedores | Mantener la ejecución ordenada y volver a observar tras cada acción. No añadir otro modelo de pago hasta medir coste, errores y esperas. |
| Audio, capturas y modelos en vivo | AresDive ya tiene FrameRing, ChangeGate y adaptadores. Medir fotogramas descartados, pausas y bytes enviados antes de añadir más rutas. |
| [Rutinas](../../freefall/src/freefall/tasks/routines.py), MCP y memoria | Posponer. Si se adoptan, guardar pasos aprobados y parámetros revisables, sin texto sensible ni capturas por defecto. |
| Protocolo, Rust experimental y Linux | Usar casos de compatibilidad entre Python y Rust. Mantener un solo contrato de AresDive. No importar el cliente Linux ni duplicar el motor. |
| [CI](../../freefall/.github/workflows/ci.yml), [mediciones](../../freefall/BENCHMARKS.md) e instalación | Separar pruebas simuladas de pruebas físicas y verificar un instalador limpio. Las mediciones públicas de modelos no predicen el rendimiento de AresDive. |

## Limpieza efectuada

- La ventana antigua de estado ya se había retirado en la revisión 7a1ca8b. Se eliminaron los dos emisores de nivel del micrófono sin receptor, el comando Rust, su registro y su permiso. Se conservan los medidores locales, el análisis de voz y los eventos de fase que consume el puntero.
- Se retiró el bucle especial del Bloc de notas de 24 ms por carácter. Ahora pasa el texto completo al escritor común que valida el foco y permite cancelar entre unidades de escritura con una pausa configurada de 15 ms. Se mantiene la verificación del documento. Son constantes del código, no tiempos medidos.
- Los atajos locales y Ctrl+N usan el mismo constructor de teclas y envío que Drive. Esto conserva las marcas del agente, las teclas extendidas y la liberación tras envíos parciales.
- Se retiró la posibilidad de ejecutar operaciones externas o vaciar el historial desde órdenes locales en Ensayo. Se añadió una prueba de selección de la simulación. El modo activo pasa explícitamente de React a Rust.
- Se incorporó [la licencia de Freefall](Freefall-LICENSE.txt) para acompañar los módulos que ya declaran adaptaciones. Revisar la atribución de terceros en el instalador antes de distribuir.

**Conservar.** La barra, el aviso, la confirmación, las anotaciones y la configuración tienen funciones distintas. Actividad todavía contiene consentimiento de proveedor, revisión del portapapeles y respaldo de confirmación. No eliminar esas superficies hasta trasladar sus funciones y probarlas. El objetivo visual es una barra y un aviso habitual, con detalles solo cuando sean necesarios.

## Protocolo de validación en un escritorio de prueba

Usar documentos temporales y dos perfiles de navegador sin datos personales. Repetir saludo, Bloc vacío y restaurado, búsqueda privada, pestañas duplicadas, cierre de navegador, micrófono ausente, proveedor lento, guía, rechazo y toma de control. Registrar por orden el modo, primer cambio de interfaz, primera acción externa, resultado verificado, clics adicionales y ventanas imprevistas. Separar arranque frío y caliente. Publicar recuentos, mediana y p95 solo después de recopilar muestras suficientes. Bloquear la entrega si se actúa en otra ventana o se declara éxito tras una acción rechazada.

## Resultados de esta revisión

| Proyecto | Prueba | Resultado |
|---|---|---|
| Freefall | Python, selección de órdenes, atajos, repeticiones, decisiones locales, privacidad y exclusión de procesos | 428 aprobadas en la última ejecución. Con MCP 1.30.0 una ejecución anterior falló al recuperar el bloqueo tras terminar el proceso de prueba. Repetir bajo carga antes de adoptar esa implementación. |
| Freefall | Cargo con --locked --lib para freefall-client-core, freefall-protocol y freefall-windows | 150 aprobadas. Sin integración gráfica. |
| AresDive | pytest brain/tests | 135 aprobadas |
| AresDive | cargo test en apps/windows/src-tauri | 79 aprobadas, 5 ignoradas |
| AresDive | npm test y npm run build en apps/windows | 18 aprobadas y compilación correcta. Vite advierte de un archivo JavaScript de 849,99 kB, 275,48 kB comprimido con gzip. |

Las pruebas Python de Freefall utilizaron un entorno temporal con Pillow, MSS y MCP 1.30.0, además de bibliotecas del entorno local. La primera tentativa con una versión diferente de MCP no tenía la función de prueba requerida. No se cambió el entorno de dependencias de AresDive. Esta selección no equivale a ejecutar toda la matriz de integración continua.
