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

El proyecto todavía está en fase de diseño; estas funciones son objetivos y aún no están implementadas.

## Documento de referencia

El [documento maestro original](docs/documento-maestro-original.md) recoge la visión y el diseño propuesto. Es un borrador histórico: sus referencias a Android y a desarrollo multiplataforma no forman parte del alcance inicial. La decisión actual es desarrollar Windows primero y dejar Android para una fase futura.
