# Estado — Soft-delete honesto de proveedores

## Estado actual: `implementado_pendiente_validacion_produccion`

## Historial
| Fecha | Evento |
|-------|--------|
| 2026-12-16 | Spec creada. Pendiente: aprobación del dueño del PLAN (zona sensible de borrado seguro). |
| 2026-12-16 | Línea base en MySQL 5.5.62 (Docker de desarrollo, puerto 3309): `cargo test --lib` 35/35 en verde. |
| 2026-12-16 | Reproducido con el código actual en dos copias del seed: sin `status` (puerto 3310) y sin `PROFECMOD` (puerto 3311). En ambas, `perform_delete_proveedor` devuelve `action = "deactivated"` pero el proveedor sigue activo (`status = 'A'` en la segunda); solo cambia `adm.trc.TRCULTMOD`. Basta que falte una de las dos columnas. |
| 2026-12-16 | PLAN aprobado por el dueño, incluida la relectura de `status` antes de reportar éxito. |
| 2026-12-16 | Implementado. MySQL 5.5.62 (Docker, puerto 3309): `cargo test --lib` 37/37 en verde. Pruebas de proveedores 8/8 en verde en la BD sin `status` (3310: error honesto, sin escrituras; `TRCULTMOD` y `PROFECMOD` siguen en 2000-01-01) y en la BD sin `PROFECMOD` (3311: queda `status = 'I'`). |
| 2026-12-16 | Relectura verificada a mano en una BD con `status enum('A','B')` (puerto 3312, modo no estricto): el UPDATE guarda `''`, se hace rollback y se devuelve "No se pudo desactivar el proveedor…"; la fila queda igual. |
| 2026-12-16 | Pendiente: validar en la base del POS real después de publicar la versión (T5). |
