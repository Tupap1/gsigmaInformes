# Zona horaria de sesión MySQL — Requisitos

## Problema
`sqlx-mysql` 0.8 ejecuta `SET time_zone='+00:00'` en cada conexión nueva
(`MySqlConnectOptions::timezone` vale `Some("+00:00")` por defecto). La app escribe
fechas con `CURDATE()` (`adm.trc.TRCULTMOD` y `pv.proveedo.PROFECMOD` en
`src-tauri/src/commands/proveedores.rs`). Colombia está en UTC-5: un proveedor creado
o editado entre las 19:00 y las 23:59 queda fechado al día siguiente, a diferencia
del POS, que usa la zona horaria del servidor.

## Requisitos
- R1: Los pools (`create_pools_from_config` y `create_pools` en `src-tauri/src/db.rs`)
  se construyen con `MySqlConnectOptions` y `.timezone(None)`, de modo que la sesión
  use la zona horaria del servidor. Se conserva `ssl-mode=disabled`.
- R2: Verificar que nada más dependa de UTC (los informes filtran columnas `DATE` con
  parámetros de texto).
- R3: Prueba que compare `SELECT CURDATE()` del pool con `SELECT CURDATE()` en una
  conexión donde `@@session.time_zone = @@global.time_zone`.

## Criterio de terminado
`cargo test --lib` pasa contra la BD Docker (`docker compose up -d`, puerto 3309) y
`SELECT @@session.time_zone` en los pools devuelve el valor del servidor (`SYSTEM`),
no `+00:00`.
