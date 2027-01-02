use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tauri::State;

use crate::{
    commands::{auth::SessionStore, guard},
    db::DbPool,
    errors::AppError,
};

#[derive(Debug, Serialize, FromRow)]
pub struct Branch {
    pub id: i64,
    pub code: String,
    pub name_ar: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub is_main: i64,
    pub is_active: i64,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchPayload {
    pub code: String,
    pub name_ar: String,
    pub address: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBranchPayload {
    pub id: i64,
    pub code: String,
    pub name_ar: String,
    pub address: Option<String>,
    pub phone: Option<String>,
}

#[tauri::command]
pub async fn list_branches(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<Vec<Branch>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    sqlx::query_as::<_, Branch>(
        "SELECT id,code,name_ar,address,phone,is_main,is_active,created_at
         FROM branches ORDER BY is_main DESC,is_active DESC,name_ar COLLATE NOCASE",
    )
    .fetch_all(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn create_branch(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    payload: BranchPayload,
) -> Result<Branch, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    let code = payload.code.trim();
    let name = payload.name_ar.trim();
    if code.is_empty() || name.is_empty() {
        return Err(AppError::validation("كود الفرع واسم الفرع مطلوبان"));
    }

    let result = sqlx::query(
        "INSERT INTO branches(code,name_ar,address,phone,is_main,is_active)
         VALUES(?,?,?,?,0,1)",
    )
    .bind(code)
    .bind(name)
    .bind(payload.address.as_deref().map(str::trim).filter(|v| !v.is_empty()))
    .bind(payload.phone.as_deref().map(str::trim).filter(|v| !v.is_empty()))
    .execute(&*pool)
    .await?;

    sqlx::query_as::<_, Branch>(
        "SELECT id,code,name_ar,address,phone,is_main,is_active,created_at
         FROM branches WHERE id=?",
    )
    .bind(result.last_insert_rowid())
    .fetch_one(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn update_branch(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    payload: UpdateBranchPayload,
) -> Result<Branch, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    let code = payload.code.trim();
    let name = payload.name_ar.trim();
    if payload.id <= 0 || code.is_empty() || name.is_empty() {
        return Err(AppError::validation("بيانات الفرع غير مكتملة"));
    }

    let result = sqlx::query(
        "UPDATE branches SET code=?,name_ar=?,address=?,phone=? WHERE id=?",
    )
    .bind(code)
    .bind(name)
    .bind(payload.address.as_deref().map(str::trim).filter(|v| !v.is_empty()))
    .bind(payload.phone.as_deref().map(str::trim).filter(|v| !v.is_empty()))
    .bind(payload.id)
    .execute(&*pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found("الفرع"));
    }

    sqlx::query_as::<_, Branch>(
        "SELECT id,code,name_ar,address,phone,is_main,is_active,created_at
         FROM branches WHERE id=?",
    )
    .bind(payload.id)
    .fetch_one(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn set_branch_active(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    branch_id: i64,
    is_active: bool,
) -> Result<bool, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    if branch_id <= 0 {
        return Err(AppError::validation("معرف الفرع غير صالح"));
    }
    let mut tx = pool.begin().await?;
    let branch: Option<(i64,)> = sqlx::query_as(
        "SELECT is_main FROM branches WHERE id=?",
    )
    .bind(branch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((is_main,)) = branch else {
        return Err(AppError::not_found("الفرع"));
    };
    if !is_active && is_main == 1 {
        return Err(AppError::validation("لا يمكن إيقاف الفرع الرئيسي"));
    }
    if !is_active {
        let active_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM branches WHERE is_active=1 AND id<>?",
        )
        .bind(branch_id)
        .fetch_one(&mut *tx)
        .await?;
        if active_count == 0 {
            return Err(AppError::validation("يجب الاحتفاظ بفرع نشط واحد على الأقل"));
        }
    }
    sqlx::query("UPDATE branches SET is_active=? WHERE id=?")
        .bind(if is_active { 1 } else { 0 })
        .bind(branch_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}
