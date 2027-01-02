use std::collections::HashMap;
use std::sync::Mutex;

use rand::{rngs::OsRng as RandomOsRng, RngCore};
use tauri::State;

use argon2::password_hash::{rand_core::OsRng, PasswordHash, SaltString};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};

use crate::{
    commands::util::normalize_optional_string,
    db::DbPool,
    errors::AppError,
    models::user::{CreateUserPayload, UpdateUserPayload, User, UserWithPassword},
};
use crate::commands::guard;

/// Fast in-memory cache for tokens. Durable token hashes live in local SQLite
/// so a WebView or Windows restart does not require an online login service.
#[derive(Default)]
pub struct SessionStore(Mutex<HashMap<String, i64>>);

impl SessionStore {
    pub fn insert(&self, token: String, user_id: i64) {
        self.0
            .lock()
            .expect("session store mutex poisoned")
            .insert(token, user_id);
    }

    pub fn user_id_for(&self, token: &str) -> Option<i64> {
        self.0
            .lock()
            .expect("session store mutex poisoned")
            .get(token)
            .copied()
    }

    pub fn remove(&self, token: &str) {
        self.0
            .lock()
            .expect("session store mutex poisoned")
            .remove(token);
    }
}

#[derive(Debug, serde::Serialize)]
pub struct AuthResponse {
    pub user: User,
    pub token: String,
}

fn normalize_required_string(value: String, message_ar: &str) -> Result<String, AppError> {
    let trimmed = value.trim().to_owned();
    if trimmed.is_empty() {
        Err(AppError::validation(message_ar))
    } else {
        Ok(trimmed)
    }
}

fn validate_role(role: &str) -> Result<String, AppError> {
    let role = role.trim().to_owned();

    match role.as_str() {
        "admin" | "cashier" | "accountant" => Ok(role),
        _ => Err(AppError::validation("الدور غير صالح")),
    }
}

fn invalid_credentials_error() -> AppError {
    AppError::new(
        "INVALID_CREDENTIALS",
        "اسم المستخدم أو كلمة المرور غير صحيحة",
        "Invalid username or password",
    )
}

fn generate_session_token() -> String {
    let mut bytes = [0u8; 16];
    RandomOsRng.fill_bytes(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

async fn get_user_record_by_id(pool: &DbPool, id: i64) -> Result<UserWithPassword, AppError> {
    sqlx::query_as::<_, UserWithPassword>("SELECT * FROM users WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::not_found("المستخدم"))
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| {
            AppError::new(
                "HASH_ERROR",
                "خطأ في معالجة كلمة المرور",
                "Password hashing failed",
            )
        })
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let parsed = PasswordHash::new(hash).ok();
    parsed
        .map(|hash| Argon2::default().verify_password(password.as_bytes(), &hash).is_ok())
        .unwrap_or(false)
}

async fn recover_persisted_session(pool: &DbPool, token: &str) -> Result<Option<(i64, i64)>, AppError> {
    let candidates = sqlx::query_as::<_, (i64, i64, String)>(
        "SELECT id, user_id, token_hash FROM auth_sessions
         WHERE revoked_at IS NULL AND expires_at > datetime('now')
         ORDER BY created_at DESC LIMIT 64"
    ).fetch_all(pool).await?;

    for (session_id, user_id, token_hash) in candidates {
        if verify_password(token, &token_hash) {
            sqlx::query("UPDATE auth_sessions SET last_seen_at=datetime('now') WHERE id=?")
                .bind(session_id).execute(pool).await?;
            return Ok(Some((session_id, user_id)));
        }
    }
    Ok(None)
}

async fn revoke_persisted_session(pool: &DbPool, token: &str) -> Result<(), AppError> {
    let candidates = sqlx::query_as::<_, (i64, String)>(
        "SELECT id, token_hash FROM auth_sessions
         WHERE revoked_at IS NULL ORDER BY created_at DESC LIMIT 128"
    ).fetch_all(pool).await?;
    for (session_id, token_hash) in candidates {
        if verify_password(token, &token_hash) {
            sqlx::query("UPDATE auth_sessions SET revoked_at=datetime('now') WHERE id=?")
                .bind(session_id).execute(pool).await?;
            break;
        }
    }
    Ok(())
}


#[derive(Debug, serde::Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct LoginUserOption {
    pub id: i64,
    pub name: String,
    pub username: String,
    pub role: String,
}

async fn fetch_login_users(pool: &DbPool) -> Result<Vec<LoginUserOption>, AppError> {
    sqlx::query_as::<_, LoginUserOption>(
        "SELECT id, name, username, role FROM users
         WHERE is_active=1
         ORDER BY CASE role WHEN 'admin' THEN 0 WHEN 'accountant' THEN 1 ELSE 2 END, name"
    )
    .fetch_all(pool)
    .await
    .map_err(|error| {
        eprintln!("[auth::list_login_users] Local SQLite user query failed: {error:?}");
        AppError::new(
            "LOGIN_USERS_UNAVAILABLE",
            "تعذر قراءة قائمة المستخدمين من قاعدة البيانات المحلية. أعد المحاولة أو أدخل اسم المستخدم يدويًا.",
            &format!("list_login_users failed while reading the local users table: {error}"),
        )
    })
}

#[tauri::command]
pub async fn list_login_users(pool: State<'_, DbPool>) -> Result<Vec<LoginUserOption>, AppError> {
    fetch_login_users(&pool).await
}

#[tauri::command]
pub async fn login(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    username: String,
    password: String,
) -> Result<AuthResponse, AppError> {
    let username = normalize_required_string(username, "اسم المستخدم مطلوب")?;
    let password = normalize_required_string(password, "كلمة المرور مطلوبة")?;

    let user = sqlx::query_as::<_, UserWithPassword>(
        "SELECT * FROM users WHERE username = ? AND is_active = 1",
    )
    .bind(username)
    .fetch_optional(&*pool)
    .await?
    .ok_or_else(invalid_credentials_error)?;

    if !verify_password(&password, &user.password_hash) {
        return Err(invalid_credentials_error());
    }

    let user: User = user.into();
    let token = generate_session_token();
    let token_hash = hash_password(&token)?;
    sqlx::query("DELETE FROM auth_sessions WHERE expires_at <= datetime('now') OR revoked_at IS NOT NULL")
        .execute(&*pool).await?;
    sqlx::query(
        "INSERT INTO auth_sessions(user_id, token_hash, expires_at)
         VALUES(?, ?, datetime('now', '+30 days'))"
    )
    .bind(user.id)
    .bind(token_hash)
    .execute(&*pool).await?;
    sessions.insert(token.clone(), user.id);

    Ok(AuthResponse { user, token })
}

#[tauri::command]
pub async fn logout(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: String,
) -> Result<bool, AppError> {
    revoke_persisted_session(&pool, &token).await?;
    sessions.remove(&token);
    Ok(true)
}

#[tauri::command]
pub async fn get_current_user(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: String,
) -> Result<Option<User>, AppError> {
    let recovered = if let Some(user_id) = sessions.user_id_for(&token) {
        Some((0_i64, user_id))
    } else {
        recover_persisted_session(&pool, &token).await?
    };
    let Some((session_id, user_id)) = recovered else {
        return Ok(None);
    };
    sessions.insert(token.clone(), user_id);

    match get_user_record_by_id(&pool, user_id).await {
        Ok(user) if user.is_active == 1 => Ok(Some(user.into())),
        Ok(_) | Err(_) => {
            sessions.remove(&token);
            if session_id > 0 {
                sqlx::query("UPDATE auth_sessions SET revoked_at=datetime('now') WHERE id=?")
                    .bind(session_id).execute(&*pool).await?;
            }
            Ok(None)
        }
    }
}

#[tauri::command]
pub async fn change_own_password(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    current_password: String,
    new_password: String,
    confirm_password: String,
) -> Result<User, AppError> {
    let user = guard::require_user(&sessions, &pool, token).await?;
    let current_password = normalize_required_string(current_password, "كلمة المرور الحالية مطلوبة")?;
    let new_password = normalize_required_string(new_password, "كلمة المرور الجديدة مطلوبة")?;
    let confirm_password = normalize_required_string(confirm_password, "تأكيد كلمة المرور مطلوب")?;

    let current_record = get_user_record_by_id(&pool, user.id).await?;
    if !verify_password(&current_password, &current_record.password_hash) {
        return Err(AppError::new(
            "INVALID_CURRENT_PASSWORD",
            "كلمة المرور الحالية غير صحيحة",
            "Current password is incorrect",
        ));
    }
    if new_password.chars().count() < 6 {
        return Err(AppError::validation("كلمة المرور الجديدة يجب ألا تقل عن 6 أحرف"));
    }
    if new_password != confirm_password {
        return Err(AppError::validation("كلمتا المرور الجديدتان غير متطابقتين"));
    }
    if new_password == current_password {
        return Err(AppError::validation("اختر كلمة مرور مختلفة عن الحالية"));
    }

    let password_hash = hash_password(&new_password)?;
    sqlx::query("UPDATE users SET password_hash = ?, must_change_password = 0 WHERE id = ?")
        .bind(password_hash)
        .bind(user.id)
        .execute(&*pool)
        .await?;

    Ok(get_user_record_by_id(&pool, user.id).await?.into())
}

#[tauri::command]
pub async fn list_users(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<Vec<User>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;

    let users = sqlx::query_as::<_, UserWithPassword>("SELECT * FROM users ORDER BY id DESC")
        .fetch_all(&*pool)
        .await?;

    Ok(users.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn create_user(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    payload: CreateUserPayload,
) -> Result<User, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;

    let name = normalize_required_string(payload.name, "الاسم مطلوب")?;
    let username = normalize_required_string(payload.username, "اسم المستخدم مطلوب")?;
    let role = validate_role(&payload.role)?;
    let password = normalize_required_string(payload.password, "كلمة المرور مطلوبة")?;
    if password.chars().count() < 6 {
        return Err(AppError::validation("كلمة المرور يجب ألا تقل عن 6 أحرف"));
    }

    let existing: Option<(i64,)> = sqlx::query_as("SELECT id FROM users WHERE username = ?")
        .bind(&username)
        .fetch_optional(&*pool)
        .await?;

    if existing.is_some() {
        return Err(AppError::new(
            "DUPLICATE_USERNAME",
            "اسم المستخدم مستخدم من قبل",
            "Username already exists",
        ));
    }

    let password_hash = hash_password(&password)?;

    let result = sqlx::query(
        r#"
        INSERT INTO users (name, username, password_hash, role, is_active, must_change_password)
        VALUES (?, ?, ?, ?, 1, 1)
        "#,
    )
    .bind(name)
    .bind(username)
    .bind(password_hash)
    .bind(role)
    .execute(&*pool)
    .await?;

    Ok(get_user_record_by_id(&pool, result.last_insert_rowid()).await?.into())
}

#[tauri::command]
pub async fn update_user(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    id: i64,
    payload: UpdateUserPayload,
) -> Result<User, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;

    let current_user = get_user_record_by_id(&pool, id).await?;
    let current_username = current_user.username.clone();

    let name = match payload.name {
        Some(value) => normalize_required_string(value, "الاسم مطلوب")?,
        None => current_user.name,
    };

    let username = match payload.username {
        Some(value) => normalize_required_string(value, "اسم المستخدم مطلوب")?,
        None => current_username.clone(),
    };

    if username != current_username {
        let existing: Option<(i64,)> = sqlx::query_as(
            "SELECT id FROM users WHERE username = ? AND id <> ?",
        )
        .bind(&username)
        .bind(id)
        .fetch_optional(&*pool)
        .await?;

        if existing.is_some() {
            return Err(AppError::new(
                "DUPLICATE_USERNAME",
                "اسم المستخدم مستخدم من قبل",
                "Username already exists",
            ));
        }
    }

    let role = match payload.role {
        Some(value) => validate_role(&value)?,
        None => current_user.role,
    };

    let is_active = payload.is_active.unwrap_or(current_user.is_active);
    let (password_hash, must_change_password) = match payload.password {
        Some(password) => {
            let password = normalize_optional_string(Some(password))
                .ok_or_else(|| AppError::validation("كلمة المرور مطلوبة"))?;
            if password.chars().count() < 6 {
                return Err(AppError::validation("كلمة المرور يجب ألا تقل عن 6 أحرف"));
            }
            (hash_password(&password)?, 1)
        }
        None => (current_user.password_hash, current_user.must_change_password),
    };

    sqlx::query(
        r#"
        UPDATE users
        SET name = ?, username = ?, password_hash = ?, role = ?, is_active = ?, must_change_password = ?
        WHERE id = ?
        "#,
    )
    .bind(name)
    .bind(username)
    .bind(password_hash)
    .bind(role)
    .bind(is_active)
    .bind(must_change_password)
    .bind(id)
    .execute(&*pool)
    .await?;

    Ok(get_user_record_by_id(&pool, id).await?.into())
}

#[tauri::command]
pub async fn deactivate_user(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    id: i64,
) -> Result<bool, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;

    let result = sqlx::query("UPDATE users SET is_active = 0 WHERE id = ?")
        .bind(id)
        .execute(&*pool)
        .await?;

    Ok(result.rows_affected() > 0)
}

#[cfg(test)]
mod login_user_list_tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn test_pool() -> DbPool {
        SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory SQLite pool should open")
    }

    #[tokio::test]
    async fn login_user_list_returns_only_active_accounts_in_role_order() {
        let pool = test_pool().await;
        sqlx::query(
            "CREATE TABLE users (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                username TEXT NOT NULL,
                role TEXT NOT NULL,
                is_active INTEGER NOT NULL
            )"
        )
        .execute(&pool)
        .await
        .expect("users table should be created");

        sqlx::query(
            "INSERT INTO users (id, name, username, role, is_active) VALUES
             (1, 'Cashier', 'cashier', 'cashier', 1),
             (2, 'Accountant', 'accountant', 'accountant', 1),
             (3, 'Admin', 'admin', 'admin', 1),
             (4, 'Disabled', 'disabled', 'admin', 0)"
        )
        .execute(&pool)
        .await
        .expect("test users should be inserted");

        let users = fetch_login_users(&pool)
            .await
            .expect("active login users should be readable");

        assert_eq!(
            users.iter().map(|user| user.username.as_str()).collect::<Vec<_>>(),
            vec!["admin", "accountant", "cashier"]
        );
        assert!(!users.iter().any(|user| user.username == "disabled"));
    }

    #[tokio::test]
    async fn login_user_list_reports_a_specific_error_when_schema_is_unavailable() {
        let pool = test_pool().await;
        let error = fetch_login_users(&pool)
            .await
            .expect_err("missing users table must not be reported as an empty list");

        assert_eq!(error.code, "LOGIN_USERS_UNAVAILABLE");
        assert!(error.message_en.contains("list_login_users"));
        assert!(error.message_en.contains("no such table"));
    }
}
