use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Connection, SqliteConnection};

use crate::commands::auth::{hash_password, verify_password};

pub type DbPool = sqlx::SqlitePool;

fn db_path() -> Result<PathBuf, sqlx::Error> {
    // Windows RoamingAppData may be redirected to a network profile. Business
    // data must live in LocalAppData so normal ERP operation remains offline.
    let data_dir = dirs::data_local_dir().ok_or(sqlx::Error::Configuration(
        "Unable to resolve local application data directory".into(),
    ))?;
    let app_dir = data_dir.join("Hesabak ERP");
    fs::create_dir_all(&app_dir).map_err(sqlx::Error::Io)?;
    Ok(app_dir.join("hesabak.db"))
}

fn legacy_db_path() -> Result<PathBuf, sqlx::Error> {
    // One-time migration source for previous releases that used RoamingAppData.
    let data_dir = dirs::data_dir().ok_or(sqlx::Error::Configuration(
        "Unable to resolve legacy application data directory".into(),
    ))?;
    Ok(data_dir.join("Hesabak ERP").join("hesabak.db"))
}

pub fn database_file_path() -> Result<PathBuf, sqlx::Error> {
    db_path()
}

pub async fn init_db() -> Result<DbPool, sqlx::Error> {
    let path = db_path()?;
    let legacy_path = legacy_db_path()?;

    // Migrate the old RoamingAppData DB before SQLx can create a new local file.
    // Any migration/read error stops startup instead of opening a blank database.
    prepare_local_database_at(&path, &legacy_path).await?;

    match initialize_pool(&path).await {
        Ok(pool) => {
            write_storage_marker(&path).map_err(sqlx::Error::Io)?;
            Ok(pool)
        }
        Err(error) => {
            if path.exists() {
                match backup_database_files(&path) {
                    Ok(backup) => {
                        eprintln!(
                            "Database at {:?} failed to initialize ({error}); preserved a backup at {:?}.",
                            path, backup
                        );
                        return Err(error);
                    }
                    Err(backup_error) => {
                        eprintln!(
                            "Database at {:?} failed to initialize ({error}) and could not be backed up ({backup_error}); leaving it untouched.",
                            path
                        );
                        return Err(error);
                    }
                }
            }
            Err(error)
        }
    }
}
/// Renames the database file and its sidecars to a timestamped backup so a failed
/// initialization never destroys existing data. Returns the backup path of the main
/// database file on success.
fn storage_marker_path(database_path: &Path) -> PathBuf {
    database_path.parent().unwrap_or_else(|| Path::new("."))
        .join(".hesabak-local-storage-v1")
}

fn file_exists(path: &Path) -> Result<bool, io::Error> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Ok(_) => Err(io::Error::new(io::ErrorKind::InvalidData,
            format!("Expected a file at {}", path.display()))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn write_storage_marker(database_path: &Path) -> Result<(), io::Error> {
    let marker = storage_marker_path(database_path);
    if file_exists(&marker)? { return Ok(()); }
    let temporary = marker.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&temporary, b"Hesabak local SQLite storage initialized; do not fall back to roaming storage.\n")?;
    match fs::rename(&temporary, &marker) {
        Ok(()) => Ok(()),
        Err(_error) if file_exists(&marker).unwrap_or(false) => {
            let _ = fs::remove_file(&temporary);
            Ok(())
        }
        Err(error) => {
            let _ = fs::remove_file(&temporary);
            Err(error)
        }
    }
}

async fn prepare_local_database_at(local_path: &Path, legacy_path: &Path) -> Result<(), sqlx::Error> {
    if file_exists(local_path).map_err(sqlx::Error::Io)? {
        // Existing local data always wins. The marker prevents fallback to stale
        // roaming data if this database is later moved, damaged, or removed.
        write_storage_marker(local_path).map_err(sqlx::Error::Io)?;
        return Ok(());
    }

    let marker = storage_marker_path(local_path);
    if file_exists(&marker).map_err(sqlx::Error::Io)? {
        return Err(sqlx::Error::Configuration(
            io::Error::new(io::ErrorKind::NotFound,
                format!("Hesabak local storage was initialized before, but its database is missing at {}. Refusing to create an empty replacement.",
                    local_path.display())).into()));
    }

    if local_path != legacy_path && file_exists(legacy_path).map_err(sqlx::Error::Io)? {
        migrate_legacy_database(legacy_path, local_path).await?;
        write_storage_marker(local_path).map_err(sqlx::Error::Io)?;
        eprintln!("Previous Hesabak SQLite database migrated to local storage: {:?}", local_path);
    }
    Ok(())
}

async fn migrate_legacy_database(legacy_path: &Path, local_path: &Path) -> Result<(), sqlx::Error> {
    let parent = local_path.parent().ok_or_else(|| {
        sqlx::Error::Configuration("Local database path has no parent directory".into())
    })?;
    fs::create_dir_all(parent).map_err(sqlx::Error::Io)?;

    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos()).unwrap_or(0);
    let temporary_path = parent.join(format!("hesabak-migration-{}-{nonce}.sqlite", std::process::id()));

    let source_options = SqliteConnectOptions::new()
        .filename(legacy_path).read_only(true).create_if_missing(false)
        .busy_timeout(Duration::from_secs(10));
    let mut source = SqliteConnection::connect_with(&source_options).await?;

    // VACUUM INTO copies a consistent SQLite snapshot, including committed WAL
    // transactions, without replacing or deleting the original roaming database.
    let destination = temporary_path.to_string_lossy().into_owned();
    if let Err(error) = sqlx::query("VACUUM INTO ?").bind(destination)
        .execute(&mut source).await {
        let _ = source.close().await;
        let _ = fs::remove_file(&temporary_path);
        return Err(error);
    }
    source.close().await?;

    let verify_options = SqliteConnectOptions::new()
        .filename(&temporary_path).read_only(true).create_if_missing(false)
        .busy_timeout(Duration::from_secs(10));
    let mut verification = match SqliteConnection::connect_with(&verify_options).await {
        Ok(connection) => connection,
        Err(error) => {
            let _ = fs::remove_file(&temporary_path);
            return Err(error);
        }
    };
    let integrity: String = sqlx::query_scalar("PRAGMA quick_check(1)")
        .fetch_one(&mut verification).await?;
    let users_table: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='users'")
        .fetch_one(&mut verification).await?;
    verification.close().await?;

    if integrity != "ok" || users_table != 1 {
        let _ = fs::remove_file(&temporary_path);
        return Err(sqlx::Error::Configuration(
            io::Error::new(io::ErrorKind::InvalidData,
                format!("Legacy SQLite migration failed verification (quick_check={integrity}, users_table={users_table}); source data was preserved.")).into()));
    }

    // Same-directory rename is atomic. If another process won the race, do not
    // overwrite its initialized database.
    if file_exists(local_path).map_err(sqlx::Error::Io)? {
        let _ = fs::remove_file(&temporary_path);
        return Ok(());
    }
    if let Err(error) = fs::rename(&temporary_path, local_path) {
        let _ = fs::remove_file(&temporary_path);
        return Err(sqlx::Error::Io(error));
    }
    Ok(())
}

fn backup_database_files(path: &PathBuf) -> Result<PathBuf, io::Error> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let backup_path = sidecar_path(path, &format!("corrupt-{timestamp}"));
    fs::rename(path, &backup_path)?;

    // Best-effort for the sidecars: they are only valid alongside the main file, so
    // failing to move them is not fatal once the main file is safely renamed.
    for suffix in ["wal", "shm", "journal"] {
        let sidecar = sidecar_path(path, suffix);
        if sidecar.exists() {
            let _ = fs::rename(&sidecar, sidecar_path(&backup_path, suffix));
        }
    }

    Ok(backup_path)
}

/// Builds a sibling path by appending `-<suffix>` to the file name (e.g. `hesabak.db-wal`).
fn sidecar_path(path: &PathBuf, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("hesabak.db")
        .to_owned();
    name.push('-');
    name.push_str(suffix);

    match path.parent() {
        Some(parent) => parent.join(name),
        None => PathBuf::from(name),
    }
}

async fn initialize_pool(path: &PathBuf) -> Result<DbPool, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(Duration::from_secs(5))
        .pragma("cache_size", "-64000")
        .pragma("temp_store", "MEMORY");

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./src/db/migrations").run(&pool).await?;
    ensure_default_users(&pool).await?;

    Ok(pool)
}

async fn insert_default_user(
    pool: &DbPool,
    name: &str,
    username: &str,
    role: &str,
) -> Result<(), sqlx::Error> {
    let password_hash = hash_password("123456")
        .map_err(|error| sqlx::Error::Io(io::Error::new(io::ErrorKind::Other, error.message_en)))?;

    sqlx::query(
        r#"
        INSERT INTO users (name, username, password_hash, role, is_active, must_change_password)
        VALUES (?, ?, ?, ?, 1, 1)
        "#,
    )
    .bind(name)
    .bind(username)
    .bind(password_hash)
    .bind(role)
    .execute(pool)
    .await?;

    Ok(())
}

async fn ensure_default_users(pool: &DbPool) -> Result<(), sqlx::Error> {
    let (user_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await?;

    if user_count == 0 {
        insert_default_user(pool, "المدير", "admin", "admin").await?;
        insert_default_user(pool, "الكاشير", "cashier", "cashier").await?;
        insert_default_user(pool, "المحاسب", "accountant", "accountant").await?;
        println!("Default accounts created. Each account must change password after first sign-in.");
        return Ok(());
    }

    // Upgrade the original pre-release bootstrap account only when it still
    // has its untouched generated password. Never overwrite a password that
    // an owner has already changed.
    if user_count == 1 {
        let legacy_admin: Option<(i64, String)> = sqlx::query_as(
            "SELECT id, password_hash FROM users WHERE username = 'admin' AND role = 'admin'",
        )
        .fetch_optional(pool)
        .await?;

        if let Some((admin_id, password_hash)) = legacy_admin {
            if verify_password("admin123", &password_hash) {
                let new_hash = hash_password("123456")
                    .map_err(|error| sqlx::Error::Io(io::Error::new(io::ErrorKind::Other, error.message_en)))?;
                sqlx::query(
                    "UPDATE users SET password_hash = ?, must_change_password = 1 WHERE id = ?",
                )
                .bind(new_hash)
                .bind(admin_id)
                .execute(pool)
                .await?;

                insert_default_user(pool, "الكاشير", "cashier", "cashier").await?;
                insert_default_user(pool, "المحاسب", "accountant", "accountant").await?;
                println!("Legacy untouched bootstrap credentials upgraded to the new default accounts.");
            }
        }
    }

    Ok(())
}

pub async fn get_pool() -> DbPool {
    init_db()
        .await
        .expect("failed to initialize SQLite database")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn init_db_creates_wal_database() {
        let test_data_home = std::env::temp_dir().join(format!(
            "hesabak-test-data-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system time should be valid")
                .as_nanos()
        ));
        std::fs::create_dir_all(&test_data_home).expect("temp data dir should be writable");
        std::env::set_var("XDG_DATA_HOME", &test_data_home);

        let path = db_path().expect("db path should resolve");
        let pool = init_db().await.expect("db should initialize");

        let (journal_mode,): (String,) = sqlx::query_as("PRAGMA journal_mode;")
            .fetch_one(&pool)
            .await
            .expect("should read journal mode");

        assert_eq!(journal_mode, "wal");
        assert!(path.exists(), "database file should exist at {:?}", path);

        let (user_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
            .fetch_one(&pool)
            .await
            .expect("default users should be created");
        assert_eq!(user_count, 3);

        let admin: (String, i64) = sqlx::query_as(
            "SELECT password_hash, must_change_password FROM users WHERE username = 'admin'",
        )
        .fetch_one(&pool)
        .await
        .expect("default admin should exist");
        assert!(verify_password("123456", &admin.0));
        assert_eq!(admin.1, 1);
    }

    #[tokio::test]
    async fn migrates_roaming_database_with_wal_rows_and_preserves_source() {
        let root = std::env::temp_dir().join(format!(
            "hesabak-local-migration-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        let roaming = root.join("roaming");
        let local = root.join("local");
        fs::create_dir_all(&roaming).unwrap();
        fs::create_dir_all(&local).unwrap();
        let legacy = roaming.join("hesabak.db");
        let target = local.join("hesabak.db");

        let options = SqliteConnectOptions::new().filename(&legacy)
            .create_if_missing(true).journal_mode(SqliteJournalMode::Wal);
        let source = SqlitePoolOptions::new().max_connections(1)
            .connect_with(options).await.unwrap();
        sqlx::query("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL)")
            .execute(&source).await.unwrap();
        sqlx::query("INSERT INTO users (id, name) VALUES (1, 'local-test'), (2, 'wal-row')")
            .execute(&source).await.unwrap();

        prepare_local_database_at(&target, &legacy).await.unwrap();
        assert!(legacy.is_file(), "legacy source must remain untouched");
        assert!(target.is_file(), "local database copy must exist");
        assert!(storage_marker_path(&target).is_file());

        let target_options = SqliteConnectOptions::new().filename(&target)
            .read_only(true).create_if_missing(false);
        let migrated = SqlitePoolOptions::new().max_connections(1)
            .connect_with(target_options).await.unwrap();
        let (rows,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
            .fetch_one(&migrated).await.unwrap();
        let (wal_row,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE name='wal-row'")
            .fetch_one(&migrated).await.unwrap();
        assert_eq!(rows, 2);
        assert_eq!(wal_row, 1);
        source.close().await.unwrap();
        migrated.close().await.unwrap();
    }

    #[tokio::test]
    async fn missing_local_database_with_marker_fails_closed() {
        let root = std::env::temp_dir().join(format!(
            "hesabak-local-marker-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        let local = root.join("local");
        let roaming = root.join("roaming");
        fs::create_dir_all(&local).unwrap();
        fs::create_dir_all(&roaming).unwrap();
        let target = local.join("hesabak.db");
        let legacy = roaming.join("hesabak.db");
        fs::write(&legacy, b"legacy-accounting-database").unwrap();
        fs::write(storage_marker_path(&target), b"initialized").unwrap();

        let result = prepare_local_database_at(&target, &legacy).await;
        assert!(result.is_err(), "must not create a blank DB or fall back to stale roaming data");
        assert!(!target.exists());
        assert!(legacy.is_file(), "legacy DB must remain untouched");
    }

    #[tokio::test]
    async fn upgrades_untouched_legacy_admin_and_adds_role_accounts() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory database should open");
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .expect("migrations should run");

        let old_hash = hash_password("admin123").expect("legacy password should hash");
        sqlx::query(
            "INSERT INTO users (name, username, password_hash, role, is_active) VALUES ('المدير', 'admin', ?, 'admin', 1)",
        )
        .bind(old_hash)
        .execute(&pool)
        .await
        .expect("legacy admin should be created");

        ensure_default_users(&pool)
            .await
            .expect("legacy default credentials should be upgraded");

        let (admin_hash, must_change): (String, i64) = sqlx::query_as(
            "SELECT password_hash, must_change_password FROM users WHERE username = 'admin'",
        )
        .fetch_one(&pool)
        .await
        .expect("admin should remain available");
        assert!(verify_password("123456", &admin_hash));
        assert_eq!(must_change, 1);

        let (user_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
            .fetch_one(&pool)
            .await
            .expect("seeded user count should be readable");
        assert_eq!(user_count, 3);
    }

    #[test]
    fn backup_database_files_preserves_data_instead_of_deleting() {
        let dir = std::env::temp_dir().join(format!(
            "safqah-backup-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system time should be valid")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir should be writable");

        let db = dir.join("hesabak.db");
        let payload = b"precious financial history";
        std::fs::write(&db, payload).expect("should write fake db");
        std::fs::write(sidecar_path(&db, "wal"), b"wal").expect("should write wal");

        let backup = backup_database_files(&db).expect("backup should succeed");

        // The original must be gone *because it was moved*, never silently destroyed.
        assert!(!db.exists(), "original db should be renamed away");
        assert!(backup.exists(), "backup should exist at {:?}", backup);
        assert_eq!(
            std::fs::read(&backup).expect("backup should be readable"),
            payload,
            "backed-up data must be byte-for-byte preserved"
        );
        assert!(
            sidecar_path(&backup, "wal").exists(),
            "wal sidecar should be moved alongside the backup"
        );
    }
}
