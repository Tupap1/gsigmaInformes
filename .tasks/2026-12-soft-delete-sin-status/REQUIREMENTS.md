# Soft-delete honesto de proveedores — Requisitos

## Problema
En `perform_delete_proveedor` (`src-tauri/src/commands/proveedores.rs`), la rama de soft-delete (proveedor con historial de compras) ejecuta:

```sql
UPDATE pv.proveedo SET status = 'I', PROFECMOD = CURDATE() WHERE TRIM(PROCOD) = ?
```

Si la base del POS no tiene `status` o no tiene `PROFECMOD`, MySQL responde `1054 Unknown column`. En ese caso el respaldo solo ejecuta `UPDATE adm.trc SET TRCULTMOD = CURDATE() ...` y aun así devuelve `action = "deactivated"` con el mensaje "Proveedor desactivado (soft-delete) por historial de transacciones.".

El proveedor **no** queda desactivado y la aplicación le informa al usuario algo falso.

Las instalaciones del POS tienen columnas distintas en `pv.proveedo` (al menos una no tiene `PROEMA`). Lista, detalle, creación y edición ya arman sus sentencias con las columnas reales mediante `utils/schema.rs` (`load_table_schema`, `build_update`) y `ProveedorSchemas`, pero el borrado no.

## Requisitos
- R1: El soft-delete se arma con `load_proveedor_schemas` + `schema::build_update`: `status = 'I'` y, solo si la columna existe, `PROFECMOD = CURDATE()`.
- R2: Si `pv.proveedo` no tiene la columna `status`, el borrado de un proveedor con compras devuelve un error honesto: "El proveedor tiene compras y esta base no tiene columna de estado para desactivarlo." No se escribe nada en la BD y no se reporta éxito.
- R3: Solo se devuelve `action = "deactivated"` si, dentro de la misma transacción, la fila de `pv.proveedo` queda con `status = 'I'` al leerla de nuevo. Si no, se hace rollback y se devuelve error.
- R4: Se elimina el respaldo por "Unknown column" que tocaba `adm.trc.TRCULTMOD` y reportaba éxito.
- R5: La rama de hard-delete (proveedor sin compras) **no cambia**.
- R6: Sin cambios de estructura en la BD (sin ALTER/CREATE). La escritura sigue limitada a `pv.proveedo`, en transacción, por `write_pool`.

## Fuera de alcance
- Hard-delete (sin compras), verificación de historial de compras y mensajes de error de esas etapas.
- Agregar una columna de estado a bases que no la tienen (prohibido por AGENTS.md).
- `db-init/seed.sql` y privilegios: no se modifican.
