# Plan — Zona horaria de sesión MySQL

Plan aprobado en la solicitud de la tarea (2026-12-16).

1. `db.rs`: función privada `connect_options(host, port, user, password)` que devuelve
   `MySqlConnectOptions` con `ssl_mode(Disabled)` y `timezone(None)`. Ambos
   constructores de pools la usan con `connect_with` en lugar de URLs `format!`.
   Los valores por defecto de sqlx (charset, `sql_mode`, `SET NAMES`) quedan iguales,
   porque el parser de URL parte de `MySqlConnectOptions::new()`.
2. Revisión de dependencias de UTC: columnas `TIMESTAMP`/`DATETIME`, tipos
   `chrono::DateTime<Utc>` codificados o decodificados por sqlx, `NOW()`/`CURDATE()`.
3. Prueba `db::tests::test_pools_use_server_time_zone`: por cada pool (de entorno y de
   config, lectura y escritura) compara `@@session.time_zone` con
   `@@global.time_zone`, `CURDATE()` y el desfase `NOW() - UTC_TIMESTAMP()` contra
   una conexión de referencia con `SET time_zone = @@global.time_zone`.
