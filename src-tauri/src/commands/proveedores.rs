use crate::db::{AppDb, AppState, get_db};
use crate::models::proveedor::{
    CreateProveedorInput, DeleteResult, Proveedor, UpdateProveedorInput,
};
use crate::utils::schema::{self, coalesce, BuiltQuery, Field, TableSchema};
use sqlx::MySqlPool;
use tauri::State;

fn map_upper_or_empty(val: &Option<String>) -> String {
    val.as_ref()
        .map(|s| s.trim().to_uppercase())
        .unwrap_or_default()
}

fn map_or_empty(val: &Option<String>) -> String {
    val.as_ref()
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn sanitize_email(val: &Option<String>) -> String {
    val.as_ref()
        .map(|s| {
            s.chars()
                .filter(|c| !c.is_whitespace() && *c != '\u{00a0}')
                .collect::<String>()
                .to_lowercase()
        })
        .unwrap_or_default()
}

fn map_resp_fisc(val: &Option<String>) -> String {
    let raw = val.as_deref().unwrap_or("").trim();
    if raw.is_empty() {
        "O-99,".to_string()
    } else if !raw.ends_with(',') {
        format!("{},", raw)
    } else {
        raw.to_string()
    }
}

fn map_tax_scheme(val: &Option<String>) -> String {
    let raw = val.as_deref().unwrap_or("").trim();
    if raw.is_empty() {
        "ZZ,".to_string()
    } else if !raw.ends_with(',') {
        format!("{},", raw)
    } else {
        raw.to_string()
    }
}

fn map_departamento_code(val: &Option<String>) -> String {
    match val {
        Some(d) if !d.trim().is_empty() => {
            let trimmed = d.trim().to_uppercase();
            if trimmed == "CESAR" {
                "20".to_string()
            } else {
                trimmed
            }
        }
        _ => "20".to_string(), // Default DANE code for Cesar
    }
}

fn map_ciudad_code(val: &Option<String>) -> String {
    match val {
        Some(c) if !c.trim().is_empty() => {
            let trimmed = c.trim().to_uppercase();
            if trimmed == "VALLEDUPAR" {
                "20001".to_string()
            } else {
                trimmed
            }
        }
        _ => "20001".to_string(), // Default DANE code for Valledupar
    }
}

#[allow(dead_code)]
fn pad_right(s: &str, len: usize) -> String {
    let trimmed = s.trim();
    if trimmed.len() >= len {
        trimmed.to_string()
    } else {
        format!("{:width$}", trimmed, width = len)
    }
}


// -------------------------------------------------------------------------
// Estructura real de pv.proveedo y adm.trc
// -------------------------------------------------------------------------
// Las columnas de estas tablas cambian entre instalaciones del POS (p. ej. hay
// bases sin `pv.proveedo.PROEMA`). Todas las consultas de este módulo se arman
// con las columnas que `information_schema` reporta para la base conectada.

pub(crate) struct ProveedorSchemas {
    pub prov: TableSchema,
    pub trc: TableSchema,
}

pub(crate) async fn load_proveedor_schemas(pool: &MySqlPool) -> Result<ProveedorSchemas, String> {
    let prov = schema::load_table_schema(pool, "pv", "proveedo").await?;
    let trc = schema::load_table_schema(pool, "adm", "trc").await?;
    if !prov.has("PROCOD") {
        return Err("La tabla pv.proveedo no tiene la columna PROCOD.".to_string());
    }
    if !trc.has("TRCID") {
        return Err("La tabla adm.trc no tiene la columna TRCID.".to_string());
    }
    Ok(ProveedorSchemas { prov, trc })
}

impl ProveedorSchemas {
    fn procod(&self) -> String {
        self.prov.col_ref("p", "PROCOD").unwrap_or_else(|| "p.`PROCOD`".to_string())
    }

    fn trcid(&self) -> String {
        self.trc.col_ref("t", "TRCID").unwrap_or_else(|| "t.`TRCID`".to_string())
    }

    fn from_join(&self) -> String {
        format!(
            "FROM pv.proveedo p INNER JOIN adm.trc t ON {} = {}",
            self.procod(),
            self.trcid()
        )
    }

    /// `TRIM(x)` de una columna, o `NULL` si no existe en esta base.
    fn trimmed(table: &TableSchema, alias: &str, column: &str) -> String {
        table
            .col_ref(alias, column)
            .map(|r| format!("TRIM(CAST({} AS CHAR))", r))
            .unwrap_or_else(|| "NULL".to_string())
    }

    fn num_doc_expr(&self) -> String {
        coalesce(
            vec![
                self.prov.text_or_null("p", "PRONUMDOC"),
                self.trc.text_or_null("t", "TRCNUMDOC"),
            ],
            "''",
        )
    }

    fn tipo_doc_expr(&self) -> String {
        coalesce(
            vec![
                self.prov.text_or_null("p", "PROTIPDOC"),
                self.trc.text_or_null("t", "TRCTIPDOC"),
            ],
            "''",
        )
    }

    /// Estado del proveedor. Si la base no tiene la columna `status`, todos se tratan como activos.
    fn status_expr(&self) -> String {
        match self.prov.text_or_null("p", "status") {
            Some(s) => format!("IFNULL({}, 'A')", s),
            None => "'A'".to_string(),
        }
    }

    pub(crate) fn select_sql(&self) -> String {
        let p = |c: &str| Self::trimmed(&self.prov, "p", c);
        let t = |c: &str| Self::trimmed(&self.trc, "t", c);
        let fields = [
            format!("TRIM(CAST({} AS CHAR)) AS id", self.procod()),
            format!("{} AS num_doc", self.num_doc_expr()),
            format!("{} AS tipo_doc", self.tipo_doc_expr()),
            format!(
                "{} AS email",
                coalesce(
                    vec![
                        self.prov.text_or_null("p", "PROEMA"),
                        self.trc.text_or_null("t", "trcema1"),
                    ],
                    "NULL",
                )
            ),
            format!("{} AS contacto", p("PROCON")),
            format!("{} AS status", self.status_expr()),
            format!(
                "{} AS pais",
                coalesce(
                    vec![
                        self.trc.text_or_null("t", "TRCPAI"),
                        self.prov.text_or_null("p", "pais"),
                    ],
                    "NULL",
                )
            ),
            format!(
                "{} AS nombre",
                coalesce(vec![self.trc.text_or_null("t", "TRCNOM")], "''")
            ),
            format!("{} AS apellido", t("TRCAPE")),
            format!("{} AS telefono1", t("TRCTEL1")),
            format!("{} AS telefono2", t("TRCTEL2")),
            format!("{} AS direccion1", t("TRCDIR1")),
            format!("{} AS ciudad", t("TRCCIU")),
            format!("{} AS departamento", t("TRCDEPA")),
            format!("{} AS resp_fisc", p("respfisc")),
            format!("{} AS tax_scheme", p("taxscheme")),
        ];
        format!("SELECT\n  {}\n{}", fields.join(",\n  "), self.from_join())
    }

    pub(crate) fn list_sql(&self, include_inactive: bool) -> String {
        let mut sql = self.select_sql();
        if !include_inactive && self.prov.has("status") {
            sql.push_str(&format!("\nWHERE {} = 'A'", self.status_expr()));
        }
        sql.push_str("\nORDER BY nombre ASC");
        sql
    }

    pub(crate) fn get_sql(&self) -> String {
        format!(
            "{}\nWHERE TRIM({}) = ?",
            self.select_sql(),
            self.procod()
        )
    }
}

// core implementation functions to facilitate testing
pub async fn perform_list_proveedores(
    db: &AppDb,
    include_inactive: Option<bool>,
) -> Result<Vec<Proveedor>, String> {
    let schemas = load_proveedor_schemas(&db.read_pool).await?;
    let sql = schemas.list_sql(include_inactive.unwrap_or(false));

    sqlx::query_as::<_, Proveedor>(&sql)
        .fetch_all(&db.read_pool)
        .await
        .map_err(|e| {
            log::error!("Error listing suppliers: {:?}\nSQL: {}", e, sql);
            format!("Error al consultar proveedores (pv.proveedo / adm.trc): {}", e)
        })
}

pub async fn perform_get_proveedor(db: &AppDb, id: String) -> Result<Proveedor, String> {
    let trimmed_id = id.trim();
    let schemas = load_proveedor_schemas(&db.read_pool).await?;
    let sql = schemas.get_sql();

    let result = sqlx::query_as::<_, Proveedor>(&sql)
        .bind(trimmed_id)
        .fetch_optional(&db.read_pool)
        .await
        .map_err(|e| {
            log::error!("Error getting supplier {}: {:?}\nSQL: {}", trimmed_id, e, sql);
            format!("Error al consultar el proveedor {}: {}", trimmed_id, e)
        })?;

    match result {
        Some(prov) => Ok(prov),
        None => Err("Proveedor no encontrado".to_string()),
    }
}

fn log_built(context: &str, q: &BuiltQuery) {
    if !q.skipped.is_empty() {
        log::info!("{}: columnas que no existen en esta base y se omiten: {:?}", context, q.skipped);
    }
    if !q.filled.is_empty() {
        log::info!("{}: columnas obligatorias completadas con valor neutro: {:?}", context, q.filled);
    }
}

pub(crate) const SOFT_DELETE_SIN_STATUS: &str =
    "El proveedor tiene compras y esta base no tiene columna de estado para desactivarlo.";

/// UPDATE del soft-delete (proveedor con compras): `status = 'I'` y, si la columna
/// existe, `PROFECMOD = CURDATE()`. Sin columna `status` no hay forma de desactivar
/// el proveedor, así que se devuelve error en lugar de reportar un éxito falso.
pub(crate) fn build_soft_delete(prov: &TableSchema, id: &str) -> Result<BuiltQuery, String> {
    if !prov.has("status") {
        return Err(SOFT_DELETE_SIN_STATUS.to_string());
    }
    schema::build_update(
        prov,
        &[
            Field::expr("status", "'I'").required(),
            Field::expr("PROFECMOD", "CURDATE()"),
        ],
        "TRIM(`PROCOD`) = ?",
        &[id],
    )?
    .ok_or_else(|| SOFT_DELETE_SIN_STATUS.to_string())
}

pub async fn perform_create_proveedor(
    db: &AppDb,
    input: CreateProveedorInput,
) -> Result<String, String> {
    let trimmed_doc = input.num_doc.trim();
    if trimmed_doc.is_empty() {
        return Err("El número de documento (numDoc) es requerido.".to_string());
    }
    let trimmed_name = input.nombre.trim();
    if trimmed_name.is_empty() {
        return Err("El nombre o razón social (nombre) es requerido.".to_string());
    }
    let trimmed_email = input.email.as_deref().unwrap_or("").trim();
    if trimmed_email.is_empty() {
        return Err("El correo electrónico (email) es requerido.".to_string());
    }
    let tipo_doc = "N"; // Forzar a NIT siempre en backend para nuevos registros
    crate::utils::validation::validate_nit(trimmed_doc)?;

    let empid = std::env::var("DB_EMPID").unwrap_or_else(|_| "000000000000001".to_string());

    let schemas = load_proveedor_schemas(&db.write_pool).await?;
    let (prov, trc) = (&schemas.prov, &schemas.trc);

    let mut tx = db.write_pool.begin().await.map_err(|e| {
        log::error!("Failed to begin transaction: {:?}", e);
        format!("Error al iniciar transacción en BD: {}", e)
    })?;

    let _ = sqlx::query("SET SESSION sql_mode = 'STRICT_TRANS_TABLES'")
        .execute(&mut *tx)
        .await;

    if let Some(numdoc_col) = prov.quoted("PRONUMDOC") {
        let existing_prov: Option<String> = sqlx::query_scalar(&format!(
            "SELECT CAST(PROCOD AS CHAR) FROM pv.proveedo WHERE TRIM({}) = ? LIMIT 1",
            numdoc_col
        ))
        .bind(trimmed_doc)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| {
            log::error!("Error checking duplicate supplier: {:?}", e);
            format!("Error al consultar proveedor duplicado: {}", e)
        })?;

        if existing_prov.is_some() {
            return Err("Ya existe un proveedor con este número de documento.".to_string());
        }
    }

    let existing_trc: Option<String> = match trc.quoted("TRCNUMDOC") {
        Some(numdoc_col) => sqlx::query_scalar(&format!(
            "SELECT CAST(TRCID AS CHAR) FROM adm.trc WHERE TRIM({}) = ? LIMIT 1",
            numdoc_col
        ))
        .bind(trimmed_doc)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| {
            log::error!("Error checking duplicate third party: {:?}", e);
            format!("Error al consultar tercero duplicado: {}", e)
        })?,
        None => None,
    };

    let trcid: String;

    let nombre_upper = trimmed_name.to_uppercase();
    let apellido_upper = map_upper_or_empty(&input.apellido);
    let tel1 = map_or_empty(&input.telefono1);
    let tel2 = map_or_empty(&input.telefono2);
    let email_val = sanitize_email(&input.email);
    let dir1_upper = map_upper_or_empty(&input.direccion1);
    let ciu_upper = map_ciudad_code(&input.ciudad);
    let dep_upper = map_departamento_code(&input.departamento);
    let contacto_upper = map_upper_or_empty(&input.contacto);
    let resp_fisc_val = map_resp_fisc(&input.resp_fisc);
    let tax_scheme_val = map_tax_scheme(&input.tax_scheme);

    if let Some(trc_id) = existing_trc {
        trcid = trc_id.trim().to_string();

        let update_trc = schema::build_update(
            trc,
            &[
                Field::text("TRCNOM", nombre_upper.as_str()),
                Field::text("TRCAPE", apellido_upper.as_str()),
                Field::text("TRCTEL1", tel1.as_str()),
                Field::text("TRCTEL2", tel2.as_str()),
                Field::text("trcema1", email_val.as_str()),
                Field::text("TRCDIR1", dir1_upper.as_str()),
                Field::text("TRCCIU", ciu_upper.as_str()),
                Field::text("TRCDEPA", dep_upper.as_str()),
                Field::expr("TRCULTMOD", "CURDATE()"),
            ],
            "TRIM(`TRCID`) = ?",
            &[trcid.as_str()],
        )?;

        if let Some(q) = update_trc {
            log_built("adm.trc (UPDATE)", &q);
            q.to_query().execute(&mut *tx).await.map_err(|e| {
                log::error!("Failed to update existing trc {}: {:?}\nSQL: {}", trcid, e, q.sql);
                format!("Error al actualizar tercero (adm.trc): {}", e)
            })?;
        }
    } else {
        let prefix = if trimmed_doc.len() >= 5 {
            &trimmed_doc[0..5]
        } else {
            trimmed_doc
        };

        let rows: Vec<String> =
            sqlx::query_scalar("SELECT CAST(PROCOD AS CHAR) FROM pv.proveedo WHERE PROCOD LIKE ?")
                .bind(format!("{}%", prefix))
                .fetch_all(&mut *tx)
                .await
                .map_err(|e| {
                    log::error!("Failed to fetch sequence for prefix {}: {:?}", prefix, e);
                    format!("Error al consultar secuencia de proveedor: {}", e)
                })?;

        let mut max_seq: u64 = 0;
        for r in rows {
            let code_str = r.trim();
            if code_str.len() >= 10 {
                let seq_part = &code_str[code_str.len() - 10..];
                if let Ok(seq_val) = seq_part.parse::<u64>() {
                    if seq_val > max_seq {
                        max_seq = seq_val;
                    }
                }
            }
        }
        let next_seq = max_seq + 1;
        let seq_str = format!("{:010}", next_seq);
        trcid = format!("{}{}", prefix, seq_str);

        let trc_tip = "P";
        let trc_nat = "J"; // Forzar siempre naturaleza jurídica para NIT en mayúscula

        let insert_trc = schema::build_insert(
            trc,
            &[
                Field::text("EMPID", empid.as_str()),
                Field::text("TRCID", trcid.as_str()).required(),
                Field::text("TRCNOM", nombre_upper.as_str()),
                Field::text("TRCAPE", apellido_upper.as_str()),
                Field::text("TRCTEL1", tel1.as_str()),
                Field::text("TRCTEL2", tel2.as_str()),
                Field::text("trcema1", email_val.as_str()),
                Field::text("TRCTIPDOC", tipo_doc),
                Field::text("TRCNUMDOC", trimmed_doc), // TRCNUMDOC sin espacios adicionales
                Field::text("TRCDIR1", dir1_upper.as_str()),
                Field::text("TRCCIU", ciu_upper.as_str()),
                Field::expr("TRCPAI", "'CO'"),
                Field::text("TRCNAT", trc_nat),
                Field::text("TRCDEPA", dep_upper.as_str()),
                Field::text("TRCTIP", trc_tip),
                Field::expr("TRCULTMOD", "CURDATE()"),
            ],
        )?;
        log_built("adm.trc (INSERT)", &insert_trc);

        insert_trc.to_query().execute(&mut *tx).await.map_err(|e| {
            log::error!("Failed to insert new trc {}: {:?}\nSQL: {}", trcid, e, insert_trc.sql);
            format!("Error al insertar tercero (adm.trc): {}", e)
        })?;
    }

    let insert_prov = schema::build_insert(
        prov,
        &[
            Field::text("PROCOD", trcid.as_str()).required(),
            Field::text("PROCON", contacto_upper.as_str()),
            Field::text("PRONUMDOC", trimmed_doc),
            Field::text("PROTIPDOC", tipo_doc),
            Field::text("PROEMA", email_val.as_str()),
            Field::text("EMPID", empid.as_str()),
            Field::expr("status", "'A'"),
            Field::expr("pais", "'CO'"),
            Field::expr("PROPAGCOM", "'N'"),
            Field::expr("PROFECMOD", "CURDATE()"),
            Field::expr("PROPLAENT", "1"),
            Field::expr("PROIMPNO", "1"),
            Field::text("respfisc", resp_fisc_val.as_str()),
            Field::text("taxscheme", tax_scheme_val.as_str()),
        ],
    )?;
    log_built("pv.proveedo (INSERT)", &insert_prov);

    insert_prov.to_query().execute(&mut *tx).await.map_err(|e| {
        log::error!("Failed to insert proveedo {}: {:?}\nSQL: {}", trcid, e, insert_prov.sql);
        format!("Error al insertar proveedor (pv.proveedo): {}", e)
    })?;

    tx.commit().await.map_err(|e| {
        log::error!("Failed to commit transaction: {:?}", e);
        format!("Error al confirmar transacción en BD: {}", e)
    })?;

    Ok(trcid)
}

pub async fn perform_update_proveedor(
    db: &AppDb,
    id: String,
    input: UpdateProveedorInput,
) -> Result<(), String> {
    let trimmed_id = id.trim();
    let trimmed_name = input.nombre.trim();
    if trimmed_name.is_empty() {
        return Err("El nombre o razón social (nombre) es requerido.".to_string());
    }
    let trimmed_email = input.email.as_deref().unwrap_or("").trim();
    if trimmed_email.is_empty() {
        return Err("El correo electrónico (email) es requerido.".to_string());
    }

    let schemas = load_proveedor_schemas(&db.write_pool).await?;

    let mut tx = db.write_pool.begin().await.map_err(|e| {
        log::error!("Failed to begin transaction: {:?}", e);
        format!("Error al iniciar transacción en BD: {}", e)
    })?;

    let _ = sqlx::query("SET SESSION sql_mode = 'STRICT_TRANS_TABLES'")
        .execute(&mut *tx)
        .await;

    // Tipo y número de documento: de pv.proveedo, o de adm.trc si allí están vacíos o no existen.
    let existing: Option<(String, String)> = sqlx::query_as(&format!(
        "SELECT {} AS tipo_doc, {} AS num_doc FROM pv.proveedo p LEFT JOIN adm.trc t ON {} = {} WHERE TRIM({}) = ? LIMIT 1",
        schemas.tipo_doc_expr(),
        schemas.num_doc_expr(),
        schemas.procod(),
        schemas.trcid(),
        schemas.procod()
    ))
    .bind(trimmed_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        log::error!("Error checking supplier existence and document type: {:?}", e);
        format!("Error al verificar existencia de proveedor: {}", e)
    })?;

    let (tipo_doc, num_doc) = match existing {
        Some((t, n)) => (t, n),
        None => return Err("Proveedor no encontrado.".to_string()),
    };

    if tipo_doc.trim() == "N" {
        crate::utils::validation::validate_nit(num_doc.trim())?;
    }

    let nombre_upper = trimmed_name.to_uppercase();
    let apellido_upper = map_upper_or_empty(&input.apellido);
    let tel1 = map_or_empty(&input.telefono1);
    let tel2 = map_or_empty(&input.telefono2);
    let email_val = sanitize_email(&input.email);
    let dir1_upper = map_upper_or_empty(&input.direccion1);
    let ciu_upper = map_ciudad_code(&input.ciudad);
    let dep_upper = map_departamento_code(&input.departamento);
    let contacto_upper = map_upper_or_empty(&input.contacto);
    let resp_fisc_val = map_resp_fisc(&input.resp_fisc);
    let tax_scheme_val = map_tax_scheme(&input.tax_scheme);
    let status_val = input.status.as_deref().unwrap_or("A").trim().to_uppercase();

    let update_trc = schema::build_update(
        &schemas.trc,
        &[
            Field::text("TRCNOM", nombre_upper.as_str()),
            Field::text("TRCAPE", apellido_upper.as_str()),
            Field::text("TRCTEL1", tel1.as_str()),
            Field::text("TRCTEL2", tel2.as_str()),
            Field::text("trcema1", email_val.as_str()),
            Field::text("TRCDIR1", dir1_upper.as_str()),
            Field::text("TRCCIU", ciu_upper.as_str()),
            Field::text("TRCDEPA", dep_upper.as_str()),
            Field::expr("TRCULTMOD", "CURDATE()"),
        ],
        "TRIM(`TRCID`) = ?",
        &[trimmed_id],
    )?;

    if let Some(q) = update_trc {
        log_built("adm.trc (UPDATE)", &q);
        q.to_query().execute(&mut *tx).await.map_err(|e| {
            log::error!("Failed to update trc {}: {:?}\nSQL: {}", trimmed_id, e, q.sql);
            format!("Error al actualizar tercero (adm.trc): {}", e)
        })?;
    }

    let update_prov = schema::build_update(
        &schemas.prov,
        &[
            Field::text("PROCON", contacto_upper.as_str()),
            Field::text("PROEMA", email_val.as_str()),
            Field::text("status", status_val.as_str()),
            Field::expr("PROFECMOD", "CURDATE()"),
            Field::text("respfisc", resp_fisc_val.as_str()),
            Field::text("taxscheme", tax_scheme_val.as_str()),
        ],
        "TRIM(`PROCOD`) = ?",
        &[trimmed_id],
    )?;

    if let Some(q) = update_prov {
        log_built("pv.proveedo (UPDATE)", &q);
        q.to_query().execute(&mut *tx).await.map_err(|e| {
            log::error!("Failed to update proveedo {}: {:?}\nSQL: {}", trimmed_id, e, q.sql);
            format!("Error al actualizar proveedor (pv.proveedo): {}", e)
        })?;
    }

    tx.commit().await.map_err(|e| {
        log::error!("Failed to commit transaction: {:?}", e);
        format!("Error al confirmar transacción en BD: {}", e)
    })?;

    Ok(())
}

pub async fn perform_delete_proveedor(db: &AppDb, id: String) -> Result<DeleteResult, String> {
    let trimmed_id = id.trim();

    let existing: Option<String> =
        sqlx::query_scalar("SELECT PROCOD FROM pv.proveedo WHERE TRIM(PROCOD) = ?")
            .bind(trimmed_id)
            .fetch_optional(&db.read_pool)
            .await
            .map_err(|e| {
                log::error!("Failed to verify supplier {}: {:?}", trimmed_id, e);
                "Ocurrió un error interno en el servidor.".to_string()
            })?;

    if existing.is_none() {
        return Err("Proveedor no encontrado.".to_string());
    }

    let table_rows: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT TABLE_NAME 
        FROM information_schema.TABLES 
        WHERE TABLE_SCHEMA = 'pv' AND TABLE_NAME LIKE 'compra%'
        "#,
    )
    .fetch_all(&db.read_pool)
    .await
    .map_err(|e| {
        log::error!("Failed to fetch table list: {:?}", e);
        "Ocurrió un error interno en el servidor.".to_string()
    })?;

    let mut has_purchases = false;
    if !table_rows.is_empty() {
        let union_queries: Vec<String> = table_rows
            .iter()
            .map(|t| {
                format!(
                    "(SELECT COMNUM FROM pv.{} WHERE TRIM(COMPRO) = ? LIMIT 1)",
                    t
                )
            })
            .collect();
        let union_query = union_queries.join(" UNION ALL ");
        let final_query = format!(
            "SELECT 1 AS has_purchases FROM ({}) AS tmp LIMIT 1",
            union_query
        );

        let mut query = sqlx::query(&final_query);
        for _ in 0..table_rows.len() {
            query = query.bind(trimmed_id);
        }

        let result_rows = query.fetch_all(&db.read_pool).await.map_err(|e| {
            log::error!("Failed to check purchase history: {:?}", e);
            "Ocurrió un error interno en el servidor.".to_string()
        })?;

        has_purchases = !result_rows.is_empty();
    }

    // Soft-delete: se arma con las columnas reales de pv.proveedo ANTES de abrir la
    // transacción. Si la base no permite desactivar (sin `status`), no se escribe nada.
    let soft_delete = if has_purchases {
        let schemas = load_proveedor_schemas(&db.write_pool).await?;
        let q = build_soft_delete(&schemas.prov, trimmed_id)?;
        let status_col = schemas.prov.quoted("status").unwrap_or_else(|| "`status`".to_string());
        let procod_col = schemas.prov.quoted("PROCOD").unwrap_or_else(|| "`PROCOD`".to_string());
        let verify_sql = format!(
            "SELECT TRIM(CAST({} AS CHAR)) FROM pv.proveedo WHERE TRIM({}) = ? LIMIT 1",
            status_col, procod_col
        );
        Some((q, verify_sql))
    } else {
        None
    };

    let mut tx = db.write_pool.begin().await.map_err(|e| {
        log::error!("Failed to begin transaction for delete: {:?}", e);
        "Ocurrió un error interno en el servidor.".to_string()
    })?;

    let action: String;
    let reason: String;
    let message: String;

    if let Some((q, verify_sql)) = soft_delete {
        log_built("pv.proveedo (soft-delete)", &q);
        q.to_query().execute(&mut *tx).await.map_err(|e| {
            log::error!("Failed to deactivate supplier {}: {:?}\nSQL: {}", trimmed_id, e, q.sql);
            "Ocurrió un error interno en el servidor.".to_string()
        })?;

        // Solo se reporta "desactivado" si la fila quedó de verdad con status = 'I'.
        let status_after: Option<Option<String>> = sqlx::query_scalar(&verify_sql)
            .bind(trimmed_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| {
                log::error!("Failed to verify deactivation of supplier {}: {:?}", trimmed_id, e);
                "Ocurrió un error interno en el servidor.".to_string()
            })?;
        let status_after = status_after.flatten();
        if status_after.as_deref() != Some("I") {
            log::error!(
                "Soft-delete of supplier {} did not leave status = 'I' (read back: {:?}). Rolling back.",
                trimmed_id,
                status_after
            );
            let _ = tx.rollback().await;
            return Err(
                "No se pudo desactivar el proveedor: la columna de estado no quedó en 'I'. No se hizo ningún cambio."
                    .to_string(),
            );
        }

        action = "deactivated".to_string();
        reason = "El proveedor tiene transacciones históricas de compras. Se desactivó el registro para conservar integridad.".to_string();
        message = "Proveedor desactivado (soft-delete) por historial de transacciones.".to_string();
    } else {
        sqlx::query("DELETE FROM pv.proveedo WHERE TRIM(PROCOD) = ?")
            .bind(trimmed_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                log::error!(
                    "Failed to physically delete supplier {}: {:?}",
                    trimmed_id,
                    e
                );
                "Ocurrió un error interno en el servidor.".to_string()
            })?;

        sqlx::query("DELETE FROM adm.trc WHERE TRIM(TRCID) = ? AND TRCTIP = 'P'")
            .bind(trimmed_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                log::error!(
                    "Failed to delete third party record {}: {:?}",
                    trimmed_id,
                    e
                );
                "Ocurrió un error interno en el servidor.".to_string()
            })?;
        action = "deleted".to_string();
        reason = "El proveedor no tiene transacciones registradas. Se eliminó físicamente de la base de datos.".to_string();
        message = "Proveedor eliminado físicamente.".to_string();
    }

    tx.commit().await.map_err(|e| {
        log::error!("Failed to commit delete transaction: {:?}", e);
        "Ocurrió un error interno en el servidor.".to_string()
    })?;

    Ok(DeleteResult {
        success: true,
        action,
        reason,
        message,
    })
}

// Tauri Command Wrappers
#[tauri::command]
pub async fn list_proveedores(
    app_state: State<'_, AppState>,
    include_inactive: Option<bool>,
) -> Result<Vec<Proveedor>, String> {
    let db = get_db(&app_state).await?;
    perform_list_proveedores(&db, include_inactive).await
}

#[tauri::command]
pub async fn get_proveedor(app_state: State<'_, AppState>, id: String) -> Result<Proveedor, String> {
    let db = get_db(&app_state).await?;
    perform_get_proveedor(&db, id).await
}

#[tauri::command]
pub async fn create_proveedor(
    app_state: State<'_, AppState>,
    input: CreateProveedorInput,
) -> Result<String, String> {
    let db = get_db(&app_state).await?;
    perform_create_proveedor(&db, input).await
}

#[tauri::command]
pub async fn update_proveedor(
    app_state: State<'_, AppState>,
    id: String,
    input: UpdateProveedorInput,
) -> Result<(), String> {
    let db = get_db(&app_state).await?;
    perform_update_proveedor(&db, id, input).await
}

#[tauri::command]
pub async fn delete_proveedor(app_state: State<'_, AppState>, id: String) -> Result<DeleteResult, String> {
    let db = get_db(&app_state).await?;
    perform_delete_proveedor(&db, id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::utils::schema::test_support::{col, table};

    /// Base como la del POS que reportó el error: pv.proveedo sin PROEMA, status,
    /// respfisc ni taxscheme; adm.trc con las columnas básicas.
    fn schemas_sin_proema() -> ProveedorSchemas {
        ProveedorSchemas {
            prov: table(
                "pv",
                "proveedo",
                vec![
                    col("PROCOD", "varchar", false, false, Some(15)),
                    col("PROCON", "varchar", true, true, Some(40)),
                    col("PRONUMDOC", "varchar", false, false, Some(15)),
                    col("PROTIPDOC", "varchar", false, false, Some(1)),
                ],
            ),
            trc: table(
                "adm",
                "trc",
                vec![
                    col("TRCID", "varchar", false, false, Some(20)),
                    col("TRCNOM", "varchar", false, false, Some(200)),
                    col("trcema1", "varchar", true, true, Some(80)),
                    col("TRCNUMDOC", "varchar", false, false, Some(20)),
                ],
            ),
        }
    }

    #[test]
    fn test_select_uses_only_existing_columns() {
        let s = schemas_sin_proema();
        let sql = s.list_sql(false);
        assert!(!sql.contains("PROEMA"), "{}", sql);
        assert!(!sql.contains("status`"), "{}", sql);
        assert!(!sql.contains("respfisc"), "{}", sql);
        assert!(!sql.contains("TRCTEL1"), "{}", sql);
        assert!(!sql.contains("WHERE"), "sin columna status no se filtra: {}", sql);
        assert!(sql.contains("COALESCE(NULLIF(TRIM(CAST(t.`trcema1` AS CHAR)), ''), NULL) AS email"), "{}", sql);
        assert!(sql.contains("'A' AS status"), "{}", sql);
        assert!(sql.contains("NULL AS resp_fisc"), "{}", sql);
        assert!(sql.contains("FROM pv.proveedo p INNER JOIN adm.trc t ON p.`PROCOD` = t.`TRCID`"));

        let get = s.get_sql();
        assert!(get.ends_with("WHERE TRIM(p.`PROCOD`) = ?"), "{}", get);
    }

    #[test]
    fn test_select_with_full_schema_filters_inactive() {
        let mut s = schemas_sin_proema();
        s.prov.columns.push(col("PROEMA", "varchar", true, true, Some(50)));
        s.prov.columns.push(col("status", "varchar", false, true, Some(1)));
        let sql = s.list_sql(false);
        assert!(sql.contains(
            "COALESCE(NULLIF(TRIM(CAST(p.`PROEMA` AS CHAR)), ''), NULLIF(TRIM(CAST(t.`trcema1` AS CHAR)), ''), NULL) AS email"
        ), "{}", sql);
        assert!(sql.contains("WHERE IFNULL(NULLIF(TRIM(CAST(p.`status` AS CHAR)), ''), 'A') = 'A'"), "{}", sql);
        assert!(!s.list_sql(true).contains("WHERE"));
    }

    #[test]
    fn test_soft_delete_sin_status_no_reporta_exito() {
        // Base sin columna `status` (como schemas_sin_proema): no se puede desactivar.
        let s = schemas_sin_proema();
        let err = build_soft_delete(&s.prov, "900120000000001").unwrap_err();
        assert_eq!(err, SOFT_DELETE_SIN_STATUS);

        // Aunque exista PROFECMOD, sin `status` sigue siendo error (antes se "desactivaba" igual).
        let mut s2 = schemas_sin_proema();
        s2.prov.columns.push(col("PROFECMOD", "date", true, false, None));
        assert_eq!(
            build_soft_delete(&s2.prov, "900120000000001").unwrap_err(),
            SOFT_DELETE_SIN_STATUS
        );
    }

    #[test]
    fn test_soft_delete_sql_segun_columnas() {
        // Con `status` y sin PROFECMOD: solo se cambia el estado.
        let mut s = schemas_sin_proema();
        s.prov.columns.push(col("status", "varchar", false, true, Some(1)));
        let q = build_soft_delete(&s.prov, "900120000000001").unwrap();
        assert_eq!(
            q.sql,
            "UPDATE pv.proveedo SET `status` = 'I' WHERE TRIM(`PROCOD`) = ?"
        );
        assert_eq!(q.binds, vec!["900120000000001"]);
        assert_eq!(q.skipped, vec!["PROFECMOD".to_string()]);

        // Esquema completo: estado y fecha de modificación.
        s.prov.columns.push(col("PROFECMOD", "date", true, false, None));
        let q = build_soft_delete(&s.prov, "900120000000001").unwrap();
        assert_eq!(
            q.sql,
            "UPDATE pv.proveedo SET `status` = 'I', `PROFECMOD` = CURDATE() WHERE TRIM(`PROCOD`) = ?"
        );
        assert_eq!(q.binds, vec!["900120000000001"]);
        assert!(q.skipped.is_empty());
    }

    #[test]
    fn test_map_resp_fisc_and_tax_scheme_formatting() {
        assert_eq!(map_resp_fisc(&None), "O-99,");
        assert_eq!(map_resp_fisc(&Some("".to_string())), "O-99,");
        assert_eq!(map_resp_fisc(&Some("   ".to_string())), "O-99,");
        assert_eq!(map_resp_fisc(&Some("O-99".to_string())), "O-99,");
        assert_eq!(map_resp_fisc(&Some("O-99,".to_string())), "O-99,");
        assert_eq!(map_resp_fisc(&Some("O-48,O-13".to_string())), "O-48,O-13,");
        assert_eq!(map_resp_fisc(&Some("O-48,O-13,".to_string())), "O-48,O-13,");

        assert_eq!(map_tax_scheme(&None), "ZZ,");
        assert_eq!(map_tax_scheme(&Some("".to_string())), "ZZ,");
        assert_eq!(map_tax_scheme(&Some("   ".to_string())), "ZZ,");
        assert_eq!(map_tax_scheme(&Some("ZZ".to_string())), "ZZ,");
        assert_eq!(map_tax_scheme(&Some("ZZ,".to_string())), "ZZ,");
        assert_eq!(map_tax_scheme(&Some("01".to_string())), "01,");
        assert_eq!(map_tax_scheme(&Some("01,".to_string())), "01,");
    }

    #[tokio::test]
    async fn test_list_and_get_proveedores() {
        let db_state = db::create_pools()
            .await
            .expect("Failed to initialize pools");

        // List active suppliers
        let list = perform_list_proveedores(&db_state, Some(false))
            .await
            .unwrap();
        assert!(!list.is_empty(), "Supplier list should not be empty");

        // The active list should only contain status 'A'
        for p in &list {
            assert_eq!(p.status, "A");
        }

        // Get existing supplier details
        let prov_id = "900120000000001".to_string();
        let prov = perform_get_proveedor(&db_state, prov_id).await.unwrap();
        assert_eq!(prov.nombre, "PROVEEDOR CON COMPRAS S.A.S.");
        assert_eq!(prov.num_doc, "900123456");

        // Attempt to get non-existent supplier
        let err = perform_get_proveedor(&db_state, "NON_EXISTENT".to_string())
            .await
            .unwrap_err();
        assert_eq!(err, "Proveedor no encontrado");
    }

    #[tokio::test]
    async fn test_crud_proveedor_lifecycle() {
        let db_state = db::create_pools()
            .await
            .expect("Failed to initialize pools");

        // Generate unique doc number to avoid collision
        let rand_num: u64 = chrono::Utc::now().timestamp_millis() as u64 % 100000;
        let test_doc = format!("9999{}", rand_num);

        let input = CreateProveedorInput {
            num_doc: test_doc.clone(),
            tipo_doc: "N".to_string(),
            nombre: "PROVEEDOR TEST DE INTEGRACION".to_string(),
            apellido: Some("LTDA".to_string()),
            telefono1: Some("333-1111".to_string()),
            telefono2: None,
            email: Some("test_integration@recicladora.com".to_string()),
            contacto: Some("TEST CONTACTO".to_string()),
            direccion1: Some("Calle Falsa 123".to_string()),
            ciudad: Some("Tunja".to_string()),
            departamento: Some("Boyacá".to_string()),
            resp_fisc: None,
            tax_scheme: None,
        };

        // 1. Create supplier
        let created_id = perform_create_proveedor(&db_state, input).await.unwrap();
        assert!(!created_id.is_empty(), "Returned ID should not be empty");
        let expected_prefix = &test_doc[0..5];
        assert!(
            created_id.starts_with(expected_prefix),
            "ID does not start with expected prefix"
        );

        // Direct database verification of flags and types
        let (raw_procod, raw_pronumdoc, raw_protipdoc, _raw_empid, raw_impno, raw_proplaent): (String, String, String, String, u64, f64) = sqlx::query_as(
            "SELECT PROCOD, PRONUMDOC, PROTIPDOC, EMPID, CAST(PROIMPNO AS UNSIGNED), PROPLAENT FROM pv.proveedo WHERE TRIM(PROCOD) = ?"
        )
        .bind(&created_id)
        .fetch_one(&db_state.write_pool)
        .await
        .unwrap();

        assert_eq!(raw_procod, created_id);
        assert_eq!(raw_pronumdoc, test_doc);
        assert_eq!(raw_protipdoc, "N");
        assert_eq!(raw_impno, 1);
        assert_eq!(raw_proplaent, 1.0);

        let (trc_nat, trc_numdoc): (String, String) = sqlx::query_as(
            "SELECT TRCNAT, TRCNUMDOC FROM adm.trc WHERE TRIM(TRCID) = ?"
        )
        .bind(&created_id)
        .fetch_one(&db_state.write_pool)
        .await
        .unwrap();

        assert_eq!(trc_nat, "J");
        assert_eq!(trc_numdoc, test_doc);

        // 2. Fetch and verify
        let fetched = perform_get_proveedor(&db_state, created_id.clone())
            .await
            .unwrap();
        assert_eq!(fetched.nombre, "PROVEEDOR TEST DE INTEGRACION");
        assert_eq!(fetched.apellido.as_deref(), Some("LTDA"));
        assert_eq!(
            fetched.email.as_deref(),
            Some("test_integration@recicladora.com")
        );
        assert_eq!(fetched.contacto.as_deref(), Some("TEST CONTACTO"));

        // 3. Duplicate check validation
        let duplicate_input = CreateProveedorInput {
            num_doc: test_doc.clone(),
            tipo_doc: "N".to_string(),
            nombre: "OTRO NOMBRE".to_string(),
            apellido: None,
            telefono1: None,
            telefono2: None,
            email: Some("dup@test.com".to_string()),
            contacto: None,
            direccion1: None,
            ciudad: None,
            departamento: None,
            resp_fisc: None,
            tax_scheme: None,
        };
        let dup_err = perform_create_proveedor(&db_state, duplicate_input)
            .await
            .unwrap_err();
        assert_eq!(
            dup_err,
            "Ya existe un proveedor con este número de documento."
        );

        // 4. Update fields including resp_fisc and tax_scheme
        let update_input = UpdateProveedorInput {
            nombre: "PROVEEDOR TEST MODIFICADO".to_string(),
            apellido: Some("S.A.".to_string()),
            telefono1: Some("444-2222".to_string()),
            telefono2: Some("555-3333".to_string()),
            email: Some("mod@recicladora.com".to_string()),
            contacto: Some("CONTACTO MOD".to_string()),
            direccion1: Some("Diagonal 45 # 10-20".to_string()),
            ciudad: Some("Duitama".to_string()),
            departamento: Some("Boyacá".to_string()),
            status: Some("A".to_string()),
            resp_fisc: Some("O-48".to_string()),
            tax_scheme: Some("01".to_string()),
        };
        perform_update_proveedor(&db_state, created_id.clone(), update_input)
            .await
            .unwrap();

        // Verify update
        let fetched_updated = perform_get_proveedor(&db_state, created_id.clone())
            .await
            .unwrap();
        assert_eq!(fetched_updated.nombre, "PROVEEDOR TEST MODIFICADO");
        assert_eq!(fetched_updated.apellido.as_deref(), Some("S.A."));
        assert_eq!(fetched_updated.telefono1.as_deref(), Some("444-2222"));
        assert_eq!(fetched_updated.telefono2.as_deref(), Some("555-3333"));
        assert_eq!(
            fetched_updated.email.as_deref(),
            Some("mod@recicladora.com")
        );
        assert_eq!(fetched_updated.contacto.as_deref(), Some("CONTACTO MOD"));
        assert_eq!(
            fetched_updated.direccion1.as_deref(),
            Some("DIAGONAL 45 # 10-20")
        );
        assert_eq!(fetched_updated.ciudad.as_deref(), Some("DUITAMA"));

        // 5. Delete (hard delete because no purchases)
        let del_res = perform_delete_proveedor(&db_state, created_id.clone())
            .await
            .unwrap();
        assert!(del_res.success);
        assert_eq!(del_res.action, "deleted");
        assert!(del_res.reason.contains("Se eliminó físicamente"));

        // Verify it no longer exists
        let fetch_err = perform_get_proveedor(&db_state, created_id.clone())
            .await
            .unwrap_err();
        assert_eq!(fetch_err, "Proveedor no encontrado");
    }

    #[tokio::test]
    async fn test_secure_delete_soft_delete() {
        let db_state = db::create_pools()
            .await
            .expect("Failed to initialize pools");

        let prov_id = "900120000000001".to_string();

        // La prueba se adapta a la estructura real de la base conectada.
        let schemas = load_proveedor_schemas(&db_state.write_pool).await.unwrap();
        if !schemas.prov.has("status") {
            // Sin columna de estado no hay forma de desactivar: debe devolver error,
            // nunca un "deactivated" falso, y el proveedor debe seguir existiendo.
            let err = perform_delete_proveedor(&db_state, prov_id.clone())
                .await
                .unwrap_err();
            assert_eq!(err, SOFT_DELETE_SIN_STATUS);

            let still = perform_get_proveedor(&db_state, prov_id.clone())
                .await
                .unwrap();
            assert_eq!(still.nombre, "PROVEEDOR CON COMPRAS S.A.S.");
            return;
        }

        sqlx::query("UPDATE pv.proveedo SET status = 'A' WHERE TRIM(PROCOD) = ?")
            .bind(&prov_id)
            .execute(&db_state.write_pool)
            .await
            .ok();

        let before_del = perform_get_proveedor(&db_state, prov_id.clone())
            .await
            .unwrap();
        assert_eq!(before_del.status, "A");

        let del_res = perform_delete_proveedor(&db_state, prov_id.clone())
            .await
            .unwrap();
        assert!(del_res.success);
        assert_eq!(del_res.action, "deactivated");
        assert!(del_res.reason.contains("desactivó el registro"));

        let after_del = perform_get_proveedor(&db_state, prov_id.clone())
            .await
            .unwrap();
        assert_eq!(after_del.status, "I");

        let restore_input = UpdateProveedorInput {
            nombre: after_del.nombre,
            apellido: after_del.apellido,
            telefono1: after_del.telefono1,
            telefono2: after_del.telefono2,
            email: after_del.email,
            contacto: after_del.contacto,
            direccion1: after_del.direccion1,
            ciudad: after_del.ciudad,
            departamento: after_del.departamento,
            status: Some("A".to_string()),
            resp_fisc: None,
            tax_scheme: None,
        };
        perform_update_proveedor(&db_state, prov_id.clone(), restore_input)
            .await
            .unwrap();
    }
}
