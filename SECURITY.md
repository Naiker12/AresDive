# Seguridad de AresDive

Proyecto mantenido por **Naiker Codes** ([naiker.codes](https://naiker.codes)) bajo la [Licencia MIT](LICENSE).

## Principios de seguridad

1. **Autenticación mutua local (HMAC-SHA256):** El cliente Tauri arranca el `brain` como proceso hijo en un puerto efímero de `127.0.0.1` (`SO_EXCLUSIVEADDRUSE` en Windows) con un token aleatorio de 32 bytes por sesión. El token nunca viaja por el cable; ambos lados se autentican con pruebas HMAC vinculadas a rol (`brain` / `client`) antes de intercambiar `provider_config` o claves de API.
2. **Aislamiento de permisos por ventana:** Todos los comandos Tauri se declaran de forma explícita en `apps/windows/src-tauri/build.rs`. Las capas visuales (`pointer-layer`, `notice`, `confirmation`, `actions`) tienen únicamente permisos mínimos; `pointer-layer` no puede invocar comandos de la app.
3. **Política de riesgo por niveles y confirmaciones de un solo uso:**
   - **R0 (lectura):** `say`, `note`, `done`, `point`, `clear`, `list_windows`, `find_app`, `find_files` → automáticas.
   - **R1 (reversible):** `open_app` (solo apps del sistema permitidas y accesos del menú Inicio sin argumentos ocultos), `open_url` (solo `http`/`https` sin credenciales), `scroll`, `move` → automáticas.
   - **R2 (modifica / cambia contexto / lee contenido local):** `click`, `double`, `drag`, `type`, `press`, `focus_window`, `create_file`, `open_file`, `read_file`, `remember`, `forget` → **confirmación obligatoria** ligada a `(tarea, app, ventana, línea)`.
   - **R3 (sensible):** detección anti-homoglifos y caracteres invisibles en español/inglés (`enviar`, `borrar`, `pagar`, `contraseña`, `submit`, `delete`, etc.) → **confirmación reforzada**.
   - **Bloqueado (`DENY`):** `run_program`, campos de contraseña, aplicaciones excluidas (`excluded_apps`), rutas libres en `read_file` y comandos fuera de la gramática.
4. **Contexto local acotado (`ContextService`):**
   - Respuestas limitadas a ~2.000 tokens (`8_000` caracteres) y marcadas como `untrusted_data: true`.
   - **Índice de archivos (`find_files` / `read_file`):** apagado por defecto hasta que el usuario añada carpetas en Ajustes → Privacidad. Excluye automáticamente `.env`, `.ssh`, `.gnupg`, `.aws`, `.git`, `node_modules`, perfiles de navegador (Chrome, Edge, Brave, Firefox, Thunderbird), gestores de contraseñas (1Password, Bitwarden, KeePass, LastPass, Dashlane), llaves/certificados y enlaces simbólicos/reparse points. `read_file` solo acepta IDs opacos (`f1`, `f2`, …), nunca rutas libres, revalida ruta canónica dentro de carpetas permitidas, rechaza binarios y exige confirmación `R2`.
   - **Memoria persistente (`remember` / `forget`):** cifrada en disco con Windows DPAPI (`memory.dpapi`), rechaza contraseñas/tokens/claves, exige confirmación `R2`, puede inspeccionarse/borrarse por entrada o por completo en Ajustes → Privacidad.
   - **Ventanas (`list_windows` / `focus_window`):** excluye AresDive y `excluded_apps`, sanea títulos y `focus_window` falla ante ambigüedad en lugar de adivinar.
5. **Vista protegida de archivos creados:** Los archivos `.html` y `.svg` creados en `Documentos/AresDive` se previsualizan dentro de un entorno aislado sin scripts ni recursos remotos.
6. **Consentimiento, redacción y secretos locales:** Antes de enviar datos a un proveedor remoto se exige consentimiento por `(proveedor, endpoint)`. Las claves de API se guardan en el Administrador de credenciales de Windows. El historial (`history.dpapi`) y la memoria (`memory.dpapi`) se cifran con DPAPI. Los buffers de audio se limpian con `zeroize`.
7. **Actualizador verificado:** El actualizador (`updater.rs`) descarga únicamente instaladores NSIS desde GitHub Releases sobre TLS nativo de Windows (Schannel) y verifica el `SHA-256` en tiempo constante antes de ejecutar el instalador.
8. **Parada de emergencia y control físico:** Doble `Esc` y movimiento físico del ratón detienen o pausan la automatización. Los gestos con cámara son opcionales, apagados por defecto, 100 % locales (MediaPipe WASM) y sueltan cualquier botón tras 500 ms sin latidos o 2 s sin mano.
9. **CSP endurecida (`apps/windows/src-tauri/tauri.conf.json`):**
   ```text
   default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self' blob:; media-src 'self' blob:; connect-src 'self' ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
   ```
   (`style-src 'unsafe-inline'` se mantiene por estilos en línea de Motion/Tailwind y `'wasm-unsafe-eval'` es necesario para el WASM local de MediaPipe.)

## Fuera de alcance (modelo de amenazas honesto)

- Un proceso malicioso ejecutándose con los **mismos permisos del usuario actual** puede inspeccionar la memoria del proceso o variables de entorno. Este diseño reduce la exposición accidental y la superficie de ataque local, pero no puede defenderse de un equipo ya comprometido al nivel de usuario o kernel.
- El saneamiento de nombres de controles, títulos de ventanas y contenido de archivos reduce el riesgo de filtrar patrones obvios, pero no sustituye el consentimiento del usuario ni la política de confirmación.
- Las aplicaciones abiertas como administrador no aceptan entrada sintética de un proceso normal. AresDive no eleva privilegios automáticamente.

## Divulgación de vulnerabilidades

Si encuentras un problema de seguridad, por favor **no abras un issue público** con detalles explotables. Contacta de forma privada a los mantenedores del repositorio o a través de [naiker.codes](https://naiker.codes) indicando:
- Versión o commit afectado.
- Pasos mínimos de reproducción.
- Impacto esperado.

## Lista de comprobación de distribución y firma

- [x] `bundle.active` habilitado en `apps/windows/src-tauri/tauri.conf.json` (`nsis`, `msi`).
- [x] Actualizador bloqueante desde GitHub Releases con verificación `SHA-256` en tiempo constante.
- [x] Checksums `SHA-256` publicados en los artefactos de release (`v0.1.3`).
- [x] Dependencias de Python fijadas con hashes (`brain/requirements.lock`).
- [ ] Firmar el instalador de Windows con certificado **Authenticode**.
- [ ] Publicar SBOM por versión y ejecutar `pip-audit`, `cargo audit` y `npm audit` en CI antes de cada release.
- [ ] Fijar checksums de modelos Whisper y dependencias transitivas de `faster-whisper`.
