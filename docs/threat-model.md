# Modelo de amenazas: fase 1

## Alcance y límites

Los clientes disponibles son una consola de simulación y una vista previa Tauri de Windows. Hay inspección local de nombres de controles UI Automation y captura local bajo demanda; no hay teclado, ratón, shell, API, red externa ni sistema de archivos controlados por el agente. La captura usa PrintWindow, rechaza ventanas protegidas y árboles con campos de contraseña o truncados, pero depende de la información de UIA y puede contener otros datos sensibles visibles. No se envía al cerebro. El proveedor es falso. El protocolo acepta `dry-run` y `background`; este último exige capacidad declarada, aplicación, ventana y versión de observación. El cliente Tauri ofrece `dry-run` y un modo `background` experimental de activación explícita. No existe aislamiento para ejecutar código: `run_program` se deniega siempre. La ruta real necesita validación y revisión adicionales antes de considerarse terminada.

## Confianza y decisiones

La petición original se trata como intención del usuario; cada línea del proveedor se marca como `tool`, no como instrucción del usuario. Todavía no hay observaciones de pantalla ni metadatos fiables que permitan determinar si el destino y el efecto de una acción coinciden con la intención. Por ello las acciones de interfaz se clasifican conservadoramente como R3 y requieren una confirmación explícita por acción. El contenido del modelo o de una futura pantalla no puede aprobarla. Las acciones informativas simuladas son R0; una clasificación adicional solo puede aumentar el riesgo.

La confirmación muestra el comando, el destino, el riesgo y la razón. La respuesta debe referirse a la solicitud vigente. Rechazo, respuesta inválida, parada o vencimiento cancelan la acción. El cliente no interactivo rechaza por defecto. El tiempo máximo de la tarea también puede cancelar la espera. R3 nunca se acepta automáticamente.

Las apps listadas en `ARESDIVE_BLOCKED_APPS` se deniegan por nombre exacto, sin distinguir mayúsculas. Es una primera barrera para simulación: todavía no hay una identidad de proceso o ventana verificada, por lo que no sustituye una lista de bloqueo del cliente Windows futuro.

## Límites y auditoría

Cada tarea permite como máximo 40 líneas, 60 segundos y 32768 caracteres de salida del proveedor; la tercera repetición consecutiva de la misma línea detiene la tarea. Estos límites no comprueban cambios de estado, porque aún no hay observaciones. La tarea se detiene aunque el proveedor se quede esperando. Los presupuestos de tokens y dinero requieren contabilidad de proveedores reales y aún no están implementados.

Con `ARESDIVE_AUDIT_PATH` se activa un JSONL local de eventos con tipo de acción, riesgo, decisión y resultado, sin texto del comando, destino ni contenido de pantalla. Si no se configura, no se escribe archivo. Si falla la escritura configurada, se detiene la tarea. Es un registro append-only a nivel de aplicación, no un registro resistente a alteraciones por otros procesos.

## Fronteras pendientes

El token del WebSocket se pasa por entorno y el servidor escucha en loopback; se rechazan conexiones con `Origin`. El puerto sigue siendo fijo y el token se configura manualmente. La parada se atiende mientras se espera la respuesta del cliente o una confirmación; durante la generación del proveedor, el límite de tiempo acota la espera pero todavía no hay cancelación inmediata por `stop`. La observación UIA está vinculada al protocolo y a la tarea experimental. No hay proveedor real ni gate para APIs/shell/archivos: los carriles futuros deben pasar por este control y volver a verificar acciones, destino y estado antes de habilitar ejecución real.


## Actualización: control UIA experimental

El cliente incorpora un modo background de activación explícita que vincula la tarea a proceso, ventana, observación y aprobación por comando. Únicamente admite escritura y activación por elementos UIA; no permite programas ni acciones por coordenadas. La parada se comprueba antes de la acción, pero una llamada UIA síncrona ya iniciada no se puede cancelar de forma fiable. Aún faltan una prueba integral desde Tauri, detección de intervención humana, aislamiento de llamadas UIA y una revisión de seguridad antes de considerar completa la fase 2.
