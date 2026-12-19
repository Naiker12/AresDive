# AresDive

AresDive es un proyecto en etapa de diseño para crear un agente de voz y pantalla en Windows. La idea es que el usuario pueda pedir tareas por texto o voz y que el agente observe la pantalla y actúe con controles de seguridad.

## Alcance inicial

- **Windows primero:** Windows 10 (2004+) y Windows 11, con prioridad en Windows 11.
- Android queda para el futuro y no forma parte del desarrollo inicial.
- Cliente Windows previsto con Tauri, Rust, React y TypeScript; cerebro local previsto con Python y FastAPI.
- Entrada por texto y voz, accesibilidad de Windows, captura de pantalla y acciones sujetas a políticas y confirmaciones.
- Privacidad por defecto, parada accesible y modo de simulación antes de ejecutar acciones.

## Primeros pasos previstos

1. Definir el protocolo entre el cliente Windows y el cerebro.
2. Crear el cerebro y un cliente de prueba con un proveedor de modelos simulado.
3. Incorporar políticas de seguridad y confirmaciones.
4. Construir un MVP de Windows y verificarlo con una aplicación de prueba.

La fase 0 incluye una simulación de consola; las funciones de control de Windows y voz siguen siendo objetivos pendientes.

## Documento de referencia

El [documento maestro original](docs/documento-maestro-original.md) recoge la visión y el diseño propuesto. Es un borrador histórico: sus referencias a Android y a desarrollo multiplataforma no forman parte del alcance inicial. La decisión actual es desarrollar Windows primero y dejar Android para una fase futura.

## Fase 0: ejecutar la simulación en Windows

Requisitos: Python 3.12 o superior y acceso a PyPI para instalar dependencias. En PowerShell, desde la raíz del repositorio:

```powershell
py -3 -m venv .venv
.\.venv\Scripts\python -m pip install -e "brain[dev]"
$env:ARESDIVE_TOKEN = "cambia-esto-por-un-token-aleatorio"
.\.venv\Scripts\aresdive-brain
```

En otra ventana de PowerShell, en la misma carpeta y usando el mismo token:

```powershell
$env:ARESDIVE_TOKEN = "cambia-esto-por-un-token-aleatorio"
.\.venv\Scripts\aresdive-client hola
```

El servidor escucha solo en `127.0.0.1:8765`, exige el token por cabecera y usa un proveedor falso determinista. El cliente de consola muestra los comandos simulados y los tiempos disponibles. No captura la pantalla ni controla aplicaciones. El parser valida la gramática de Windows del documento maestro; el cliente solo muestra los comandos y no los ejecuta. El policy gate evalúa cada comando; `run_program` se deniega y no existe sandbox de programas. Las etapas sin medición aparecen como `null`, y los relojes monotónicos de procesos distintos no se comparan.

Para ejecutar las pruebas y regenerar el esquema JSON:

```powershell
.\.venv\Scripts\python -m pytest brain/tests
.\.venv\Scripts\python tools/generate_protocol.py
```

Los modelos Pydantic en `brain/aresdive_brain/protocol.py` son la fuente del esquema generado en `packages/protocol`. El mismo script genera los tipos TypeScript en `packages/protocol/message.ts` a partir del esquema. El cliente de consola usa directamente los tipos Python. Los campos con valores predeterminados en el esquema aparecen como opcionales en TypeScript.

## Fase 1: controles de seguridad de la simulación

Cada comando pasa por un policy gate antes de enviarse al cliente. Como todavía no hay observaciones fiables para conocer el efecto de un clic o validar su relación con la intención, toda acción de interfaz se considera R3 y necesita una confirmación explícita. La consola de Windows pide `s` para aprobar; sin respuesta se cancela. El código del modelo permanece desactivado.

Se aplican límites por tarea (40 pasos, 60 segundos, 32768 caracteres y repeticiones consecutivas), se rechazan conexiones WebSocket con `Origin` y puede configurarse una lista de aplicaciones bloqueadas. Para activar el registro local sin contenido sensible:

```powershell
$env:ARESDIVE_BLOCKED_APPS = "bank.exe,password-manager.exe"
$env:ARESDIVE_AUDIT_PATH = "D:\AresDive\audit.jsonl"
```

Configura estas variables en la ventana del servidor antes de iniciarlo. Los riesgos cubiertos, las limitaciones y el trabajo necesario antes de conectar un ejecutor real están en el [modelo de amenazas](docs/threat-model.md).

## Cliente Windows: vista previa de la fase 2

El cliente Tauri permite iniciar una tarea simulada, ver la actividad, confirmar o cancelar comandos simulados, detener la conexión (botón o Esc dos veces cuando el atajo esté disponible) e inspeccionar localmente el árbol UI Automation de una ventana seleccionada. Requiere Node.js, Rust, las dependencias de Tauri para Windows y el cerebro de las fases anteriores ejecutándose con `ARESDIVE_TOKEN`.

En otra ventana de PowerShell, con el mismo token y desde la raíz:

```powershell
$env:ARESDIVE_TOKEN = "cambia-esto-por-un-token-aleatorio"
cd apps/windows
npm ci
npm run tauri dev
```

El token permanece en el proceso nativo y no se entrega a la interfaz web. La conexión se hace exclusivamente a `127.0.0.1:8765`. El cliente ofrece `dry-run` y un modo `background` experimental que debe activarse explícitamente. La fase 2 todavía no está terminada: faltan captura integrada con el cerebro, más acciones UIA, detección de intervención humana, overlay, bandeja, Drive y validación integral desde Tauri.

Para abrir la aplicación de pruebas local (todavía no conectada al cliente):

```powershell
.\.venv\Scripts\python packages/fixtures/fixture_app.py
```

Para inspeccionar los controles reales de la fixture accesible, abre en PowerShell:

```powershell
powershell -NoProfile -STA -File packages/fixtures/fixture_windows.ps1
```

En AresDive, pulsa **Inspeccionar ventana activa** y selecciona la fixture durante los tres segundos siguientes. La inspección es local y no lee valores de controles; los campos de contraseña se ocultan. Los identificadores mostrados pertenecen solo a esa inspección.

El atajo global de parada detecta dos pulsaciones físicas de Escape en un segundo e ignora eventos inyectados. La interfaz indica si se instaló el hook. La parada cancela la sesión, pero una llamada UIA ya iniciada podría no interrumpirse inmediatamente.

La prueba nativa de la FixtureApp verifica lectura de UIA, escritura en un campo y pulsación del botón, con comprobación del resultado. La escritura y la pulsación están confinadas a la prueba; el cliente y el cerebro todavía no disponen de un ejecutor real conectado al policy gate.

La prueba de integración experimental ejecuta una petición de texto con un cerebro de prueba local, revisa las confirmaciones de la política y actúa solo sobre la FixtureApp recién creada. También hace una captura de esa ventana dentro del proceso de pruebas. El arnés declara la capacidad `background` y realiza las acciones UIA de prueba tras recibir comandos de una tarea vinculada a su fixture; **no representa ejecución real del cliente Tauri**, que permanece en simulación. Para reproducirla desde la raíz, después de instalar las dependencias del README:

```powershell
$env:ARES_FIXTURE_POWERSHELL = (Get-Command pwsh).Source
$env:ARES_FIXTURE_SCRIPT = (Resolve-Path packages/fixtures/fixture_windows.ps1).Path
$env:ARES_FIXTURE_PYTHON = (Resolve-Path .venv/Scripts/python.exe).Path
$env:ARES_FIXTURE_BRAIN = (Resolve-Path brain/tests/fixture_brain.py).Path
cargo test --locked --manifest-path apps/windows/src-tauri/Cargo.toml -- --include-ignored
```

La prueba requiere una sesión de escritorio Windows y acceso a loopback. La captura de producción y la conexión segura de acciones reales siguen pendientes.

El cliente de simulación también comprueba que cada acción de interfaz recibida coincida con una confirmación local vigente y con la tarea y destino aprobados. Esta verificación complementa el policy gate del cerebro; no habilita captura automática ni ejecución real.

El cliente incluye una vista previa local de captura bajo demanda. Comprueba la protección de captura antes de capturar y verifica el proceso y el árbol UIA antes y después; cancela si detecta campos de contraseña o el árbol está incompleto. Usa `PrintWindow` como implementación inicial y no envía la imagen al cerebro. La detección de campos sensibles depende de lo que exponga cada aplicación; una captura puede contener otros datos privados visibles. No sustituye todavía la captura prevista con Windows.Graphics.Capture ni un mecanismo completo de redacción.

Existe un ejecutor UIA experimental interno para escribir en un control por `AutomationId` y activar un control mediante `Invoke`. La prueba de la FixtureApp lo usa después de las confirmaciones del cerebro de prueba y comprueba rechazos por proceso incorrecto, contraseña y cancelación. El cliente Tauri puede usarlo en modo experimental; todavía falta verificar el flujo completo desde su interfaz y resolver la parada durante llamadas UIA.

El recorrido UIA del prototipo falla si un proveedor devuelve un error durante la inspección; no confunde ese error con el final de una rama. El ejecutor experimental verifica además la ventana, el PID y la fecha de creación del proceso antes de actuar. Estas comprobaciones forman parte del modo real experimental de Tauri.

El protocolo admite observaciones tipadas de controles (sin valores de campos) y las entrega al proveedor como datos de contexto. La prueba con FixtureApp envía una observación real al cerebro de prueba. El cliente Tauri puede incluir una observación de ventana en una tarea simulada tras una selección explícita. El modo experimental permite `type #N` y `press #N` tras una confirmación para cada acción.

## Barra de comandos y tema de UI

El cliente Windows precarga una segunda ventana transparente para la barra de comandos. Pulsa **Ctrl+Shift+Espacio** o el botón **Abrir comandos** para mostrarla; **Esc** la cierra. Las tareas recientes se guardan en el almacenamiento local de la interfaz. Al enviar una tarea, vuelve a la ventana principal y conserva el modo `dry-run`; el atajo es solo una vista previa y no activa el control de aplicaciones.

La UI usa Tailwind CSS v4, componentes locales compatibles con el patrón shadcn, Motion y tokens compartidos de color y movimiento. El tema sigue claro/oscuro del sistema, ofrece `data-theme="light|dark"`, `data-transparency="off"` y colores de alto contraste. Storybook muestra los componentes de la barra; desde `apps/windows` se inicia con `npm run storybook`.

Los SVG recibidos están en `apps/windows/src/assets/brand`: el wordmark adapta el color del texto a claro/oscuro, el icono cuadrado alimenta los iconos de Tauri para Windows y `src-tauri/icon-manifest.json` usa el foreground dedicado al generar los iconos Android. Los iconos de reposo/trabajo aparecen en Actividad y el overlay usa los estados de escucha, trabajo y pausa. Storybook incluye la muestra de los cuatro estados; la app Android sigue siendo trabajo futuro.

La casilla de observación de la ventana principal envía al cerebro local los nombres y tipos de los controles identificables de la ventana seleccionada. No incluye valores de campos ni controles protegidos, pero los nombres pueden contener información privada. La tarea permanece en modo de simulación.


### Control real experimental

La casilla «Permitir control real experimental» solicita seleccionar una ventana y exige que la parada global esté disponible. El cerebro clasifica las acciones de interfaz como R3 y el cliente solicita aprobación individual, comprueba la tarea, el destino, la observación y el control, y admite únicamente `type #N` y `press #N` mediante UIA. La verificación del texto se hace por lectura posterior; la pulsación no tiene una verificación genérica de resultado. Los demás comandos de control se rechazan. El proveedor incluido sigue siendo simulado, por lo que no resuelve tareas arbitrarias.

El botón Detener y Esc dos veces cancelan la tarea, pero una llamada UIA ya iniciada puede bloquearse o completar su efecto antes de volver; no hay todavía aislamiento ni cancelación forzada. La detección humana, el overlay, la bandeja y el modo Drive siguen pendientes. La prueba automatizada usa el arnés de FixtureApp; todavía no se ha validado el flujo completo desde la ventana Tauri. No se considera cerrada la fase 2.
