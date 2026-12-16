# Tareas — Zona horaria de sesión MySQL

- [x] **T1** Pools con `MySqlConnectOptions` + `.timezone(None)` + `ssl_mode(Disabled)` → `src-tauri/src/db.rs` — Test: `cargo test --lib test_pools_use_server_time_zone`
- [x] **T2** Revisar dependencias de UTC → informes, proveedores, modelos, seed — Test: sin `TIMESTAMP`/`DATETIME` ni `DateTime<Utc>` en el acceso a BD
- [x] **T3** Prueba de `CURDATE()` del pool contra sesión con zona del servidor → `src-tauri/src/db.rs` — Test: falla sin `.timezone(None)` (`+00:00` vs `SYSTEM`), pasa con el cambio
