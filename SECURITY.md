# Seguridad de AresDive

## Principios de seguridad

1. **Autenticación mutua local (HMAC-SHA256):** El cliente Tauri arranca el `brain` como proceso hijo en un puerto efímero de `127.0.0.1` (`SO_EXCLUSIVEADDRUSE` en Windows) con un token aleatorio de 32 bytes por sesión. El token nunca viaja por el cable; ambos lados se autentican con pruebas HMAC vinculadas a rol (`brain` / `client`) antes de intercambiar `provider_config` o claves de API.
2. **Aislamiento de permisos por ventana:** Todos los comandos Tauri se declaran en `apps/windows/src-tauri/build.rs`. Las capas visuales (`overlay` y `pointer-layer`) no tienen permisos para invocar comandos de la aplicación.
3. **Consentimiento explícito y saneamiento:** Antes de enviar datos a un proveedor remoto se exige consentimiento por `(proveedor, endpoint)`, revocable en Configuración → Privacidad. Los nombres de controles se sanean localmente (enmascarando correos, secuencias largas de dígitos y patrones de token).
4. **Secretos y datos locales:** Las claves de API residen en el Administrador de credenciales de Windows. El historial local se cifra con DPAPI (`history.dpapi`) y se purga según la retención configurada. Los buffers de audio se sobrescriben con `zeroize` tras su uso y se transfieren como carga binaria cruda por IPC.
5. **Falla cerrado:** Ante error en handshake, consentimiento, política de acciones o verificación de ventana, la tarea se detiene y explica el motivo sin exponer secretos.
6. **CSP endurecida:** `default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`. (`style-src 'unsafe-inline'` se mantiene temporalmente por los estilos en línea de Motion/Tailwind.)

## Fuera de alcance (honestidad del modelo de amenazas)

- Un proceso malicioso ejecutándose con los **mismos permisos del usuario actual** puede inspeccionar la memoria del proceso o variables de entorno. Este diseño reduce la exposición accidental y la superficie de ataque local, pero no puede defenderse de un equipo ya comprometido al nivel de usuario o kernel.
- El saneamiento de nombres de controles reduce el riesgo de filtrar patrones obvios, pero no sustituye el consentimiento del usuario ni la política de aprobación por acción.

## Divulgación de vulnerabilidades

Si encuentras un problema de seguridad, por favor **no abras un issue público** con detalles explotables. Reporta la vulnerabilidad de forma privada a los mantenedores del repositorio indicando:
- Versión o commit afectado.
- Pasos mínimos de reproducción.
- Impacto esperado.

## Lista de comprobación antes de publicar (firma y distribución)

- [ ] Activar `bundle.active` en `apps/windows/src-tauri/tauri.conf.json` con certificado **Authenticode**.
- [ ] Configurar actualizador firmado (`plugins.updater`) con clave pública verificable.
- [ ] Generar y publicar checksums `SHA-256` y SBOM por versión.
- [ ] Revisar `pip-audit`, `cargo audit` / `cargo deny` y `npm audit` antes de etiquetar la release.
- [x] Bloquear dependencias de Python con hashes (`brain/requirements.lock` generado con `uv pip compile --generate-hashes`).
- [ ] Fijar checksums de modelos Whisper y dependencias transitivas de `faster-whisper`.
