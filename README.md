# AresDive

AresDive es un asistente de voz para Windows. Combina una barra flotante, transcripción de voz, un proveedor de IA y acciones sobre una ventana elegida. La aplicación conserva las confirmaciones para las acciones reales y dispone de una parada de emergencia.

> El proyecto está en desarrollo. Las capacidades y límites que se describen aquí corresponden al código actual. Comprueba las políticas del proveedor antes de enviarle información.

![Barra flotante real de AresDive en Windows](docs/images/barra-flotante.png)

*Captura real de la barra flotante actual con el logo animado de AresDive, campo de órdenes, micrófono y acceso a Configuración.*

![Captura real del panel de configuración de AresDive](docs/images/configuracion-panel.png)

*Captura real del panel de Configuración actual (modo automático único, sin selector de modos).*

## Cómo funciona

```mermaid
flowchart LR
    U[Usuario] -->|voz| B[Barra de AresDive]
    B -->|audio en memoria| V[Reconocimiento de voz]
    V -->|texto| C[Cliente Windows · Tauri y Rust]
    C -->|WebSocket local autenticado| S[Brain · FastAPI]
    S -->|petición| P[Proveedor de IA]
    P -->|comandos| S
    S -->|estado y confirmaciones| C
    C -->|acciones aprobadas| W[Ventana seleccionada]
    C -->|respuesta opcional| T[Voz de Windows]
    C --> B
```

La transcripción puede usar Whisper local instalado por el usuario, OpenAI, Groq o un servidor compatible. Los motores remotos reciben el audio. El proveedor de tareas recibe la transcripción y, en los modos con observación, nombres y tipos de controles de la ventana elegida.

## Funciones disponibles

| Área | Funciones |
| --- | --- |
| Barra de voz | Ventana compacta, activación por micrófono o atajo, onda de audio, estados, actividad y confirmaciones. La transcripción parcial consulta fragmentos acumulados y la final inicia la tarea. |
| Modelos | Selector de proveedores y consulta de catálogos cuando el servicio los ofrece. Permite introducir un identificador manual, configurar una URL, guardar la clave en Windows y probar la conexión. |
| Voz y audio | Selección de micrófono, supresión de ruido, sensibilidad, fin por silencio, modo **Sesión continua** (manos libres, opcional y apagado por defecto), transcripción parcial, idioma, voz de Windows, dispositivo de salida, velocidad y volumen. |
| Atajos | Combinaciones configurables para hablar, mostrar la barra, abrir ajustes, confirmar y cambiar temporalmente de modo. Doble Esc detiene la tarea. |
| Privacidad | Captura local a petición, bloqueo ante campos de contraseña detectados o inspección incompleta, exclusiones por ejecutable y retención del historial. La vista previa puede ocultar rostros y texto detectados por Windows. |
| General | Tema, transparencia, acento y cursor guía en vivo, tamaño y posición de la barra (**arriba por defecto**, configurable abajo), burbuja al ocultar, inicio con Windows, inicio en bandeja y notificaciones de tarea. |
| Rendimiento | CPU y memoria del sistema y del proceso principal, GPU, NPU cuando Windows expone datos y tiempos de tarea y transcripción disponibles. Se puede cambiar la prioridad del proceso principal. |

Las consultas parciales de voz remota envían audio varias veces y pueden consumir cuota. Las máscaras visuales son aproximadas, pueden omitir contenido y se aplican a la vista previa y a las capturas enviadas al modelo cuando las activas. No modifican la ventana capturada ni eliminan datos de los nombres de controles enviados al proveedor. La captura se cancela si falla el análisis visual solicitado. La detección de rostros aún no se ha validado con un conjunto representativo de imágenes.

## Modos de trabajo

```mermaid
stateDiagram-v2
    [*] --> Actuar
    Actuar --> Observar: Dictar o escribir petición
    Observar --> Planificar: Captura opcional + UI Automation
    Planificar --> Confirmacion: Acción que modifica o sensible
    Confirmacion --> Ejecutar: Aprobar acción
    Confirmacion --> Detener: Rechazar o vencer
    Planificar --> Ejecutar: Acción de lectura o reversible
    Ejecutar --> [*]
```

- **Dictar** transcribe y escribe donde estaba el cursor o ejecuta órdenes locales rápidas sin IA ni coste.
- **Actuar** (modo por defecto) prueba primero UI Automation y, si hace falta, usa teclado y ratón. Las acciones de lectura y reversibles se ejecutan automáticamente; las que modifican contenido o son sensibles (enviar, borrar, pagar) piden confirmación.
- **En vivo** usa `/live` con Gemini Live u OpenAI Realtime. Si el modelo elegido es de texto, el cliente usa `gemini-live-1` o `gpt-realtime` respectivamente. Activa el envío de capturas en Privacidad y acepta compartir la ventana al comenzar la sesión. Se envía la petición escrita o transcrita y hasta una captura por segundo cuando cambia la imagen. El micrófono continuo y las respuestas de voz se activan con un permiso adicional para esa sesión. El uso de audio e imágenes puede aumentar el coste. Pulsa Detener o doble Esc para finalizar.

En Windows, `open_app` admite Bloc de notas, Calculadora, Explorador de archivos y navegador. Al identificar la nueva ventana, AresDive transfiere la tarea, descarta las acciones pendientes del destino anterior y vuelve a observar la interfaz. Si no puede identificar el destino con seguridad, detiene la transferencia. Este mecanismo es común a los proveedores de texto. `open_url` abre direcciones HTTP o HTTPS sin credenciales.

«Abre el Bloc de notas, escribe hola y guárdalo» también funciona localmente. Se crea un archivo nuevo en `Documentos\AresDive\Nota-<id>.txt` y se comprueba su contenido después de guardar.

### Gestos opcionales

En Ajustes → Privacidad, elige la cámara y pulsa Activar. Los cuadros de la cámara se procesan en el equipo con MediaPipe. Cierra la vista previa para apagar la cámara. Ajusta la zona útil y el umbral de pellizco con la cámara apagada.

- Muestra la palma un segundo y apunta con el índice para mover el cursor.
- Pellizca con el índice para hacer clic, dos veces para doble clic o mantén el pellizco para arrastrar. Usa el dedo medio para el clic derecho.
- Mueve dos dedos en vertical para desplazarte. Mantén la V quieta un segundo para activar la escucha.
- Cierra el puño medio segundo para detener el control. Si retiras la mano dos segundos se suelta el botón. El puntero por gestos se pausa durante las tareas. Las acciones sensibles requieren teclado o ratón físico.

El control real requiere seleccionar una ventana y disponer de la parada global (doble Esc). La entrada física puede detener la automatización. Una acción que ya produjo un efecto no se puede deshacer automáticamente. Si activas el envío de capturas en Configuración, el modelo puede recibir una captura de la ventana objetivo (respetando el bloqueo de campos de contraseña y las máscaras opcionales); la captura se conserva entre turnos cuando la pantalla no cambia. Consulta [el modelo de amenazas](docs/threat-model.md) para conocer las restricciones.

Para crear un diseño puedes pedir «Diseña una landing». El agente puede crear archivos `.html`, `.md`, `.txt` y `.svg` en **Documentos/AresDive**, sin sobrescribir. Crear y abrir requieren confirmaciones independientes; HTML y SVG se abren mediante una vista protegida sin scripts. Consulta el [informe de refuerzo y validación](docs/refuerzo-2026-12-23.md).

## Requisitos

- Windows 10 o Windows 11 con WebView2 y las dependencias de compilación de Tauri.
- Node.js y npm para el cliente.
- Rust y la toolchain de Windows para compilar Tauri.
- Python 3.12 o posterior para el brain y sus dependencias.
- Una clave y un modelo disponibles en el proveedor elegido, o un servidor local compatible.

## Ejecutar en desarrollo

Desde la raíz, crea el entorno de Python e inicia el brain. Usa un token local propio y mantenlo privado.

```powershell
py -3 -m venv .venv
.\.venv\Scripts\python -m pip install -e "brain[dev]"
$env:ARESDIVE_TOKEN = "SUSTITUYE_POR_UN_TOKEN_LOCAL_PROPIO"
.\.venv\Scripts\aresdive-brain
```

En otra consola usa el mismo token y arranca el cliente.

```powershell
$env:ARESDIVE_TOKEN = "SUSTITUYE_POR_EL_MISMO_TOKEN"
Set-Location apps/windows
npm ci
npm run tauri dev
```

El brain escucha en `127.0.0.1:8765`. En **Configuración → Modelos**, selecciona el proveedor, introduce y guarda su clave y elige un modelo. El catálogo se consulta al introducir la clave cuando el proveedor ofrece una API de listado. Los ocho proveedores disponibles son OpenAI, Anthropic, Google Gemini, OpenRouter, Groq, Ollama, LM Studio y API compatible personalizada. La API personalizada requiere una URL. Whisper local sigue disponible para transcripción. **Probar conexión** puede consumir cuota.

En **Voz y audio**, configura por separado el motor de reconocimiento y sus credenciales. El motor de voz y el modelo de tareas pueden ser distintos. Las claves se guardan en el Administrador de credenciales de Windows.

### Bandeja y funcionamiento en segundo plano

Al ocultar la barra, AresDive sigue ejecutándose y muestra una burbuja flotante. Un clic en ella restaura la barra; la X visible al pasar el cursor cierra la aplicación. En **Configuración → General → Apariencia de la barra** puedes elegir dejar solo el icono de bandeja. Por defecto, un clic izquierdo en ese icono alterna la barra y la burbuja; el menú contextual permite abrir el panel, iniciar una tarea, abrir Configuración o salir. Si hay una tarea activa, Salir pide confirmación antes de detenerla.

En **Configuración → General** puedes elegir la posición superior o inferior de la barra y la burbuja, qué hace el clic izquierdo, iniciar directamente en la bandeja y, por separado, iniciar AresDive con Windows. Configuración se abre junto a la barra como un panel vertical independiente y ofrece un botón para alternar entre tamaño amplio y compacto. Permanecer en la bandeja es independiente del modo de ejecución **Actuar**, que determina cómo actúa el agente durante una tarea.

### Whisper local y Ollama

En **Voz y audio → Reconocimiento de voz** selecciona **Whisper local** y uno de los modelos disponibles. El botón **Instalar** crea un entorno aislado y descarga el motor y el modelo. Requiere Python de 64 bits, el lanzador `py`, acceso a PyPI y Hugging Face y espacio libre. La transcripción local usa CPU. Seleccionar el motor no descarga el modelo.

Para Ollama, instala y ejecuta el servicio por separado. En **Modelos**, selecciona Ollama y usa **Instalar modelo** cuando quieras solicitar la descarga. El listado muestra los modelos instalados. Otros servidores locales se administran con sus propias herramientas.

## Arquitectura del repositorio

```text
apps/windows/             Cliente Tauri, interfaz React y backend Rust
  src/                    Barra, configuración, voz y rendimiento
  src-tauri/src/          Ventanas, proveedores, captura y acciones Windows
brain/aresdive_brain/     Protocolo, políticas, proveedor y servicio FastAPI
brain/tests/              Pruebas del brain
packages/protocol/        Esquema y tipos compartidos
packages/fixtures/        Aplicaciones de prueba
 docs/                    Diseño y modelo de amenazas
```

Las operaciones de observación y UI Automation se ejecutan en un trabajador limitado por tiempo. El cliente valida el destino y las confirmaciones antes de ejecutar acciones. Las respuestas del proveedor y los textos de la ventana se consideran datos no confiables.

## Landing web

El sitio de presentación vive en `apps/landing/` y es estático: no necesita servidor ni backend.

- **Stack:** React 19, Vite 6, TypeScript, Tailwind CSS v4 y motion.
- **Secciones:** Hero interactivo, proveedores compatibles (28 reales extraídos de packages/protocol/providers.json), captura real del panel de configuración, cómo funciona, estados del agente, casos de uso, historias, comparativa, código abierto, FAQ e instalación.
- **Plataformas:** Windows 10/11 está disponible hoy. macOS, Linux y Android figuran como próximamente en el selector de descarga y no tienen instalador publicado.
- **Descarga:** el botón del instalador está deshabilitado hasta publicar una release. Para activarlo, pega la URL directa del .exe o .msi en WINDOWS_DOWNLOAD_URL, dentro de `apps/landing/src/data/landing-content.ts`.
- **Diseño:** Liquid Glass con refracción SVG y respaldo para prefers-reduced-transparency, logos oficiales de [SVGL](https://svgl.app/), fondos pintados y animaciones que respetan prefers-reduced-motion.

```powershell
Set-Location apps/landing
npm ci
npm run dev      # http://127.0.0.1:5173
npm run build    # genera dist/ listo para Cloudflare Pages, Vercel, Netlify o GitHub Pages
```

Para publicarla en un hosting estático usa `apps/landing` como directorio raíz,
`npm run build` como comando y dist como salida.
## Comprobaciones

Desde la raíz del repositorio:

```powershell
.\.venv\Scripts\python -m pytest brain/tests -q
Set-Location apps/windows
npm run build
npm test
cargo test --offline --manifest-path src-tauri/Cargo.toml desktop_ -- --nocapture
```

Las pruebas de escritorio que utilizan ventanas de prueba requieren una sesión Windows interactiva. Algunos tests están marcados como omitidos cuando necesitan hardware, voces, servicios o fixtures adicionales. Una compilación o una prueba simulada no sustituye la comprobación completa con credenciales, micrófono y proveedor reales.

Para ejecutar las tres pruebas de integración desde la raíz, deja libre el puntero unos segundos. Se abrirá una ventana temporal y se restaurará la posición del cursor al terminar. El servidor de prueba usa un proveedor simulado.

~~~powershell
$env:ARES_FIXTURE_POWERSHELL = (Get-Command pwsh.exe).Source
$env:ARES_FIXTURE_SCRIPT = (Resolve-Path packages/fixtures/fixture_windows.ps1).Path
$env:ARES_FIXTURE_PYTHON = (Resolve-Path .venv/Scripts/python.exe).Path
$env:ARES_FIXTURE_BRAIN = (Resolve-Path brain/tests/fixture_brain.py).Path
# Opcional. Abre el Bloc de notas real y crea una nota con el texto «hola».
$env:ARES_TEST_NOTEPAD = "1"
cargo test --offline --manifest-path apps/windows/src-tauri/Cargo.toml fixture -- --ignored --test-threads=1
~~~

## Limitaciones actuales

- No se ha verificado el flujo completo de voz y acciones con todos los proveedores y dispositivos.
- Las notificaciones dependen de que Windows las permita. No incluyen el contenido de la petición.
- La detección de NPU y sus métricas dependen del hardware y del controlador.
- Las métricas del proceso principal no incluyen los motores externos ni todos los procesos hijos.
- La redacción visual puede fallar en reconocer información. Algunas capacidades de las imágenes de diseño, como el límite de CPU, la aceleración seleccionable y la detección exhaustiva de datos personales, siguen pendientes.
- Las imágenes de referencia son objetivos de diseño. Sus datos, modelos y cifras no son indicadores reales de la aplicación.

Para el contexto histórico consulta el [documento maestro](docs/archivo/documento-maestro-original.md).

## Licencia

El código de AresDive se publica bajo la [Licencia MIT](LICENSE).

Avisos de terceros conservados en el repositorio:
- Partes adaptadas de Freefall: [Licencia MIT de Freefall](docs/Freefall-LICENSE.txt).
- Módulo WASM de MediaPipe (`@mediapipe/tasks-vision`): licencia Apache-2.0 (`LICENSE` y `NOTICE` en [apps/windows/public/mediapipe/](apps/windows/public/mediapipe/SOURCES.md)).
