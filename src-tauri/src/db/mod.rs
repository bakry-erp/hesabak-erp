use std::{
    fs, io,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

use crate::commands::auth::{hash_password, verify_password};

pub type DbPool = sqlx::SqlitePool;

fn db_path() -> Result<PathBuf, sqlx::Error> {
    let data_dir = dirs::data_dir().ok_or(sqlx::Error::Configuration(
        "Unable to resolve app data directory".into(),
    ))?;
    let app_dir = data_dir.join("Hesabak ERP");
    fs::create_dir_all(&app_dir).map_err(sqlx::Error::Io)?;
    Ok(app_dir.join("hesabak.db"))
}

pub fn database_file_path() -> Result<PathBuf, sqlx::Error> {
    db_path()
}

pub async fn init_db() -> Result<DbPool, sqlx::Error> {
    let path = db_path()?;

    match initialize_pool(&path).await {
        Ok(pool) => Ok(pool),
        Err(error) => {
            if path.exists() {
                // The database file exists but could not be opened/migrated. NEVER
                // delete it — for an accounting app that would silently destroy the
                // user's financial history. Instead, move it (and its WAL/SHM/journal
                // sidecars) aside to a timestamped `.corrupt-<ts>` backup so the data
                // can be recovered manually, then start fresh. If we cannot move it
                // safely, surface the original error rather than risk the data.
                match backup_database_files(&path) {
                    Ok(backup) => {
                        eprintln!(
                            "Database at {:?} failed to initialize ({error}); preserved a backup at {:?} and starting fresh.",
                            path, backup
                        );
                        eprintln!(
                            "Startup stopped to prevent silently opening a fresh empty database. Restore the preserved backup or repair the migration before retrying."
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
