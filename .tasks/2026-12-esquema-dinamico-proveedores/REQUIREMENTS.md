# Esquema dinámico de proveedores — Requisitos

## Problema
En la base del POS donde se instaló la v0.5.0, el módulo de Terceros falla:

1. **Listar terceros** (con o sin "Incluir terceros inactivos"): `Error al cargar terceros: Ocurrió un error interno en el servidor.`
2. **Crear tercero**: `Error al insertar proveedor (pv.proveedo): error returned from database: 1054 (42S22): Unknown column 'PROEMA' in 'field list'`.

Causa: las consultas de `src-tauri/src/commands/proveedores.rs` tenían columnas escritas a mano (`PROEMA`, `status`, `respfisc`, `taxscheme`...) tomadas del esquema de desarrollo. Esa base de `pv.proveedo` no tiene `PROEMA`. Las consultas "de respaldo" también incluían `PROEMA`, así que fallaban todas. Editar un tercero fallaba por la misma razón.

## Requisitos
- R1: Listar, consultar, crear y editar terceros con las columnas que de verdad tenga la base conectada, leídas de `information_schema.COLUMNS` (solo SELECT).
- R2: El correo se lee de `pv.proveedo.PROEMA` si existe, y si no de `adm.trc.trcema1`. Se escribe en las dos si existen.
- R3: Si la base no tiene la columna `status`, todos los proveedores se tratan como activos y no se filtra por estado.
- R4: Las columnas obligatorias (NOT NULL sin DEFAULT) que la aplicación no conoce se completan con un valor neutro según su tipo (`''`, `0`, `CURDATE()`, ...). Así no aparece el error "Field 'X' doesn't have a default value" en modo estricto.
- R5: Validar la longitud de los textos contra la columna real antes de escribir, con un mensaje claro.
- R6: Mostrar el mensaje real de la BD al listar o consultar, no un "error interno" genérico. Es lo mismo que ya se decidió para la creación (commit 5ae31fe).
- R7: Sin cambios de estructura en la BD (sin ALTER/CREATE). Las escrituras siguen limitadas a `adm.trc` y `pv.proveedo` en transacción por `writePool`.

## Fuera de alcance
- Lógica de borrado seguro (`perform_delete_proveedor`): es zona sensible y queda sin cambios.
