# Plan — Esquema dinámico de proveedores

## Enfoque
1. Nuevo módulo `src-tauri/src/utils/schema.rs`:
   - `load_table_schema(pool, schema, table)` lee nombre, tipo, nulabilidad, default, extra y longitud de cada columna en `information_schema.COLUMNS`.
   - `build_insert` / `build_update` arman la sentencia solo con las columnas que existen, con parámetros enlazados para los datos del usuario. Completan las columnas obligatorias desconocidas (INSERT), validan longitudes y devuelven la lista de columnas omitidas y completadas para el log.
2. `src-tauri/src/commands/proveedores.rs`:
   - `ProveedorSchemas` arma el SELECT (lista y detalle) con `COALESCE` entre `pv.proveedo` y `adm.trc` según las columnas disponibles.
   - `perform_create_proveedor` y `perform_update_proveedor` usan `build_insert` / `build_update`. Se eliminan las cadenas de reintentos por "Unknown column".
   - `perform_delete_proveedor` no se modifica.
3. Pruebas:
   - Unitarias (sin BD): SQL generado para un esquema sin `PROEMA` ni `status`, columnas obligatorias completadas, validación de longitud.
   - Integración: suite existente contra el seed de desarrollo y contra una variante del seed sin `PROEMA` y con una columna NOT NULL sin DEFAULT.

## Riesgos
- El usuario de lectura necesita ver las columnas en `information_schema` (ya tiene SELECT sobre `pv.*` y `adm.*`).
- Valor neutro en columnas desconocidas: es el mismo valor implícito que MySQL usa fuera del modo estricto. En fechas se usa la fecha actual en vez de `0000-00-00`. Las columnas completadas quedan registradas en el log.
