# Tareas — Soft-delete honesto de proveedores

- [x] **T0** Aprobación del dueño del PLAN (zona sensible), con la relectura de `status`.
- [x] **T1** `build_soft_delete` con `build_update`. Test: `test_soft_delete_sin_status_no_reporta_exito`, `test_soft_delete_sql_segun_columnas`
- [x] **T2** Rama con compras de `perform_delete_proveedor`: esquema y SQL antes de la transacción, relectura de `status`, sin respaldo en `adm.trc`. Test: `test_secure_delete_soft_delete` (BD con `status`, puerto 3309; BD sin `PROFECMOD`, puerto 3311)
- [x] **T3** Verificar contra una BD sin `status`. Test: `test_secure_delete_soft_delete` en el contenedor variante (puerto 3310)
- [x] **T4** `cargo test --lib` completo en verde contra Docker (puerto 3309)
- [ ] **T5** Validar en la base del POS real después de publicar la versión (junto con el PR #1)
