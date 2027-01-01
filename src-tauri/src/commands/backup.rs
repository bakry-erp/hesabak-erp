use std::path::PathBuf;

use tauri::State;

use crate::{
    db::{database_file_path, DbPool},
    errors::AppError,
    services::backup::{BackupInfo, BackupService},
};
use crate::commands::{auth::SessionStore, guard};

#[tauri::command]
pub async fn trigger_backup(
    pool: State<'_, DbPool>, sessions: State<'_, SessionStore>, token: Option<String>,
    state: State<'_, BackupService>, format: Option<String>,
) -> Result<BackupInfo, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    let path = match format.as_deref().unwrap_or("sqlite") {
        "sqlite" => state.create_backup_with_checkpoint(&pool).await?,
        "json" => state.create_json_backup(&pool).await?,
        "csv" => state.create_csv_backup(&pool).await?,
        _ => return Err(AppError::new("UNSUPPORTED_BACKUP_FORMAT", "صيغة النسخ الاحتياطي غير مدعومة", "Supported formats are sqlite, json and csv")),
    };
    BackupService::backup_info_from_path(&path)
}

#[tauri::command]
pub async fn list_backups(
    pool: State<'_, DbPool>, sessions: State<'_, SessionStore>, token: Option<String>,
    state: State<'_, BackupService>,
) -> Result<Vec<BackupInfo>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    Ok(state.list_backups())
}

#[tauri::command]
pub async fn get_backup_directory(
    pool: State<'_, DbPool>, sessions: State<'_, SessionStore>, token: Option<String>,
    state: State<'_, BackupService>,
) -> Result<String, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    let configured: Option<String> = sqlx::query_scalar("SELECT value FROM settings WHERE key='backup_directory'")
        .fetch_optional(&*pool).await?;
    Ok(configured.unwrap_or_else(|| state.backup_directory().to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn set_backup_directory(
    pool: State<'_, DbPool>, sessions: State<'_, SessionStore>, token: Option<String>,
    state: State<'_, BackupService>, directory_path: String,
) -> Result<String, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    let new_path = PathBuf::from(directory_path.trim());
    let old_path = state.backup_directory();
    state.set_backup_directory(new_path.clone())?;
    let saved = sqlx::query(
        "INSERT INTO settings(key,value,updated_at) VALUES('backup_directory',?,datetime('now')) ON CONFLICT(key) DO UPDATE SET value=excluded.value,updated_at=datetime('now')"
    ).bind(new_path.to_string_lossy().to_string()).execute(&*pool).await;
    if let Err(error) = saved {
        let _ = state.set_backup_directory(old_path);
        return Err(AppError::from(error));
    }
    Ok(new_path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn import_json_backup(
    pool: State<'_, DbPool>, sessions: State<'_, SessionStore>, token: Option<String>,
    state: State<'_, BackupService>, file_path: String,
) -> Result<bool, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    state.restore_json_backup(&pool, PathBuf::from(file_path)).await?;
    Ok(true)
}

#[tauri::command]
pub async fn import_sqlite_backup(
    pool: State<'_, DbPool>, sessions: State<'_, SessionStore>, token: Option<String>,
    state: State<'_, BackupService>, file_path: String,
) -> Result<bool, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    state.import_sqlite_backup(&pool, PathBuf::from(file_path)).await?;
    Ok(true)
}

#[tauri::command]
pub async fn restore_backup(
    pool: State<'_, DbPool>, sessions: State<'_, SessionStore>, token: Option<String>,
    state: State<'_, BackupService>, backup_path: String,
) -> Result<bool, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    let path = PathBuf::from(backup_path);
    match path.extension().and_then(|value| value.to_str()).unwrap_or_default().to_ascii_lowercase().as_str() {
        "json" => state.restore_json_backup(&pool, path).await?,
        "db" | "sqlite" | "sqlite3" => state.import_sqlite_backup(&pool, path).await?,
        _ => return Err(AppError::new("INVALID_BACKUP_FILE", "لا يمكن استعادة هذا النوع من الملفات", "Only verified JSON and SQLite backups can be restored")),
    }
    Ok(true)
}
