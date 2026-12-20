import type { AgentVisualState } from "@/components/agent-mark";

export type PlatformId = "windows" | "macos" | "linux" | "android";

export interface PlatformInfo {
  id: PlatformId;
  name: string;
  shortName: string;
  status: "available" | "coming-soon";
  badge: string;
  requirements: string;
  summary: string;
  plannedItems: string[];
  note: string;
}

export const PLATFORMS: PlatformInfo[] = [
  {
    id: "windows",
    name: "Windows",
    shortName: "Windows",
    status: "available",
    badge: "Disponible hoy",
    requirements: "Windows 10 / 11 · WebView2 · Python 3.12+",
    summary:
      "Cliente principal actual en desarrollo activo con barra flotante, UI Automation, Whisper local y credenciales en Windows.",
    plannedItems: [
      "Cliente Tauri + React + backend Rust",
      "Brain local FastAPI en 127.0.0.1:8765",
      "Confirmaciones por acción y doble Esc global",
    ],
    note: "Ejecuta el Brain y el cliente en dos consolas usando tu propio token local.",
  },
  {
    id: "macos",
    name: "macOS",
    shortName: "macOS",
    status: "coming-soon",
    badge: "Próximamente",
    requirements: "Previsto para macOS 14+ (Apple Silicon / Intel)",
    summary:
      "Versión futura planificada sobre la misma arquitectura Tauri + Brain local, integrada con los permisos de accesibilidad de macOS.",
    plannedItems: [
      "Integración con Accessibility API de macOS",
      "Barra flotante compacta y atajos globales nativos",
      "Claves protegidas en el Llavero de macOS",
      "Compatibilidad con los mismos proveedores y Ollama",
    ],
    note: "Aún no existe instalador .dmg ni compilación publicada para macOS. Sigue el avance en GitHub.",
  },
  {
    id: "linux",
    name: "Linux",
    shortName: "Linux",
    status: "coming-soon",
    badge: "Próximamente",
    requirements: "Previsto para distribuciones modernas (X11 / Wayland)",
    summary:
      "Versión futura pensada para escritorios Linux reutilizando el cliente Tauri y el brain Python sin acoplamiento a un solo proveedor.",
    plannedItems: [
      "Soporte progresivo de accesibilidad (AT-SPI)",
      "Integración con llavero del sistema (Secret Service)",
      "Atajos globales adaptados al entorno gráfico",
      "Mismos modos: Ensayo, Segundo plano y entrada directa",
    ],
    note: "En planificación. Actualmente no hay paquete AppImage, .deb ni binario Linux publicado.",
  },
  {
    id: "android",
    name: "Android",
    shortName: "Android",
    status: "coming-soon",
    badge: "Próximamente",
    requirements: "Diseñado para Android 11+ (API 30+)",
    summary:
      "Contemplado desde el Documento Maestro como cliente móvil complementario con voz push-to-talk y el mismo modelo de políticas seguras.",
    plannedItems: [
      "Diseño de icono adaptativo ya incluido en el repo",
      "Entrada por voz push-to-talk y confirmaciones claras",
      "Vinculación explícita a app/pantalla antes de actuar",
      "Conexión con el mismo protocolo del Brain",
    ],
    note: "Aún en etapa de diseño. No hay APK publicado todavía; puedes consultar la visión en docs/documento-maestro-original.md.",
  },
];

export const REPO_URL = "https://github.com/Naiker12/AresDive";
export const WINDOWS_RELEASES_URL = `${REPO_URL}/releases`;
/**
 * Cuando publiques el instalador (.exe / .msi) en GitHub Releases o tu servidor,
 * pega aquí la URL directa para activar automáticamente el botón de descarga.
 */
export const WINDOWS_DOWNLOAD_URL = "";

export const NAV_LINKS = [
  { label: "Cómo funciona", href: "#how" },
  { label: "Casos de uso", href: "#use-cases" },
  { label: "Para quién", href: "#accessibility" },
  { label: "Comparar", href: "#compare" },
  { label: "FAQ", href: "#faq" },
  { label: "Instalar", href: "#install" },
] as const;

export interface ProviderEntry {
  name: string;
  category: "cloud" | "local" | "voice";
  capabilities: ("Texto" | "Voz" | "TTS" | "Local")[];
}

export const ALL_PROVIDERS: ProviderEntry[] = [
  { name: "OpenAI", category: "cloud", capabilities: ["Texto", "Voz", "TTS"] },
  { name: "Anthropic", category: "cloud", capabilities: ["Texto"] },
  { name: "Google Gemini", category: "cloud", capabilities: ["Texto"] },
  { name: "OpenRouter", category: "cloud", capabilities: ["Texto"] },
  { name: "Azure OpenAI", category: "cloud", capabilities: ["Texto"] },
  { name: "Amazon Bedrock", category: "cloud", capabilities: ["Texto"] },
  { name: "Google Vertex AI", category: "cloud", capabilities: ["Texto"] },
  { name: "DeepSeek", category: "cloud", capabilities: ["Texto"] },
  { name: "Mistral", category: "cloud", capabilities: ["Texto"] },
  { name: "Cohere", category: "cloud", capabilities: ["Texto"] },
  { name: "Groq", category: "cloud", capabilities: ["Texto", "Voz"] },
  { name: "Together AI", category: "cloud", capabilities: ["Texto"] },
  { name: "Fireworks AI", category: "cloud", capabilities: ["Texto"] },
  { name: "Perplexity", category: "cloud", capabilities: ["Texto"] },
  { name: "xAI", category: "cloud", capabilities: ["Texto"] },
  { name: "Cerebras", category: "cloud", capabilities: ["Texto"] },
  { name: "SambaNova", category: "cloud", capabilities: ["Texto"] },
  { name: "Hugging Face", category: "cloud", capabilities: ["Texto"] },
  { name: "Replicate", category: "cloud", capabilities: ["Texto"] },
  { name: "NVIDIA NIM", category: "cloud", capabilities: ["Texto"] },
  { name: "Cloudflare Workers AI", category: "cloud", capabilities: ["Texto"] },
  { name: "Ollama", category: "local", capabilities: ["Texto", "Local"] },
  { name: "LM Studio", category: "local", capabilities: ["Texto", "Local"] },
  { name: "vLLM", category: "local", capabilities: ["Texto", "Local"] },
  { name: "llama.cpp", category: "local", capabilities: ["Texto", "Local"] },
  { name: "Whisper local", category: "local", capabilities: ["Voz", "Local"] },
  { name: "ElevenLabs", category: "voice", capabilities: ["Voz", "TTS"] },
  { name: "API compatible personalizada", category: "cloud", capabilities: ["Texto", "Voz"] },
];

export const PROVIDERS = [
  { name: "OpenAI", tag: "LLM y Voz" },
  { name: "Anthropic", tag: "Claude" },
  { name: "Gemini", tag: "Google" },
  { name: "Groq", tag: "Voz rápida" },
  { name: "OpenRouter", tag: "Multi-modelo" },
  { name: "Ollama", tag: "Local" },
  { name: "Whisper local", tag: "Offline CPU" },
] as const;

export interface HeroDemoScenario {
  id: string;
  label: string;
  prompt: string;
  windowTitle: string;
  address: string;
  mode: "Ensayo" | "Segundo plano" | "Teclado y ratón";
  steps: { text: string; time: string; done?: boolean }[];
}

export const HERO_SCENARIOS: HeroDemoScenario[] = [
  {
    id: "correo",
    label: "Responder correo",
    prompt: "Redacta una respuesta amable confirmando la reunión del martes",
    windowTitle: "Correo — Bandeja de entrada",
    address: "correo.ejemplo/recibidos/reunion-martes",
    mode: "Segundo plano",
    steps: [
      { text: "Voz transcrita localmente", time: "0.4 s", done: true },
      { text: "Ventana vinculada: Correo", time: "0.6 s", done: true },
      { text: "Propuesta lista para confirmar", time: "1.2 s" },
    ],
  },
  {
    id: "notas",
    label: "Abrir Bloc de notas",
    prompt: "Abre el bloc de notas y pega el resumen de tareas de hoy",
    windowTitle: "Bloc de notas — notas-hoy.txt",
    address: "Windows · UI Automation",
    mode: "Segundo plano",
    steps: [
      { text: "Control destino verificado", time: "0.3 s", done: true },
      { text: "Texto preparado sin tocar tu ratón", time: "0.8 s", done: true },
      { text: "Esperando aprobación del usuario", time: "1.0 s" },
    ],
  },
  {
    id: "ensayo",
    label: "Simular en modo ensayo",
    prompt: "Explícame los pasos para organizar mi carpeta de Descargas",
    windowTitle: "AresDive — Vista de Ensayo",
    address: "Ensayo local · sin controlar ventanas",
    mode: "Ensayo",
    steps: [
      { text: "Intención interpretada", time: "0.5 s", done: true },
      { text: "Plan de 3 pasos generado", time: "1.1 s", done: true },
      { text: "Cero acciones reales ejecutadas", time: "1.1 s", done: true },
    ],
  },
];

export interface HowStep {
  id: string;
  title: string;
  short: string;
  detail: string;
  halo: string;
  bullets: string[];
  badge: string;
  state: AgentVisualState;
  previewRows: { label: string; meta: string; pill: string }[];
}

export const HOW_STEPS: HowStep[] = [
  {
    id: "habla",
    title: "Habla",
    short: "Pulsa tu atajo y dicta la tarea en lenguaje natural.",
    detail:
      "Activa la barra compacta con micrófono o atajo configurable. Usa Whisper local en tu PC o motores remotos como OpenAI y Groq.",
    halo: "rgba(200, 16, 46, 0.14)",
    bullets: [
      "Onda de audio en tiempo real y transcripción parcial",
      "Atajos configurables y fin automático por silencio",
      "Voz y modelo de tareas independientes",
    ],
    badge: "Voz y texto",
    state: "listening",
    previewRows: [
      { label: "Whisper local", meta: "CPU · sin enviar audio", pill: "Local" },
      { label: "OpenAI / Groq", meta: "Remoto · configurable", pill: "Opcional" },
    ],
  },
  {
    id: "observa",
    title: "Observa",
    short: "Inspecciona la estructura de la ventana elegida antes de actuar.",
    detail:
      "En modos con observación, AresDive lee nombres y tipos de controles de UI Automation. Las capturas locales bloquean contraseñas y pueden ocultar texto o rostros.",
    halo: "rgba(31, 92, 168, 0.14)",
    bullets: [
      "Vinculación explícita a la ventana que eliges",
      "Exclusiones por ejecutable y bloqueo ante campos clave",
      "Vista previa local con máscaras opcionales",
    ],
    badge: "UI Automation",
    state: "interpreting",
    previewRows: [
      { label: "Ventana objetivo", meta: "Árbol de accesibilidad", pill: "Validada" },
      { label: "Campo contraseña", meta: "Protección activa", pill: "Bloqueado" },
    ],
  },
  {
    id: "actua",
    title: "Actúa",
    short: "Propone comandos claros y ejecuta paso a paso lo aprobado.",
    detail:
      "Elige entre Ensayo (solo respuesta), Segundo plano (UI Automation sin robar el foco) o Teclado y ratón sobre la ventana vinculada.",
    halo: "rgba(200, 16, 46, 0.16)",
    bullets: [
      "Tres modos claros: Ensayo, Segundo plano, Teclado y ratón",
      "Protocolo WebSocket local autenticado entre Tauri y Brain",
      "Métricas en vivo de CPU, GPU, NPU y tiempos",
    ],
    badge: "Ejecución controlada",
    state: "working",
    previewRows: [
      { label: "Acción #1", meta: "Enfocar campo Buscar", pill: "Lista" },
      { label: "Acción #2", meta: "Escribir consulta", pill: "Pendiente" },
    ],
  },
  {
    id: "mandas",
    title: "Tú mandas",
    short: "Confirma cada acción real y detén todo con doble Esc.",
    detail:
      "El modelo propone y el código decide. Nada se ejecuta sin validación del cliente, confirmación vigente y parada de emergencia global.",
    halo: "rgba(217, 155, 0, 0.18)",
    bullets: [
      "Confirmación por acción antes de ejecutar efectos reales",
      "Parada de emergencia con doble Esc en cualquier momento",
      "Tocar el ratón o teclado detiene la automatización",
    ],
    badge: "Seguridad",
    state: "confirming",
    previewRows: [
      { label: "Confirmación", meta: "Vence automáticamente", pill: "Aprobar" },
      { label: "Parada global", meta: "Esc × 2", pill: "Siempre" },
    ],
  },
];

export interface CompanionStateItem {
  id: AgentVisualState;
  label: string;
  desc: string;
  note: string;
  tone: string;
}

export const COMPANION_STATES: CompanionStateItem[] = [
  {
    id: "idle",
    label: "En reposo",
    desc: "Listo en la bandeja o barra flotante",
    note: "Espera tu atajo sin consumir recursos de red ni capturar nada.",
    tone: "#5d6270",
  },
  {
    id: "listening",
    label: "Escuchando",
    desc: "Los anillos siguen tu micrófono",
    note: "Transcribe localmente con Whisper o con el motor de voz que elijas.",
    tone: "#c8102e",
  },
  {
    id: "interpreting",
    label: "Interpretando",
    desc: "Prepara el plan y revisa controles",
    note: "Consulta el proveedor seleccionado usando el token local autenticado.",
    tone: "#c8102e",
  },
  {
    id: "working",
    label: "Trabajando",
    desc: "Ejecuta los pasos aprobados",
    note: "Opera solo sobre la ventana seleccionada respetando las exclusiones.",
    tone: "#c8102e",
  },
  {
    id: "confirming",
    label: "Confirmación",
    desc: "Esperando tu visto bueno",
    note: "Muestra exactamente qué acción real se ejecutará antes de proceder.",
    tone: "#c98b00",
  },
  {
    id: "paused",
    label: "En pausa",
    desc: "Ámbar y quieto. Tú tienes el control",
    note: "Si mueves el ratón, escribes o pulsas Esc × 2, AresDive se detiene.",
    tone: "#c98b00",
  },
  {
    id: "error",
    label: "Error",
    desc: "Avisa y bloquea la acción insegura",
    note: "Si falla el análisis visual solicitado o una clave, la tarea se cancela.",
    tone: "#c8102e",
  },
  {
    id: "done",
    label: "Listo",
    desc: "Tarea completada con resumen",
    note: "Respuesta opcional por voz de Windows y tiempos visibles en Rendimiento.",
    tone: "#1b9a5c",
  },
];

export interface UseCaseItem {
  id: string;
  title: string;
  desc: string;
  prompt: string;
  appName: string;
  mode: "Ensayo" | "Segundo plano" | "Teclado y ratón";
  steps: string[];
  resultTitle: string;
  resultBody: string;
}

export const USE_CASES: UseCaseItem[] = [
  {
    id: "correo",
    title: "Responder un correo",
    desc: "Dicta la idea y deja listo el borrador para revisar y confirmar antes de enviar.",
    prompt: "Responde a Laura diciendo que el informe estará listo mañana por la tarde",
    appName: "Cliente de correo",
    mode: "Segundo plano",
    steps: ["Leer estructura de la ventana", "Preparar texto en el compositor", "Esperar tu confirmación"],
    resultTitle: "Borrador listo para revisar",
    resultBody: "Hola Laura, te confirmo que el informe estará listo mañana por la tarde. Un saludo.",
  },
  {
    id: "video",
    title: "Buscar un video o clase",
    desc: "Encuentra contenido técnico o tutoriales y navega hasta el resultado sin perder ritmo.",
    prompt: "Busca una guía actualizada de UI Automation en Windows",
    appName: "Navegador",
    mode: "Segundo plano",
    steps: ["Enfocar barra de búsqueda", "Escribir consulta solicitada", "Mostrar resultados en pantalla"],
    resultTitle: "3 resultados encontrados",
    resultBody: "Documentación oficial de UI Automation, tutorial paso a paso y ejemplos en Rust.",
  },
  {
    id: "ensayo",
    title: "Pensar en modo ensayo",
    desc: "Consulta pasos, resúmenes o comandos sin permitir ninguna acción sobre tus ventanas.",
    prompt: "Dame un checklist para preparar el lanzamiento de mi proyecto",
    appName: "AresDive · Ensayo",
    mode: "Ensayo",
    steps: ["Procesar solicitud en el Brain", "Generar lista estructurada", "Sin acciones en Windows"],
    resultTitle: "Checklist en modo seguro",
    resultBody: "1. Verificar compilación. 2. Probar instalador. 3. Revisar threat-model.md.",
  },
  {
    id: "archivos",
    title: "Organizar ventanas y notas",
    desc: "Vuelca pendientes o resúmenes en la aplicación abierta mientras sigues trabajando.",
    prompt: "Pega la lista de compras de esta semana en mi nota abierta",
    appName: "Bloc de notas",
    mode: "Segundo plano",
    steps: ["Validar proceso permitido", "Confirmar inserción de texto", "Finalizar con aviso breve"],
    resultTitle: "Nota actualizada",
    resultBody: "Se agregaron 5 elementos pendientes tras tu confirmación explícita.",
  },
  {
    id: "atajos",
    title: "Aprender controles por voz",
    desc: "Pregunta qué controles expone la ventana activa para entender cómo automatizarla mejor.",
    prompt: "¿Qué botones y pestañas están disponibles en esta ventana?",
    appName: "Inspección UIA",
    mode: "Ensayo",
    steps: ["Consultar árbol de accesibilidad", "Filtrar campos de contraseña", "Listar nombres y tipos"],
    resultTitle: "Inspección completada",
    resultBody: "Botón Guardar, Pestaña Modelos, Pestaña Voz y audio, Switch Transparencia.",
  },
  {
    id: "mensajes",
    title: "Redactar mensajes largos",
    desc: "Habla con naturalidad y deja el texto estructurado antes de pulsar enviar tú mismo.",
    prompt: "Escribe un mensaje breve avisando que llego 10 minutos tarde",
    appName: "Mensajería",
    mode: "Teclado y ratón",
    steps: ["Ubicar campo de mensaje", "Solicitar aprobación", "Escribir borrador sin enviar"],
    resultTitle: "Mensaje preparado",
    resultBody: "Voy en camino, llego unos 10 minutos tarde. Gracias por esperar.",
  },
];

export interface StoryItem {
  id: string;
  eyebrow: string;
  title: string;
  body: string;
  quote: string;
  chips: string[];
  accent: string;
  surface: string;
  metric: string;
  principleLabel: string;
  principleText: string;
  detailLine: string;
}

export const STORIES: StoryItem[] = [
  {
    id: "manos",
    eyebrow: "Accesibilidad",
    title: "Navega con la voz cuando el teclado no alcanza",
    body: "Pensado para quienes prefieren dictar, tienen fatiga motora o necesitan descansar las manos sin renunciar al control.",
    quote: "“Dictar una orden y aprobar cada paso devuelve comodidad y control real.”",
    chips: ["Atajo de voz", "Confirmaciones", "Esc × 2"],
    accent: "#c8102e",
    surface: "linear-gradient(155deg, #271a20 0%, #5c1928 100%)",
    metric: "Voz + confirmación",
    principleLabel: "Control humano",
    principleText: "Cada acción real espera tu aprobación explícita.",
    detailLine: "Atajo push-to-talk configurable y fin automático por silencio.",
  },
  {
    id: "privacidad",
    eyebrow: "Privacidad local",
    title: "Tus claves en Windows y audio opcional en tu equipo",
    body: "Las credenciales se guardan en el Administrador de credenciales de Windows. Con Whisper local y Ollama puedes trabajar sin salir de tu PC.",
    quote: "“Tú eliges qué motor de voz usas y qué proveedor recibe cada tarea.”",
    chips: ["Whisper local", "Ollama", "Credenciales Windows"],
    accent: "#1f5ca8",
    surface: "linear-gradient(155deg, #162235 0%, #274469 100%)",
    metric: "100% configurable",
    principleLabel: "Datos bajo tu mando",
    principleText: "Audio y modelo de tareas se configuran por separado.",
    detailLine: "WebSocket autenticado en 127.0.0.1:8765 con token local.",
  },
  {
    id: "enfoque",
    eyebrow: "Productividad",
    title: "Opera una ventana elegida sin perder el hilo",
    body: "El modo Segundo plano actúa por UI Automation sobre la ventana vinculada, evitando mover innecesariamente tu puntero principal.",
    quote: "“Una barra compacta que aparece cuando la llamas y se retira al terminar.”",
    chips: ["Segundo plano", "Barra compacta", "Rendimiento"],
    accent: "#8f1d31",
    surface: "linear-gradient(155deg, #1e1c26 0%, #3a232e 100%)",
    metric: "UI Automation",
    principleLabel: "Flujo sin fricción",
    principleText: "Ensayo, Segundo plano y Teclado y ratón desde la misma barra.",
    detailLine: "Métricas en vivo de CPU, RAM, GPU, NPU y tiempos.",
  },
  {
    id: "seguridad",
    eyebrow: "Seguridad",
    title: "Un límite claro entre lo que el modelo propone y lo que ocurre",
    body: "AresDive bloquea capturas ante campos de contraseña detectados, excluye ejecutables sensibles y nunca ejecuta sin confirmación vigente.",
    quote: "“El LLM propone; el código de tu cliente decide si puede ejecutarse.”",
    chips: ["Exclusiones", "Bloqueo contraseñas", "Parada global"],
    accent: "#177e4b",
    surface: "linear-gradient(155deg, #142720 0%, #20523d 100%)",
    metric: "Policy gate",
    principleLabel: "Límite en código",
    principleText: "Doble Esc global y entrada física detienen la automatización.",
    detailLine: "Consulta docs/threat-model.md para revisar todas las restricciones.",
  },
  {
    id: "modelos",
    eyebrow: "Sin ataduras",
    title: "Cambia de modelo en segundos según tu tarea",
    body: "Usa OpenAI, Anthropic, Gemini, Groq, OpenRouter, Ollama o cualquier servidor compatible con OpenAI desde el mismo selector.",
    quote: "“Una misma interfaz para proveedores en la nube y modelos locales.”",
    chips: ["Multi-proveedor", "URL propia", "Prueba de conexión"],
    accent: "#b57a00",
    surface: "linear-gradient(155deg, #272219 0%, #5c4516 100%)",
    metric: "BYOK / Local",
    principleLabel: "Libertad de elección",
    principleText: "Usa tus propias claves o ejecuta modelos locales con Ollama.",
    detailLine: "Listado dinámico cuando el proveedor ofrece catálogo de modelos.",
  },
];

export const COMPARE_ROWS = [
  { label: "Enfoque", ares: "Asistente de voz nativo para Windows", other: "Suscripción cerrada en la nube" },
  { label: "Plataformas", ares: "Windows hoy · macOS, Linux y Android próximamente", other: "Atado a un solo ecosistema" },
  { label: "Costo de software", ares: "Código abierto (pagas solo tu API o usas local)", other: "Cuota mensual fija" },
  { label: "Modelos y voz", ares: "Cualquier proveedor + Whisper local y Ollama", other: "Un solo proveedor fijo" },
  { label: "Dónde se guardan las claves", ares: "Administrador de credenciales de Windows", other: "Servidores del tercero" },
  { label: "Confirmación por acción", ares: "Sí, obligatoria en acciones reales", other: "Variable o automática" },
  { label: "Modo Ensayo", ares: "Incluido (propuesta sin tocar ventanas)", other: "No siempre disponible" },
  { label: "UI Automation", ares: "Sí, segundo plano en ventana elegida", other: "Suele basarse solo en píxeles" },
  { label: "Parada de emergencia", ares: "Doble Esc global + entrada física pausa", other: "Botón dentro de la interfaz" },
  { label: "Exclusiones por ejecutable", ares: "Configurables por app", other: "Limitadas" },
  { label: "Métricas locales", ares: "CPU, RAM, GPU, NPU y tiempos", other: "Sin telemetría de tu equipo" },
  { label: "Arquitectura", ares: "Tauri + Rust + React + FastAPI", other: "Caja negra" },
] as const;

export const REPO_TREE = [
  { path: "apps/windows/", desc: "Cliente Tauri, React y backend Rust" },
  { path: "apps/landing/", desc: "Sitio web de presentación (Vite + React)" },
  { path: "brain/aresdive_brain/", desc: "Protocolo, políticas y servicio FastAPI" },
  { path: "packages/protocol/", desc: "Esquema y tipos compartidos" },
  { path: "docs/threat-model.md", desc: "Modelo de amenazas y límites" },
] as const;

export const FAQ_ITEMS = [
  {
    q: "¿Qué necesito para ejecutar AresDive hoy?",
    a: "Windows 10 u 11 con WebView2, Python 3.12+ para el brain, Node.js/npm y Rust con la toolchain de Windows si compilas desde el código fuente, además de una clave de proveedor o un servidor local como Ollama.",
  },
  {
    q: "¿AresDive ya es un producto terminado?",
    a: "No, el proyecto está en desarrollo activo. Las funciones descritas en esta página reflejan el comportamiento actual del código y el modelo de amenazas documentado en el repositorio.",
  },
  {
    q: "¿Mis claves de API quedan expuestas?",
    a: "Las claves de proveedores y reconocimiento de voz se almacenan en el Administrador de credenciales de Windows. El cliente y el brain local se comunican por WebSocket autenticado con token en 127.0.0.1:8765.",
  },
  {
    q: "¿Puedo usar voz y modelos sin enviar datos a terceros?",
    a: "Sí. Puedes instalar Whisper local (CPU) desde Voz y audio y conectar Ollama para modelos locales. Si eliges motores o proveedores remotos, ellos recibirán el audio o texto según sus políticas.",
  },
  {
    q: "¿Qué ocurre si el agente intenta hacer algo que no quiero?",
    a: "Las acciones reales requieren seleccionar una ventana y aprobar cada confirmación vigente. Además, pulsar doble Esc o interactuar físicamente con el ratón/teclado detiene la automatización.",
  },
  {
    q: "¿Qué hacen los tres modos de trabajo?",
    a: "Ensayo prepara una propuesta sin controlar ventanas; Segundo plano usa UI Automation sobre la ventana elegida; Teclado y ratón utiliza entrada directa dentro de las restricciones del ejecutor y con confirmación.",
  },
  {
    q: "¿Qué tan confiables son las máscaras de privacidad en capturas?",
    a: "Las máscaras de rostros y texto son aproximadas y solo se aplican a la vista previa local. No eliminan datos de los nombres de controles enviados al proveedor ni sustituyen revisar las políticas del servicio que elijas.",
  },
  {
    q: "¿Estará disponible en macOS, Linux y Android?",
    a: "Sí, está previsto en la hoja de ruta. Hoy el cliente funcional es para Windows 10/11. Android (API 30+) ya está contemplado en el Documento Maestro y macOS/Linux se marcarán como descargables desde el selector cuando estén listos, sin prometer fechas ni binarios aún inexistentes.",
  },
  {
    q: "¿Dónde puedo ver la arquitectura completa y reportar problemas?",
    a: "Toda la documentación, el README y el modelo de amenazas están disponibles en el repositorio de GitHub Naiker12/AresDive.",
  },
] as const;

export const CMD_CLONE = `git clone https://github.com/Naiker12/AresDive.git
Set-Location AresDive`;

export const CMD_BRAIN = `py -3 -m venv .venv
.\\.venv\\Scripts\\python -m pip install -e "brain[dev]"
$env:ARESDIVE_TOKEN = "SUSTITUYE_POR_UN_TOKEN_LOCAL_PROPIO"
.\\.venv\\Scripts\\aresdive-brain`;

export const CMD_WINDOWS = `$env:ARESDIVE_TOKEN = "SUSTITUYE_POR_EL_MISMO_TOKEN"
Set-Location apps/windows
npm ci
npm run tauri dev`;
