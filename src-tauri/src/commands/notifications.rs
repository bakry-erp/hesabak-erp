use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tauri::State;

use crate::{db::DbPool, errors::AppError};
use crate::commands::{auth::SessionStore, guard};

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct NotificationRecord {
    pub id: i64,
    pub notification_type: String,
    pub title: String,
    pub body: String,
    pub entity_type: Option<String>,
    pub entity_id: Option<String>,
    pub severity: String,
    pub is_read: i64,
    pub created_at: String,
    pub read_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationPreferences {
    pub enabled: bool,
    pub sound_enabled: bool,
    pub sound: String,
    pub volume: f64,
    pub low_stock_enabled: bool,
    pub sales_enabled: bool,
    pub purchases_enabled: bool,
    pub finance_enabled: bool,
    pub session_events_enabled: bool,
    pub system_enabled: bool,
}

impl Default for NotificationPreferences {
    fn default() -> Self {
        Self {
            enabled: true,
            sound_enabled: true,
            sound: "bell".to_owned(),
            volume: 0.65,
            low_stock_enabled: true,
            sales_enabled: true,
            purchases_enabled: true,
            finance_enabled: true,
            session_events_enabled: true,
            system_enabled: true,
        }
    }
}

impl NotificationPreferences {
    fn normalize(mut self) -> Self {
        self.volume = self.volume.clamp(0.0, 1.0);
        if !matches!(self.sound.as_str(), "bell" | "soft" | "urgent" | "cash" | "success") {
            self.sound = "bell".to_owned();
        }
        self
    }

    fn allows(&self, notification_type: &str) -> bool {
        if !self.enabled { return false; }
        match notification_type {
            "low_stock" => self.low_stock_enabled,
            "sale" => self.sales_enabled,
            "purchase" => self.purchases_enabled,
            "expense" | "finance" => self.finance_enabled,
            "shift_opened" | "shift_closed" => self.session_events_enabled,
            _ => self.system_enabled,
        }
    }
}

async fn load_preferences(pool: &DbPool) -> Result<NotificationPreferences, AppError> {
    let value: Option<String> = sqlx::query_scalar(
        "SELECT value FROM settings WHERE key='notification_preferences'"
    ).fetch_optional(pool).await?;
    let parsed = value
        .and_then(|raw| serde_json::from_str::<NotificationPreferences>(&raw).ok())
        .unwrap_or_default()
        .normalize();
    Ok(parsed)
}

pub async fn create_local_notification(
    pool: &DbPool,
    notification_type: &str,
    title: &str,
    body: &str,
    severity: &str,
    entity_type: Option<&str>,
    entity_id: Option<&str>,
) -> Result<(), AppError> {
    let preferences = load_preferences(pool).await?;
    if !preferences.allows(notification_type) { return Ok(()); }
    let safe_severity = if matches!(severity, "warning" | "critical") { severity } else { "info" };
    sqlx::query(
        "INSERT INTO notifications(notification_type,title,body,entity_type,entity_id,severity)
         VALUES(?,?,?,?,?,?)"
    )
    .bind(notification_type)
    .bind(title)
    .bind(body)
    .bind(entity_type)
    .bind(entity_id)
    .bind(safe_severity)
    .execute(pool).await?;
    Ok(())
}

async fn refresh_low_stock(pool: &DbPool) -> Result<(), AppError> {
    let preferences = load_preferences(pool).await?;
    if !preferences.enabled || !preferences.low_stock_enabled { return Ok(()); }

    let items = sqlx::query_as::<_, (i64, String, i64, i64)>(
        "SELECT id,name_ar,current_stock,min_stock
         FROM items WHERE is_active=1 AND min_stock>0 AND current_stock<=min_stock
         ORDER BY current_stock ASC,name_ar ASC LIMIT 200"
    ).fetch_all(pool).await?;

    for (id, name, stock, minimum) in items {
        let exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM notifications
             WHERE notification_type='low_stock' AND entity_type='item' AND entity_id=?
               AND created_at >= datetime('now','-1 day')"
        ).bind(id.to_string()).fetch_one(pool).await?;
        if exists > 0 { continue; }

        let severity = if stock <= 0 { "critical" } else { "warning" };
        let body = format!("الصنف «{name}» وصل إلى {stock}، والحد الأدنى المحدد {minimum}.");
        sqlx::query(
            "INSERT INTO notifications(notification_type,title,body,entity_type,entity_id,severity)
             VALUES('low_stock','تنبيه انخفاض المخزون',?,'item',?,?)"
        )
        .bind(body)
        .bind(id.to_string())
        .bind(severity)
        .execute(pool).await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn list_notifications(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<Vec<NotificationRecord>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;
    refresh_low_stock(&pool).await?;
    Ok(sqlx::query_as::<_, NotificationRecord>(
        "SELECT id,notification_type,title,body,entity_type,entity_id,severity,is_read,created_at,read_at
         FROM notifications ORDER BY is_read ASC,created_at DESC,id DESC LIMIT 200"
    ).fetch_all(&*pool).await?)
}

#[tauri::command]
pub async fn get_unread_notification_count(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<i64, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;
    refresh_low_stock(&pool).await?;
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM notifications WHERE is_read=0")
        .fetch_one(&*pool).await?)
}

#[tauri::command]
pub async fn mark_notification_read(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    notification_id: i64,
) -> Result<bool, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;
    let result = sqlx::query(
        "UPDATE notifications SET is_read=1,read_at=datetime('now') WHERE id=?"
    ).bind(notification_id).execute(&*pool).await?;
    Ok(result.rows_affected() > 0)
}

#[tauri::command]
pub async fn mark_all_notifications_read(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<u64, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;
    let result = sqlx::query(
        "UPDATE notifications SET is_read=1,read_at=datetime('now') WHERE is_read=0"
    ).execute(&*pool).await?;
    Ok(result.rows_affected())
}

#[tauri::command]
pub async fn delete_notification(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    notification_id: i64,
) -> Result<bool, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;
    let result = sqlx::query("DELETE FROM notifications WHERE id=?")
        .bind(notification_id).execute(&*pool).await?;
    Ok(result.rows_affected() > 0)
}

#[tauri::command]
pub async fn get_notification_preferences(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<NotificationPreferences, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;
    load_preferences(&pool).await
}

#[tauri::command]
pub async fn update_notification_preferences(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    preferences: NotificationPreferences,
) -> Result<NotificationPreferences, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    let preferences = preferences.normalize();
    let json = serde_json::to_string(&preferences)
        .map_err(|error| AppError::new("NOTIFICATION_SETTINGS_ERROR","تعذر حفظ إعدادات الإشعارات",&error.to_string()))?;
    sqlx::query(
        "INSERT OR REPLACE INTO settings(key,value,updated_at)
         VALUES('notification_preferences',?,datetime('now'))"
    ).bind(json).execute(&*pool).await?;
    Ok(preferences)
}
