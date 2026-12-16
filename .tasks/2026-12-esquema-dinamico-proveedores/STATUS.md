# Estado — Esquema dinámico de proveedores

## Estado actual: `publicado_v0.5.1_pendiente_validacion_produccion`

## Historial
| Fecha | Evento |
|-------|--------|
| 2026-12-16 | Reproducidos los dos errores reportados (listar y crear) contra una base sin `pv.proveedo.PROEMA`. |
| 2026-12-16 | Implementado el esquema dinámico. Suite completa en verde (35 tests) contra el seed de desarrollo y pruebas de proveedores en verde contra la variante sin `PROEMA` (MariaDB 10.11 local; no se pudo descargar la imagen MySQL 5.5). |
| 2026-12-16 | Pendiente: aprobación del PLAN, publicar la versión y validar en la base del POS real (T5). |
| 2026-12-16 | Aprobado por el dueño: merge directo a `main` y release v0.5.1 por el auto-actualizador (tag `v0.5.1`). |
