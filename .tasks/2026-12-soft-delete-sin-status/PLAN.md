# Plan — Soft-delete honesto de proveedores

> Zona sensible (AGENTS.md: "Lógica de borrado seguro ... NO TOCAR sin preguntar"). Requiere aprobación del dueño antes de implementar.

## Base
Este cambio se apoya en `utils/schema.rs` y `ProveedorSchemas`, que están en el PR #1 (`claude/funny-brahmagupta-vgk91c`), todavía sin fusionar a `main`. El PR de este cambio se abre apilado sobre esa rama.

## Enfoque
1. Nueva función pura en `proveedores.rs`:
   ```rust
   pub(crate) fn build_soft_delete(prov: &TableSchema, id: &str) -> Result<BuiltQuery, String>
   ```
   - Sin columna `status` → `Err("El proveedor tiene compras y esta base no tiene columna de estado para desactivarlo.")`.
   - Con `status` → `schema::build_update` con `Field::expr("status", "'I'").required()` y `Field::expr("PROFECMOD", "CURDATE()")` (se omite si no existe). `WHERE TRIM(`PROCOD`) = ?` con el id como parámetro enlazado.
2. `perform_delete_proveedor`, solo la rama con compras:
   - Después de verificar el historial y **antes** de abrir la transacción: si hay compras, `load_proveedor_schemas(&db.write_pool)` y `build_soft_delete`. Si falla, se devuelve el error sin abrir transacción ni escribir.
   - Dentro de la transacción: ejecutar el UPDATE armado y luego releer `status` de la fila (`SELECT TRIM(CAST(`status` AS CHAR)) ... WHERE TRIM(`PROCOD`) = ?`). Si no es `'I'`, rollback explícito y error. Esto cubre un `status` con un tipo que no acepte `'I'` o una fila que desapareció entre la verificación y el UPDATE.
   - Se elimina el respaldo `UPDATE adm.trc SET TRCULTMOD ...`.
   - Errores inesperados del UPDATE: se registran en el log con el SQL y al cliente se le sigue mostrando "Ocurrió un error interno en el servidor." (comportamiento actual de esta función).
3. Rama de hard-delete: sin cambios de código.

## Pruebas
- Unitarias (sin BD) sobre `build_soft_delete`:
  - esquema sin `status` → error honesto;
  - con `status` y sin `PROFECMOD` → `UPDATE pv.proveedo SET `status` = 'I' WHERE TRIM(`PROCOD`) = ?`;
  - esquema completo → incluye `` `PROFECMOD` = CURDATE() ``.
- Integración: `test_secure_delete_soft_delete` se adapta al esquema real de la base:
  - con `status` (seed de desarrollo): como hoy, `action = "deactivated"` y luego `status = 'I'`;
  - sin `status`: `perform_delete_proveedor` devuelve `Err` con el mensaje honesto y el proveedor sigue existiendo.
- Ejecución:
  - `cargo test --lib` contra el Docker de desarrollo (`docker compose up -d`, puerto 3309).
  - `test_secure_delete_soft_delete` contra una variante del seed **sin `status`** en un contenedor aparte (puerto 3310), con una copia del seed en el scratchpad. `db-init/seed.sql` no se modifica.

## Riesgos
- Se agrega una lectura de `information_schema` al borrar con compras (una consulta, igual que en editar).
- Cambia el contrato visible: en bases sin `status`, borrar un proveedor con compras ahora devuelve error en vez de un falso "desactivado". El frontend ya muestra los errores de `delete_proveedor` como mensaje.
