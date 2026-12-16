//! Lectura de la estructura REAL de las tablas del POS desde `information_schema`.
//!
//! Cada instalación de GsigmaPOS puede tener columnas distintas en `pv.proveedo`
//! y `adm.trc` (por ejemplo, hay bases donde `pv.proveedo` no tiene `PROEMA`).
//! En lugar de adivinar el esquema con cadenas de consultas "de respaldo", aquí se
//! consulta qué columnas existen y las sentencias se arman solo con esas.
//!
//! Este módulo solo LEE `information_schema` (SELECT); nunca altera tablas.

use sqlx::MySqlPool;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnInfo {
    pub name: String,
    /// Tipo base en minúsculas: `varchar`, `char`, `int`, `double`, `date`, `bit`...
    pub data_type: String,
    /// Tipo completo, p. ej. `varchar(50)` o `enum('A','I')`.
    pub column_type: String,
    pub nullable: bool,
    pub has_default: bool,
    pub auto_increment: bool,
    /// Longitud máxima en caracteres (solo tipos de texto).
    pub max_len: Option<u64>,
}

impl ColumnInfo {
    /// Columna que MySQL exige en un INSERT: NOT NULL, sin DEFAULT y no autoincremental.
    pub fn requires_value(&self) -> bool {
        !self.nullable && !self.has_default && !self.auto_increment
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSchema {
    pub schema: String,
    pub table: String,
    pub columns: Vec<ColumnInfo>,
}

impl TableSchema {
    /// Busca una columna sin distinguir mayúsculas (MySQL tampoco las distingue).
    pub fn get(&self, name: &str) -> Option<&ColumnInfo> {
        self.columns
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn qualified(&self) -> String {
        format!("{}.{}", self.schema, self.table)
    }

    /// Referencia `alias.`Columna`` con el nombre exacto de la BD, si la columna existe.
    pub fn col_ref(&self, alias: &str, name: &str) -> Option<String> {
        self.get(name)
            .map(|c| format!("{}.{}", alias, quote_ident(&c.name)))
    }

    /// Expresión de texto recortado o NULL si está vacío: `NULLIF(TRIM(CAST(x AS CHAR)), '')`.
    /// El CAST evita columnas binarias/numéricas que el driver no puede leer como texto.
    pub fn text_or_null(&self, alias: &str, name: &str) -> Option<String> {
        self.col_ref(alias, name)
            .map(|r| format!("NULLIF(TRIM(CAST({} AS CHAR)), '')", r))
    }

    /// Nombre exacto (con comillas invertidas) de la columna, si existe.
    pub fn quoted(&self, name: &str) -> Option<String> {
        self.get(name).map(|c| quote_ident(&c.name))
    }
}

pub fn quote_ident(name: &str) -> String {
    format!("`{}`", name.replace('`', "``"))
}

/// Primera expresión no nula entre las columnas disponibles; `fallback` si ninguna existe.
pub fn coalesce(parts: Vec<Option<String>>, fallback: &str) -> String {
    let present: Vec<String> = parts.into_iter().flatten().collect();
    if present.is_empty() {
        fallback.to_string()
    } else {
        let mut args = present;
        args.push(fallback.to_string());
        format!("COALESCE({})", args.join(", "))
    }
}

/// Lee las columnas de `schema.table`. Error claro si la tabla no es visible.
pub async fn load_table_schema(
    pool: &MySqlPool,
    schema: &str,
    table: &str,
) -> Result<TableSchema, String> {
    let rows: Vec<(String, String, String, String, Option<String>, String, Option<i64>)> =
        sqlx::query_as(
            r#"
            SELECT
              CAST(COLUMN_NAME AS CHAR),
              CAST(DATA_TYPE AS CHAR),
              CAST(COLUMN_TYPE AS CHAR),
              CAST(IS_NULLABLE AS CHAR),
              CAST(COLUMN_DEFAULT AS CHAR),
              CAST(EXTRA AS CHAR),
              CAST(CHARACTER_MAXIMUM_LENGTH AS SIGNED)
            FROM information_schema.COLUMNS
            WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ?
            ORDER BY ORDINAL_POSITION
            "#,
        )
        .bind(schema)
        .bind(table)
        .fetch_all(pool)
        .await
        .map_err(|e| {
            log::error!("Error leyendo estructura de {}.{}: {:?}", schema, table, e);
            format!(
                "No se pudo leer la estructura de la tabla {}.{}: {}",
                schema, table, e
            )
        })?;

    if rows.is_empty() {
        return Err(format!(
            "No se encontró la tabla {}.{} o el usuario de la aplicación no tiene permiso de lectura sobre ella.",
            schema, table
        ));
    }

    let columns = rows
        .into_iter()
        .map(
            |(name, data_type, column_type, is_nullable, default, extra, max_len)| ColumnInfo {
                name,
                data_type: data_type.to_lowercase(),
                column_type: column_type.to_lowercase(),
                nullable: is_nullable.eq_ignore_ascii_case("YES"),
                has_default: default.is_some(),
                auto_increment: extra.to_lowercase().contains("auto_increment"),
                max_len: max_len.and_then(|v| u64::try_from(v).ok()),
            },
        )
        .collect();

    Ok(TableSchema {
        schema: schema.to_string(),
        table: table.to_string(),
        columns,
    })
}

// -------------------------------------------------------------------------
// Construcción de INSERT / UPDATE solo con columnas existentes
// -------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlValue {
    /// Valor del usuario: se envía como parámetro enlazado (`?`).
    Text(String),
    /// Expresión SQL fija escrita en el código (`CURDATE()`, `'N'`, `1`). Nunca datos del usuario.
    Expr(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub column: &'static str,
    pub value: SqlValue,
    /// Si es `true` y la columna no existe, se aborta con error en vez de omitirla.
    pub required: bool,
}

impl Field {
    pub fn text(column: &'static str, value: impl Into<String>) -> Self {
        Self { column, value: SqlValue::Text(value.into()), required: false }
    }
    pub fn expr(column: &'static str, expr: &'static str) -> Self {
        Self { column, value: SqlValue::Expr(expr), required: false }
    }
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltQuery {
    pub sql: String,
    pub binds: Vec<String>,
    /// Campos que la aplicación quería escribir pero la tabla no tiene.
    pub skipped: Vec<String>,
    /// Columnas obligatorias (NOT NULL sin DEFAULT) completadas con un valor neutro.
    pub filled: Vec<String>,
}

impl BuiltQuery {
    pub fn to_query(&self) -> sqlx::query::Query<'_, sqlx::MySql, sqlx::mysql::MySqlArguments> {
        let mut q = sqlx::query(&self.sql);
        for b in &self.binds {
            q = q.bind(b);
        }
        q
    }
}

fn check_length(table: &TableSchema, col: &ColumnInfo, value: &str) -> Result<(), String> {
    if let Some(max) = col.max_len {
        let len = value.chars().count() as u64;
        if len > max {
            return Err(format!(
                "El valor \"{}\" excede el máximo de {} caracteres que admite la columna {} de {}.",
                value,
                max,
                col.name,
                table.qualified()
            ));
        }
    }
    Ok(())
}

/// Valor neutro para una columna obligatoria que la aplicación no conoce.
/// Equivale al valor implícito que MySQL usa fuera del modo estricto, salvo en
/// fechas, donde se usa la fecha actual en lugar de '0000-00-00'.
fn neutral_value(col: &ColumnInfo) -> String {
    match col.data_type.as_str() {
        "char" | "varchar" | "tinytext" | "text" | "mediumtext" | "longtext" | "set"
        | "binary" | "varbinary" | "tinyblob" | "blob" | "mediumblob" | "longblob" => {
            "''".to_string()
        }
        "enum" => first_enum_value(&col.column_type)
            .map(|v| format!("'{}'", v.replace('\'', "''")))
            .unwrap_or_else(|| "''".to_string()),
        "date" => "CURDATE()".to_string(),
        "datetime" | "timestamp" => "NOW()".to_string(),
        "time" => "'00:00:00'".to_string(),
        "year" => "YEAR(CURDATE())".to_string(),
        "bit" => "b'0'".to_string(),
        _ => "0".to_string(),
    }
}

fn first_enum_value(column_type: &str) -> Option<String> {
    let start = column_type.find('\'')? + 1;
    let rest = &column_type[start..];
    let end = rest.find('\'')?;
    Some(rest[..end].to_string())
}

/// Arma un INSERT con las columnas de `fields` que existen en la tabla y completa
/// las columnas obligatorias restantes con valores neutros.
pub fn build_insert(table: &TableSchema, fields: &[Field]) -> Result<BuiltQuery, String> {
    let mut cols: Vec<String> = Vec::new();
    let mut used: Vec<String> = Vec::new();
    let mut values: Vec<String> = Vec::new();
    let mut binds: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut filled: Vec<String> = Vec::new();

    for f in fields {
        match table.get(f.column) {
            Some(col) => {
                if used.iter().any(|u| u.eq_ignore_ascii_case(&col.name)) {
                    continue;
                }
                cols.push(quote_ident(&col.name));
                used.push(col.name.clone());
                match &f.value {
                    SqlValue::Text(s) => {
                        check_length(table, col, s)?;
                        values.push("?".to_string());
                        binds.push(s.clone());
                    }
                    SqlValue::Expr(e) => values.push((*e).to_string()),
                }
            }
            None if f.required => {
                return Err(format!(
                    "La tabla {} no tiene la columna obligatoria {}.",
                    table.qualified(),
                    f.column
                ));
            }
            None => skipped.push(f.column.to_string()),
        }
    }

    for col in &table.columns {
        if col.requires_value() && !used.iter().any(|u| u.eq_ignore_ascii_case(&col.name)) {
            cols.push(quote_ident(&col.name));
            used.push(col.name.clone());
            values.push(neutral_value(col));
            filled.push(col.name.clone());
        }
    }

    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({})",
        table.qualified(),
        cols.join(", "),
        values.join(", ")
    );

    Ok(BuiltQuery { sql, binds, skipped, filled })
}

/// Arma un UPDATE solo con las columnas existentes. `where_sql` debe usar `?`
/// para sus parámetros, que se agregan al final en `where_binds`.
/// Devuelve `None` si ninguna de las columnas a actualizar existe.
pub fn build_update(
    table: &TableSchema,
    fields: &[Field],
    where_sql: &str,
    where_binds: &[&str],
) -> Result<Option<BuiltQuery>, String> {
    let mut sets: Vec<String> = Vec::new();
    let mut binds: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();

    for f in fields {
        match table.get(f.column) {
            Some(col) => match &f.value {
                SqlValue::Text(s) => {
                    check_length(table, col, s)?;
                    sets.push(format!("{} = ?", quote_ident(&col.name)));
                    binds.push(s.clone());
                }
                SqlValue::Expr(e) => sets.push(format!("{} = {}", quote_ident(&col.name), e)),
            },
            None if f.required => {
                return Err(format!(
                    "La tabla {} no tiene la columna obligatoria {}.",
                    table.qualified(),
                    f.column
                ));
            }
            None => skipped.push(f.column.to_string()),
        }
    }

    if sets.is_empty() {
        return Ok(None);
    }

    binds.extend(where_binds.iter().map(|s| s.to_string()));
    let sql = format!(
        "UPDATE {} SET {} WHERE {}",
        table.qualified(),
        sets.join(", "),
        where_sql
    );

    Ok(Some(BuiltQuery { sql, binds, skipped, filled: Vec::new() }))
}

#[cfg(test)]
pub mod test_support {
    use super::*;

    /// Columna de prueba: (nombre, tipo, nullable, tiene_default, longitud).
    pub fn col(name: &str, data_type: &str, nullable: bool, has_default: bool, max_len: Option<u64>) -> ColumnInfo {
        ColumnInfo {
            name: name.to_string(),
            data_type: data_type.to_string(),
            column_type: match max_len {
                Some(n) => format!("{}({})", data_type, n),
                None => data_type.to_string(),
            },
            nullable,
            has_default,
            auto_increment: false,
            max_len,
        }
    }

    pub fn table(schema: &str, table: &str, columns: Vec<ColumnInfo>) -> TableSchema {
        TableSchema { schema: schema.to_string(), table: table.to_string(), columns }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{col, table};
    use super::*;

    fn proveedo_sin_proema() -> TableSchema {
        table(
            "pv",
            "proveedo",
            vec![
                col("PROCOD", "varchar", false, false, Some(15)),
                col("PROCON", "varchar", true, true, Some(40)),
                col("PRONUMDOC", "varchar", false, false, Some(15)),
                col("PROTIPDOC", "varchar", false, false, Some(1)),
                col("EMPID", "varchar", false, true, Some(20)),
                col("PROFECMOD", "date", true, false, None),
                col("PROOBS", "varchar", false, false, Some(30)),
                col("PROSALDO", "double", false, false, None),
            ],
        )
    }

    #[test]
    fn test_get_is_case_insensitive() {
        let t = proveedo_sin_proema();
        assert!(t.has("procod"));
        assert!(t.has("PROCOD"));
        assert!(!t.has("PROEMA"));
        assert_eq!(t.col_ref("p", "procod").unwrap(), "p.`PROCOD`");
    }

    #[test]
    fn test_insert_skips_missing_columns_and_fills_required_ones() {
        let t = proveedo_sin_proema();
        let q = build_insert(
            &t,
            &[
                Field::text("PROCOD", "771870000000001").required(),
                Field::text("PROCON", ""),
                Field::text("PRONUMDOC", "77187128-7"),
                Field::text("PROTIPDOC", "N"),
                Field::text("PROEMA", "ing@example.com"),
                Field::expr("PROFECMOD", "CURDATE()"),
                Field::expr("status", "'A'"),
            ],
        )
        .unwrap();

        assert!(!q.sql.contains("PROEMA"), "PROEMA no existe y no debe ir en el INSERT: {}", q.sql);
        assert!(!q.sql.contains("`status`"));
        assert_eq!(q.skipped, vec!["PROEMA".to_string(), "status".to_string()]);
        assert_eq!(q.filled, vec!["PROOBS".to_string(), "PROSALDO".to_string()]);
        assert_eq!(
            q.sql,
            "INSERT INTO pv.proveedo (`PROCOD`, `PROCON`, `PRONUMDOC`, `PROTIPDOC`, `PROFECMOD`, `PROOBS`, `PROSALDO`) VALUES (?, ?, ?, ?, CURDATE(), '', 0)"
        );
        assert_eq!(q.binds, vec!["771870000000001", "", "77187128-7", "N"]);
    }

    #[test]
    fn test_insert_requires_key_column() {
        let t = table("pv", "proveedo", vec![col("PRONUMDOC", "varchar", false, false, Some(15))]);
        let err = build_insert(&t, &[Field::text("PROCOD", "1").required()]).unwrap_err();
        assert!(err.contains("PROCOD"));
    }

    #[test]
    fn test_length_is_validated_before_hitting_the_db() {
        let t = proveedo_sin_proema();
        let err = build_insert(&t, &[Field::text("PROCOD", "1234567890123456").required()]).unwrap_err();
        assert!(err.contains("15 caracteres"), "{}", err);
    }

    #[test]
    fn test_update_only_existing_columns() {
        let t = proveedo_sin_proema();
        let q = build_update(
            &t,
            &[
                Field::text("PROCON", "ANA"),
                Field::text("PROEMA", "x@y.com"),
                Field::expr("PROFECMOD", "CURDATE()"),
            ],
            "TRIM(`PROCOD`) = ?",
            &["771870000000001"],
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            q.sql,
            "UPDATE pv.proveedo SET `PROCON` = ?, `PROFECMOD` = CURDATE() WHERE TRIM(`PROCOD`) = ?"
        );
        assert_eq!(q.binds, vec!["ANA", "771870000000001"]);
        assert_eq!(q.skipped, vec!["PROEMA".to_string()]);

        let none = build_update(&t, &[Field::text("PROEMA", "x")], "1 = 1", &[]).unwrap();
        assert!(none.is_none());
    }

    #[test]
    fn test_neutral_values_by_type() {
        assert_eq!(neutral_value(&col("A", "varchar", false, false, Some(5))), "''");
        assert_eq!(neutral_value(&col("A", "int", false, false, None)), "0");
        assert_eq!(neutral_value(&col("A", "date", false, false, None)), "CURDATE()");
        assert_eq!(neutral_value(&col("A", "bit", false, false, None)), "b'0'");
        let mut e = col("A", "enum", false, false, None);
        e.column_type = "enum('a','i')".to_string();
        assert_eq!(neutral_value(&e), "'a'");
    }

    #[test]
    fn test_coalesce() {
        assert_eq!(coalesce(vec![None, None], "''"), "''");
        assert_eq!(
            coalesce(vec![Some("a".into()), None, Some("b".into())], "NULL"),
            "COALESCE(a, b, NULL)"
        );
    }
}
