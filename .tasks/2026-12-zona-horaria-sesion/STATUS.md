# Estado — Zona horaria de sesión MySQL

## Estado actual: `completed`

## Verificación
- `cargo test --lib` contra Docker (puerto 3309): 27/27 sobre v0.5.0 y 36/36 tras
  rebase sobre v0.5.1; los cuatro pools reportan `@@session.time_zone = SYSTEM`.
- Sin `.timezone(None)` la prueba nueva falla: `+00:00` vs `SYSTEM`.
- Contra un MySQL 5.5 temporal con `TZ=America/Bogota` (`@@system_time_zone = -05`):
  la prueba pasa; con el reloj de sesión fijado a las 20:30 de Colombia,
  `CURDATE()` da 2026-12-16 con `SYSTEM` y 2026-12-17 con `+00:00`.

## Revisión de dependencias de UTC
- Informes (`informes.rs`): filtran `COMFEC`, `BAS_FECHA`, `INGFECHA`, `VENFEC`
  (`DATE`) con parámetros de texto; la zona de sesión no los afecta.
- Ningún modelo codifica ni decodifica `TIMESTAMP`/`DATETIME` (sqlx no tiene la
  feature `chrono`); el seed no tiene columnas `TIMESTAMP`/`DATETIME`.
- `setup.rs` abre una conexión root temporal solo para `GRANT`; no usa fechas.
- v0.5.1 (`utils/schema.rs`) rellena columnas obligatorias `DATETIME`/`TIMESTAMP` con
  `NOW()`: con la sesión en `SYSTEM` se escribe la hora local, igual que el POS.

## Hallazgos fuera de alcance
- Frontend: `src/routes/informes/+page.svelte` calcula la fecha por defecto con
  `new Date().toISOString()` (UTC): después de las 19:00 propone el día siguiente.
- Pruebas: con ejecución en paralelo, `test_crud_proveedor_lifecycle` y
  `test_secure_delete_soft_delete` fallan de forma intermitente por deadlock de
  InnoDB (1213) en `DELETE FROM adm.trc WHERE TRIM(TRCID) = ?` (el `TRIM` recorre y
  bloquea toda la tabla). Ocurre también sin este cambio. Con `--test-threads=1`
  pasan siempre. Toca la lógica de borrado seguro (zona sensible): pendiente de decisión.

## Historial
| Fecha | Evento |
|-------|--------|
| 2026-12-16 | Spec creada y tarea implementada y verificada contra Docker MySQL 5.5 |
| 2026-12-16 | Rebase sobre v0.5.1 y merge directo a `main` (solicitado por el usuario) |
