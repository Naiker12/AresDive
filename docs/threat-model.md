# Modelo de amenazas de AresDive para Windows

## Alcance

El cliente Tauri se conecta al cerebro exclusivamente por loopback. El token queda en el proceso Rust y el servidor rechaza encabezados `Origin`. Las tareas comienzan en `dry-run`. `background` y `drive` requieren activación explícita, una ventana observada, identificadores del proceso y ventana, una época de observación y una confirmación separada para cada acción.

El cerebro incluido usa un proveedor determinista para las pruebas. Las observaciones envían nombres y tipos de controles, nunca valores de campos. Los nombres pueden incluir información privada que la propia aplicación exponga. La captura usa `PrintWindow`, solo se inicia a petición, no se envía al cerebro y puede mostrar datos visibles que UIA no identifica como sensibles.

## Autorización de acciones

El policy gate del cerebro clasifica de forma conservadora las acciones de interfaz como R3. La UI muestra la acción, el destino y el riesgo. Rechazo, vencimiento o parada cancelan el comando. El cliente vuelve a comprobar el destino, la tarea, la época y la identidad exacta de la acción aprobada. Consume cada aprobación una sola vez.

`background` admite `type #N` mediante `ValuePattern` y `press #N` mediante `InvokePattern`. Antes de actuar, el ejecutor vuelve a inspeccionar el mapa de controles, exige un `AutomationId` único y verifica ventana, PID, hora de creación del proceso, estado habilitado y campo no protegido. El texto se verifica con lectura posterior. `Invoke` no ofrece una prueba genérica de que la acción haya producido el resultado esperado.

`drive` admite un clic sencillo dentro del área útil de la ventana seleccionada, texto literal JSON de hasta 512 caracteres y teclas de una lista acotada. Verifica el proceso y el foco antes de enviar entradas. Esc dos veces, el botón Detener o una entrada física sobre el proceso objetivo detienen la tarea. La detección de intervención humana depende de los hooks de teclado y ratón de Windows.

`run_program` y comandos que quedan fuera de las capacidades de cada modo se rechazan. No existe un ejecutor para shell, archivos, API, red externa o programas.

## Aislamiento y límites

Observación, captura y cada operación UIA corren en un proceso hijo separado. El hijo se asigna a un Windows Job Object con terminación al cerrarse el Job. Detener la tarea o alcanzar 15 segundos finaliza el proceso, lo que evita que un proveedor UIA bloqueado retenga la sesión de AresDive. La terminación no revierte cambios que la aplicación ya haya aplicado.

La captura rechaza ventanas con protección de visualización, árboles incompletos y controles de contraseña que UIA expone. Estas señales no reconocen todo dato privado visible. El overlay usa `WDA_EXCLUDEFROMCAPTURE` cuando Windows lo permite.

Las pruebas limitan el cerebro a 40 líneas, 60 segundos y 32768 caracteres de salida. Una tercera repetición consecutiva detiene la tarea. El registro JSONL opcional omite el texto de las acciones y el contenido de pantalla. El registro append-only es una protección de aplicación y no impide alteraciones de otros procesos.

## Riesgos y trabajo pendiente

La captura todavía usa `PrintWindow`; no hay redacción visual ni transmisión de imágenes al cerebro. El proveedor no resuelve tareas arbitrarias. La confirmación no determina por sí sola si un efecto es reversible o externo. El control real debe mantenerse opt-in.

La suite de FixtureApp cubre las rutas nativas de UIA, captura, confirmaciones y el cerebro determinista. La validación manual completa desde los controles visibles de Tauri todavía debe completarse en una sesión de escritorio activa. La parada del entorno de automatización de escritorio interrumpió esa validación durante esta ejecución.
