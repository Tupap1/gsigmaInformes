use crate::config::AppConfig;
use sqlx::{
    mysql::{MySqlConnectOptions, MySqlPoolOptions, MySqlSslMode},
    MySqlPool,
};
use std::env;
use std::sync::atomic::AtomicBool;
use tokio::sync::RwLock;

#[derive(Clone)]
pub struct AppDb {
    pub read_pool: MySqlPool,
    pub write_pool: MySqlPool,
}

/// Estado global de la aplicación que soporta "Modo Inicialización".
/// Al iniciar sin config.json, `db` es None y `configured` es false.
/// Tras ejecutar setup_db_connection, se llenan los pools y el flag cambia.
pub struct AppState {
    pub db: RwLock<Option<AppDb>>,
    pub configured: AtomicBool,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            db: RwLock::new(None),
            configured: AtomicBool::new(false),
        }
    }

    pub fn with_db(db: AppDb) -> Self {
        Self {
            db: RwLock::new(Some(db)),
            configured: AtomicBool::new(true),
        }
    }
}

/// Extrae el AppDb del AppState, retornando un error claro si no está configurado.
pub async fn get_db(state: &AppState) -> Result<AppDb, String> {
    state
        .db
        .read()
        .await
        .clone()
        .ok_or_else(|| {
            "La aplicación no está configurada. Complete el asistente de configuración inicial."
                .to_string()
        })
}

/// Opciones de conexión de los pools de la aplicación (lectura y escritura).
///
/// - `ssl_mode(Disabled)`: compatibilidad con el MySQL 5.5 del POS.
/// - `timezone(None)`: sqlx 0.8 ejecuta por defecto `SET time_zone='+00:00'` al abrir
///   cada conexión. La app escribe fechas con `CURDATE()` (`adm.trc.TRCULTMOD`,
///   `pv.proveedo.PROFECMOD`) y el POS usa la zona horaria del servidor (Colombia,
///   UTC-5): en UTC, lo creado o editado entre las 19:00 y las 23:59 quedaría con la
///   fecha del día siguiente. Con `None` sqlx no envía `time_zone` y la sesión usa
///   `@@global.time_zone` del servidor, igual que el POS.
///
///   La app no codifica ni decodifica `TIMESTAMP` con `chrono::DateTime<Utc>` (lo
///   único que sqlx asume en UTC); los informes filtran columnas `DATE` con fechas
///   en texto, que no dependen de la zona horaria de la sesión.
fn connect_options(host: &str, port: u16, user: &str, password: &str) -> MySqlConnectOptions {
    MySqlConnectOptions::new()
        .host(host)
        .port(port)
        .username(user)
        .password(password)
        .ssl_mode(MySqlSslMode::Disabled)
        .timezone(None)
}

/// Crea los pools de conexión a partir de un AppConfig (post-setup).
pub async fn create_pools_from_config(config: &AppConfig) -> Result<AppDb, sqlx::Error> {
    let read_pool = MySqlPoolOptions::new()
        .max_connections(5)
        .connect_with(connect_options(
            &config.host,
            config.port,
            &config.read_user,
            &config.read_password,
        ))
        .await?;

    let write_pool = MySqlPoolOptions::new()
        .max_connections(5)
        .connect_with(connect_options(
            &config.host,
            config.port,
            &config.write_user,
            &config.write_password,
        ))
        .await?;

    Ok(AppDb {
        read_pool,
        write_pool,
    })
}

pub fn load_env() {
    let prefer_test = cfg!(test) || env::var("NODE_ENV").map(|v| v == "test").unwrap_or(false);
    let primary_file = if prefer_test { ".env.test" } else { ".env" };
    let secondary_file = if prefer_test { ".env" } else { ".env.test" };

    if let Ok(current_dir) = env::current_dir() {
        let mut dir = current_dir;
        loop {
            let primary_path = dir.join(primary_file);
            if primary_path.exists() {
                dotenvy::from_path(&primary_path).ok();
                println!("Loaded env from: {:?}", primary_path);
                return;
            }
            let secondary_path = dir.join(secondary_file);
            if secondary_path.exists() {
                dotenvy::from_path(&secondary_path).ok();
                println!("Loaded env from: {:?}", secondary_path);
                return;
            }
            if !dir.pop() {
                break;
            }
        }
    }
    // Fallback
    let _ = dotenvy::dotenv();
}

pub async fn create_pools() -> Result<AppDb, sqlx::Error> {
    load_env();

    let host = env::var("DB_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = env::var("DB_PORT").unwrap_or_else(|_| "3306".to_string());

    let read_user = env::var("DB_READ_USER").expect("DB_READ_USER must be set");
    let read_password = env::var("DB_READ_PASSWORD").expect("DB_READ_PASSWORD must be set");

    let write_user = env::var("DB_WRITE_USER").expect("DB_WRITE_USER must be set");
    let write_password = env::var("DB_WRITE_PASSWORD").expect("DB_WRITE_PASSWORD must be set");

    let port: u16 = port
        .parse()
        .map_err(|e| sqlx::Error::Configuration(Box::new(e)))?;

    println!(
        "Connecting to Read Pool using URL: mysql://{}@{}:{}/",
        read_user, host, port
    );
    let read_pool = MySqlPoolOptions::new()
        .max_connections(5)
        .connect_with(connect_options(&host, port, &read_user, &read_password))
        .await?;

    println!(
        "Connecting to Write Pool using URL: mysql://{}@{}:{}/",
        write_user, host, port
    );
    let write_pool = MySqlPoolOptions::new()
        .max_connections(5)
        .connect_with(connect_options(&host, port, &write_user, &write_password))
        .await?;

    Ok(AppDb {
        read_pool,
        write_pool,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::{Connection, MySqlConnection};

    /// Zona horaria de la sesión y del servidor, en una conexión dada.
    async fn session_and_global_tz(conn: &mut MySqlConnection) -> (String, String) {
        sqlx::query_as("SELECT @@session.time_zone, @@global.time_zone")
            .fetch_one(conn)
            .await
            .expect("Failed to read time zone variables")
    }

    async fn curdate(conn: &mut MySqlConnection) -> String {
        sqlx::query_scalar("SELECT CAST(CURDATE() AS CHAR)")
            .fetch_one(conn)
            .await
            .expect("Failed to read CURDATE()")
    }

    /// Desfase de `NOW()` respecto a UTC, en segundos. A diferencia de `CURDATE()`,
    /// distingue la zona horaria a cualquier hora del día (si el servidor no está en UTC).
    async fn utc_offset_seconds(conn: &mut MySqlConnection) -> i64 {
        sqlx::query_scalar("SELECT CAST(TIME_TO_SEC(TIMEDIFF(NOW(), UTC_TIMESTAMP())) AS SIGNED)")
            .fetch_one(conn)
            .await
            .expect("Failed to read UTC offset")
    }

    async fn assert_pool_uses_server_time_zone(
        pool: &MySqlPool,
        label: &str,
        reference: &mut MySqlConnection,
    ) {
        let mut conn = pool.acquire().await.expect("Failed to acquire connection");

        let (session_tz, global_tz) = session_and_global_tz(&mut conn).await;
        println!("{label}: @@session.time_zone = {session_tz}, @@global.time_zone = {global_tz}");
        assert_eq!(
            session_tz, global_tz,
            "{label}: la sesión debe usar la zona horaria del servidor, no la UTC de sqlx"
        );

        // Acotar CURDATE() del pool entre dos lecturas de la referencia evita un
        // falso fallo si la prueba cruza la medianoche.
        let date_before = curdate(reference).await;
        let pool_date = curdate(&mut conn).await;
        let date_after = curdate(reference).await;
        println!("{label}: CURDATE() = {pool_date} (referencia: {date_before})");
        assert!(
            pool_date == date_before || pool_date == date_after,
            "{label}: CURDATE() del pool ({pool_date}) difiere del de la sesión con la zona \
             del servidor ({date_before})"
        );

        assert_eq!(
            utc_offset_seconds(&mut conn).await,
            utc_offset_seconds(reference).await,
            "{label}: NOW() del pool tiene un desfase respecto a UTC distinto al del servidor"
        );
    }

    /// Cubre los dos constructores de pools: `create_pools` (variables de entorno) y
    /// `create_pools_from_config` (config.json), con las mismas credenciales de prueba.
    #[tokio::test]
    async fn test_pools_use_server_time_zone() {
        let db = create_pools().await.expect("Failed to create pools");

        let host = env::var("DB_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
        let port: u16 = env::var("DB_PORT")
            .unwrap_or_else(|_| "3306".to_string())
            .parse()
            .expect("DB_PORT must be a valid port");
        let config = AppConfig {
            host: host.clone(),
            port,
            read_user: env::var("DB_READ_USER").expect("DB_READ_USER must be set"),
            read_password: env::var("DB_READ_PASSWORD").expect("DB_READ_PASSWORD must be set"),
            write_user: env::var("DB_WRITE_USER").expect("DB_WRITE_USER must be set"),
            write_password: env::var("DB_WRITE_PASSWORD").expect("DB_WRITE_PASSWORD must be set"),
        };
        let db_from_config = create_pools_from_config(&config)
            .await
            .expect("Failed to create pools from config");

        // Conexión de referencia independiente de `connect_options`: opciones por
        // defecto de sqlx (que fijan time_zone='+00:00') y luego, de forma explícita,
        // la zona horaria global del servidor.
        let reference_options = MySqlConnectOptions::new()
            .host(&host)
            .port(port)
            .username(&config.read_user)
            .password(&config.read_password)
            .ssl_mode(MySqlSslMode::Disabled);
        let mut reference = MySqlConnection::connect_with(&reference_options)
            .await
            .expect("Failed to open reference connection");
        sqlx::query("SET time_zone = @@global.time_zone")
            .execute(&mut reference)
            .await
            .expect("Failed to set reference time zone");
        let (ref_session_tz, ref_global_tz) = session_and_global_tz(&mut reference).await;
        assert_eq!(ref_session_tz, ref_global_tz);

        assert_pool_uses_server_time_zone(&db.read_pool, "read_pool", &mut reference).await;
        assert_pool_uses_server_time_zone(&db.write_pool, "write_pool", &mut reference).await;
        assert_pool_uses_server_time_zone(
            &db_from_config.read_pool,
            "read_pool (config)",
            &mut reference,
        )
        .await;
        assert_pool_uses_server_time_zone(
            &db_from_config.write_pool,
            "write_pool (config)",
            &mut reference,
        )
        .await;

        reference.close().await.ok();
    }

    #[tokio::test]
    async fn test_pools() {
        let db = create_pools().await.expect("Failed to create pools");

        // Test read pool with SELECT 1
        let read_row: i32 = sqlx::query_scalar("SELECT 1")
            .fetch_one(&db.read_pool)
            .await
            .expect("Failed to query read pool");
        assert_eq!(read_row, 1);
        println!("Read pool query successful: {}", read_row);

        // Test write pool with SELECT 1
        let write_row: i32 = sqlx::query_scalar("SELECT 1")
            .fetch_one(&db.write_pool)
            .await
            .expect("Failed to query write pool");
        assert_eq!(write_row, 1);
        println!("Write pool query successful: {}", write_row);
    }
}
