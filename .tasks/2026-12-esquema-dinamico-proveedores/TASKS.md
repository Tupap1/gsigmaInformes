# Tareas — Esquema dinámico de proveedores

- [x] **T1** Módulo `utils/schema.rs` (lectura de `information_schema`, `build_insert`, `build_update`). Test: `cargo test utils::schema`
- [x] **T2** SELECT de lista y detalle armado con las columnas existentes. Test: `test_select_uses_only_existing_columns`, `test_select_with_full_schema_filters_inactive`
- [x] **T3** Crear tercero con INSERT dinámico en `adm.trc` y `pv.proveedo`. Test: `test_crud_proveedor_lifecycle` en BD sin `PROEMA`
- [x] **T4** Editar tercero con UPDATE dinámico. Test: `test_crud_proveedor_lifecycle` y `test_secure_delete_soft_delete` en BD sin `PROEMA`
- [ ] **T5** Validar en la base del POS real (listar, crear y editar un tercero) después de publicar la versión
