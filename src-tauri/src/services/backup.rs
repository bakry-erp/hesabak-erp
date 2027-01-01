use std::{fs, path::{Path, PathBuf}, sync::{Arc, RwLock}};

use chrono::Local;
use serde::Serialize;

use crate::{db::DbPool, errors::AppError};

#[derive(Clone, Debug)]
pub struct BackupService {
    db_path: PathBuf,
    backup_dir: Arc<RwLock<PathBuf>>,
    max_backups: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct BackupInfo {
    pub filename: String,
    pub path: String,
    pub size_bytes: u64,
    pub created_at: String,
}

impl BackupService {
    pub fn new() -> Self {
        // Always resolve the exact same database path used by the SQLite
        // connection. A second hard-coded path silently made backups fail with
        // DATABASE_NOT_FOUND on real installations.
        let db_path = crate::db::database_file_path()
            .expect("Unable to resolve application SQLite database path");
        let app_dir = db_path
            .parent()
            .expect("SQLite database path must have a parent directory");
        let backup_dir = app_dir.join("backups");

        // Best effort here; create_backup retries and reports a proper error.
        if let Err(error) = fs::create_dir_all(&backup_dir) {
            eprintln!("Unable to create backup directory: {error}");
        }

        Self {
            db_path,
            backup_dir: Arc::new(RwLock::new(backup_dir)),
            max_backups: 7,
        }
    }

    pub fn backup_directory(&self) -> PathBuf {
        self.backup_dir.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    pub fn remember_backup_directory(&self, path: PathBuf) -> Result<(), AppError> {
        if !path.is_absolute() {
            return Err(AppError::new("INVALID_BACKUP_DIRECTORY", "مسار النسخ الاحتياطي يجب أن يكون مسارًا كاملاً", "Backup directory must be an absolute path"));
        }
        *self.backup_dir.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = path;
        Ok(())
    }

    pub fn set_backup_directory(&self, path: PathBuf) -> Result<(), AppError> {
        if !path.is_absolute() {
            return Err(AppError::new("INVALID_BACKUP_DIRECTORY", "مسار النسخ الاحتياطي يجب أن يكون مسارًا كاملاً", "Backup directory must be an absolute path"));
        }
        fs::create_dir_all(&path).map_err(|error| AppError::new(
            "BACKUP_DIRECTORY_ERROR", "تعذر إنشاء مجلد النسخ الاحتياطي", &format!("Failed to create backup directory: {error}")
        ))?;
        let probe = path.join(format!(".hesabak-write-test-{}", std::process::id()));
        fs::write(&probe, b"ok").map_err(|error| AppError::new(
            "BACKUP_DIRECTORY_NOT_WRITABLE", "المجلد المحدد غير قابل للكتابة", &format!("Backup directory is not writable: {error}")
        ))?;
        let _ = fs::remove_file(probe);
        *self.backup_dir.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = path;
        Ok(())
    }

    pub async fn create_json_backup(&self, pool: &DbPool) -> Result<PathBuf, AppError> {
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE);").execute(pool).await?;
        let dir = self.backup_directory();
        fs::create_dir_all(&dir).map_err(|error| AppError::new(
            "BACKUP_FAILED", "فشل إنشاء مجلد النسخ الاحتياطي", &error.to_string()
        ))?;
        let path = dir.join(format!("hesabak_{}.json", Local::now().format("%Y%m%d_%H%M%S")));
        crate::services::backup_transfer::export_json(pool, &path).await?;
        self.prune_formatted_backups("json", 14);
        Ok(path)
    }

    pub async fn create_csv_backup(&self, pool: &DbPool) -> Result<PathBuf, AppError> {
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE);").execute(pool).await?;
        let dir = self.backup_directory();
        fs::create_dir_all(&dir).map_err(|error| AppError::new(
            "BACKUP_FAILED", "فشل إنشاء مجلد النسخ الاحتياطي", &error.to_string()
        ))?;
        let path = dir.join(format!("hesabak_{}.csv", Local::now().format("%Y%m%d_%H%M%S")));
        crate::services::backup_transfer::export_csv(pool, &path).await?;
        self.prune_formatted_backups("csv", 14);
        Ok(path)
    }

    fn prune_formatted_backups(&self, extension: &str, keep: usize) {
        let dir = self.backup_directory();
        let mut files: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|value| value.to_str()) == Some(extension))
            .collect();
        files.sort();
        let remove_count = files.len().saturating_sub(keep);
        for path in files.into_iter().take(remove_count) {
            let _ = fs::remove_file(path);
        }
    }

    pub async fn restore_json_backup(&self, pool: &DbPool, source: PathBuf) -> Result<(), AppError> {
        self.create_backup_with_checkpoint(pool).await?;
        let db_path = self.db_path.clone();
        let backup_dir = self.backup_directory();
        crate::services::backup_transfer::import_json(pool, &db_path, &source, &backup_dir).await
    }

    pub async fn import_sqlite_backup(&self, pool: &DbPool, source: PathBuf) -> Result<(), AppError> {
        self.create_backup_with_checkpoint(pool).await?;
        let db_path = self.db_path.clone();
        let backup_dir = self.backup_directory();
        crate::services::backup_transfer::import_sqlite(pool, &db_path, &source, &backup_dir).await
    }

    /// Flush the WAL into pos.db, then copy the file.
    ///
    /// Without the checkpoint, transactions committed since the last
    /// checkpoint live only in pos.db-wal and would be silently missing
    /// from the backup.
    pub async fn create_backup_with_checkpoint(&self, pool: &DbPool) -> Result<PathBuf, AppError> {
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE);")
            .execute(pool)
            .await?;

        self.create_backup()
    }

    pub fn create_backup(&self) -> Result<PathBuf, AppError> {
        if !self.db_path.exists() {
            return Err(AppError::new(
                "DATABASE_NOT_FOUND",
                "ملف قاعدة البيانات غير موجود",
                "Database file not found",
            ));
        }

        let backup_dir = self.backup_directory();
        fs::create_dir_all(&backup_dir).map_err(|error| {
            AppError::new(
                "BACKUP_FAILED",
                "فشل إنشاء النسخة الاحتياطية",
                &format!("Failed to create backup directory: {error}"),
            )
        })?;

        let filename = format!("pos_{}.db", Local::now().format("%Y%m%d_%H%M%S"));
        let backup_path = backup_dir.join(filename);

        fs::copy(&self.db_path, &backup_path).map_err(|error| {
            AppError::new(
                "BACKUP_FAILED",
                "فشل إنشاء النسخة الاحتياطية",
                &format!("Failed to create backup: {error}"),
            )
        })?;

        self.cleanup_old_backups();

        Ok(backup_path)
    }

    pub fn cleanup_old_backups(&self) {
        let mut backup_paths = self.backup_paths();

        if backup_paths.len() <= self.max_backups {
            return;
        }

        backup_paths.sort_by(|left, right| {
            let left_name = left
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or_default();
            let right_name = right
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or_default();

            left_name.cmp(right_name)
        });

        let remove_count = backup_paths.len() - self.max_backups;

        for path in backup_paths.iter().take(remove_count) {
            let _ = fs::remove_file(path);
        }
    }

    pub fn list_backups(&self) -> Vec<BackupInfo> {
        let directory = self.backup_directory();
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(_) => return Vec::new(),
        };
        let mut backups: Vec<BackupInfo> = entries.flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file() && matches!(
                    path.extension().and_then(|value| value.to_str()).unwrap_or_default().to_ascii_lowercase().as_str(),
                    "db" | "sqlite" | "json" | "csv"
                )
            })
            .filter_map(|path| Self::backup_info_from_path(&path).ok())
            .collect();
        backups.sort_by(|left, right| right.filename.cmp(&left.filename));
        backups
    }

    pub fn restore_backup(&self, backup_path: PathBuf) -> Result<(), AppError> {
        if !backup_path.exists() {
            return Err(AppError::new(
                "BACKUP_NOT_FOUND",
                "ملف النسخة الاحتياطية غير موجود",
                "Backup file not found",
            ));
        }

        let is_db_file = backup_path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.eq_ignore_ascii_case("db"))
            .unwrap_or(false);

        if !is_db_file {
            return Err(AppError::new(
                "INVALID_BACKUP_FILE",
                "الملف المحدد ليس نسخة احتياطية صالحة",
                "The selected file is not a valid backup",
            ));
        }

        self.create_backup()?;

        fs::copy(&backup_path, &self.db_path).map_err(|error| {
            AppError::new(
                "RESTORE_FAILED",
                "فشل استعادة النسخة الاحتياطية",
                &format!("Failed to restore backup: {error}"),
            )
        })?;

        // A leftover WAL/SHM pair from the replaced database would be
        // replayed on top of the restored file and corrupt it.
        for suffix in ["-wal", "-shm"] {
            let mut sidecar = self.db_path.as_os_str().to_owned();
            sidecar.push(suffix);
            let _ = fs::remove_file(PathBuf::from(sidecar));
        }

        Ok(())
    }

    pub(crate) fn backup_info_from_path(path: &Path) -> Result<BackupInfo, AppError> {
        let metadata = fs::metadata(path).map_err(|error| {
            AppError::new(
                "BACKUP_METADATA_ERROR",
                "تعذر قراءة بيانات النسخة الاحتياطية",
                &format!("Failed to read backup metadata: {error}"),
            )
        })?;

        let modified_at = metadata.modified().map_err(|error| {
            AppError::new(
                "BACKUP_METADATA_ERROR",
                "تعذر قراءة تاريخ النسخة الاحتياطية",
                &format!("Failed to read backup modified time: {error}"),
            )
        })?;

        let created_at = chrono::DateTime::<Local>::from(modified_at).to_rfc3339();
        let filename = path
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or_else(|| {
                AppError::new(
                    "INVALID_BACKUP_FILE",
                    "اسم ملف النسخة الاحتياطية غير صالح",
                    "Invalid backup file name",
                )
            })?
            .to_owned();

        Ok(BackupInfo {
            filename,
            path: path.to_string_lossy().to_string(),
            size_bytes: metadata.len(),
            created_at,
        })
    }

    fn backup_paths(&self) -> Vec<PathBuf> {
        let directory = self.backup_directory();
        match fs::read_dir(directory) {
            Ok(entries) => entries.flatten().map(|entry| entry.path())
                .filter(|path| path.extension().and_then(|value| value.to_str()).map(|value| value.eq_ignore_ascii_case("db")).unwrap_or(false))
                .collect(),
            Err(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;
    use std::fs;
    use std::io::Write;

    fn unique_temp_root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "safqah-backup-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system time should be valid")
                .as_nanos()
        ))
    }

    #[test]
    fn production_backup_service_uses_the_application_database_path() {
        let service = BackupService::new();
        let database_path = crate::db::database_file_path()
            .expect("application database path should resolve");

        assert_eq!(service.db_path, database_path);
        assert_eq!(
            service.backup_directory(),
            database_path.parent().unwrap().join("backups")
        );
    }

    fn prepare_service() -> (BackupService, PathBuf) {
        let data_home = unique_temp_root();
        fs::create_dir_all(&data_home).expect("temp data dir should be writable");
        // Construct explicit test paths instead of relying on XDG_DATA_HOME.
        // On Windows, dirs::data_dir() resolves APPDATA and ignores XDG_DATA_HOME.
        // Explicit paths also keep parallel tests isolated from process-wide env vars.
        let app_dir = data_home.join("pos");
        let backup_dir = app_dir.join("backups");
        fs::create_dir_all(&backup_dir).expect("temp backup dir should be writable");
        let db_path = app_dir.join("pos.db");
        let service = BackupService {
            db_path: db_path.clone(),
            backup_dir: Arc::new(RwLock::new(backup_dir)),
            max_backups: 7,
        };
        (service, db_path)
    }

    fn write_file(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent directory should exist");
        }

        let mut file = fs::File::create(path).expect("file should be creatable");
        file.write_all(contents.as_bytes())
            .expect("file should be writable");
    }

    #[test]
    fn create_and_list_backups_return_newest_first() {
        let (service, db_path) = prepare_service();
        write_file(&db_path, "db-one");

        let first_backup = service.create_backup().expect("first backup should succeed");
        let first_name = first_backup
            .file_name()
            .and_then(|value| value.to_str())
            .expect("backup file name should be valid")
            .to_owned();

        std::thread::sleep(std::time::Duration::from_secs(1));
        write_file(&db_path, "db-two");
        let second_backup = service.create_backup().expect("second backup should succeed");

        let backups = service.list_backups();

        assert_eq!(backups.len(), 2);
        assert_eq!(backups[0].filename, second_backup.file_name().and_then(|value| value.to_str()).unwrap());
        assert_eq!(backups[1].filename, first_name);
        assert!(backups[0].size_bytes > 0);
        assert!(backups[0].created_at.contains('T'));
    }

    #[test]
    fn cleanup_old_backups_keeps_latest_seven() {
        let (service, _db_path) = prepare_service();

        for index in 0..8 {
            let file_name = format!("pos_20260101_00000{index}.db");
            let backup_path = service.backup_directory().join(file_name);
            write_file(&backup_path, &format!("backup-{index}"));
        }

        service.cleanup_old_backups();

        let backups = service.list_backups();
        assert_eq!(backups.len(), 7);
        assert!(backups.iter().all(|backup| !backup.filename.ends_with("000000.db")));
        assert!(backups.iter().any(|backup| backup.filename.ends_with("000007.db")));
    }

    #[test]
    fn restore_backup_replaces_current_database() {
        let (service, db_path) = prepare_service();
        let backup_dir = service.backup_directory();

        write_file(&db_path, "current-db");
        let restore_source = backup_dir.join("pos_20260101_010101.db");
        write_file(&restore_source, "restored-db");

        service
            .restore_backup(restore_source.clone())
            .expect("restore should succeed");

        let restored_contents = fs::read_to_string(&db_path).expect("restored db should be readable");
        assert_eq!(restored_contents, "restored-db");

        let safety_backups = service.list_backups();
        assert!(safety_backups.len() >= 2);
        assert!(backup_dir.exists());
    }

    #[tokio::test]
    async fn checkpoint_backup_captures_wal_resident_rows() {
        let (service, db_path) = prepare_service();
        fs::create_dir_all(db_path.parent().unwrap()).unwrap();

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect(&format!("sqlite://{}?mode=rwc", db_path.display()))
            .await
            .expect("test db should open");

        sqlx::query("PRAGMA journal_mode=WAL;")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("CREATE TABLE t (v INTEGER);").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO t (v) VALUES (1), (2), (3);")
            .execute(&pool)
            .await
            .unwrap();

        // The committed rows must still be sitting in the WAL, not the main
        // file — otherwise this test can't distinguish the fixed path from
        // the old plain-copy behavior.
        let wal_path = PathBuf::from(format!("{}-wal", db_path.display()));
        let wal_size = fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
        assert!(wal_size > 0, "expected pending WAL contents before backup");

        let backup_path = service
            .create_backup_with_checkpoint(&pool)
            .await
            .expect("checkpoint backup should succeed");

        let backup_pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect(&format!("sqlite://{}?mode=ro", backup_path.display()))
            .await
            .expect("backup db should open");

        let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM t")
            .fetch_one(&backup_pool)
            .await
            .expect("backup should contain the table");

        assert_eq!(count, 3, "backup must contain rows committed to the WAL");
    }

    #[test]
    fn restore_backup_removes_stale_wal_sidecars() {
        let (service, db_path) = prepare_service();
        let backup_dir = service.backup_directory();

        write_file(&db_path, "current-db");
        write_file(&PathBuf::from(format!("{}-wal", db_path.display())), "stale-wal");
        write_file(&PathBuf::from(format!("{}-shm", db_path.display())), "stale-shm");

        let restore_source = backup_dir.join("pos_20260101_020202.db");
        write_file(&restore_source, "restored-db");

        service
            .restore_backup(restore_source)
            .expect("restore should succeed");

        assert_eq!(fs::read_to_string(&db_path).unwrap(), "restored-db");
        assert!(!PathBuf::from(format!("{}-wal", db_path.display())).exists());
        assert!(!PathBuf::from(format!("{}-shm", db_path.display())).exists());
    }
}