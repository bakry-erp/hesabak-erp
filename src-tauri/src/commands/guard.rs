use crate::{
    commands::auth::SessionStore,
    db::DbPool,
    errors::AppError,
    models::user::{User, UserWithPassword},
};

/// Role sets mirroring the frontend `featurePermissions` matrix.
/// An empty slice means "any authenticated user".
pub const ANY_ROLE: &[&str] = &[];
pub const ADMIN_ONLY: &[&str] = &["admin"];
pub const ADMIN_OR_ACCOUNTANT: &[&str] = &["admin", "accountant"];
pub const ADMIN_OR_CASHIER: &[&str] = &["admin", "cashier"];

fn unauthenticated() -> AppError {
    AppError::new(
        "UNAUTHENTICATED",
        "يجب تسجيل الدخول أولاً",
        "Authentication required",
    )
}

fn forbidden() -> AppError {
    AppError::new(
        "FORBIDDEN",
        "ليس لديك صلاحية لهذه العملية",
        "Insufficient role for this operation",
    )
}

/// Resolve a session token to an active user and enforce a role set.
///
/// Every command except login/setup must call this before touching the
/// database — frontend route guards are UX only, the backend is the
/// authority. Stale tokens (deleted or deactivated users) are evicted
/// from the session store on sight.
/// Resolve a valid active account without applying the first-login password gate.
/// This is used only by login recovery actions such as changing the user's own password.
pub async fn require_user(
    sessions: &SessionStore,
    pool: &DbPool,
    token: Option<String>,
) -> Result<User, AppError> {
    let token = token.ok_or_else(unauthenticated)?;
    let user_id = sessions.user_id_for(&token).ok_or_else(unauthenticated)?;

    let user = sqlx::query_as::<_, UserWithPassword>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_optional(pool)
        .await?;

    let Some(user) = user else {
        sessions.remove(&token);
        return Err(unauthenticated());
    };

    if user.is_active != 1 {
        sessions.remove(&token);
        return Err(unauthenticated());
    }

    Ok(user.into())
}

/// Resolve an active account, require completion of its first-login password
/// change, and enforce the role set for this command.
pub async fn require_role(
    sessions: &SessionStore,
    pool: &DbPool,
    token: Option<String>,
    allowed: &[&str],
) -> Result<User, AppError> {
    let user = require_user(sessions, pool, token).await?;

    if user.must_change_password == 1 {
        return Err(AppError::new(
            "PASSWORD_CHANGE_REQUIRED",
            "يجب تغيير كلمة المرور الافتراضية قبل استخدام البرنامج",
            "You must change the default password before using the application",
        ));
    }

    if !allowed.is_empty() && !allowed.iter().any(|role| *role == user.role) {
        return Err(forbidden());
    }

    Ok(user)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn setup_pool() -> Result<DbPool, AppError> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .map_err(AppError::from)?;

        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .map_err(|e| {
                AppError::new(
                    "TEST_MIGRATE_FAILED",
                    "فشل تشغيل migrations للاختبار",
                    &format!("Test migrations failed: {e}"),
                )
            })?;

        sqlx::query(
            "INSERT INTO users (id, name, username, password_hash, role, is_active, must_change_password) VALUES
             (1, 'Admin', 'admin', 'hash', 'admin', 1, 0),
             (2, 'Cashier', 'cashier', 'hash', 'cashier', 1, 0),
             (3, 'Gone', 'gone', 'hash', 'cashier', 0, 0),
             (4, 'Must Change', 'must-change', 'hash', 'cashier', 1, 1)",
        )
        .execute(&pool)
        .await?;

        Ok(pool)
    }

    fn store_with(token: &str, user_id: i64) -> SessionStore {
        let store = SessionStore::default();
        store.insert(token.to_owned(), user_id);
        store
    }

    #[tokio::test]
    async fn accepts_valid_token_with_allowed_role() {
        let pool = setup_pool().await.unwrap();
        let store = store_with("tok-admin", 1);

        let user = require_role(&store, &pool, Some("tok-admin".into()), ADMIN_ONLY)
            .await
            .unwrap();

        assert_eq!(user.id, 1);
        assert_eq!(user.role, "admin");
    }

    #[tokio::test]
    async fn any_role_accepts_every_authenticated_user() {
        let pool = setup_pool().await.unwrap();
        let store = store_with("tok-cashier", 2);

        let user = require_role(&store, &pool, Some("tok-cashier".into()), ANY_ROLE)
            .await
            .unwrap();

        assert_eq!(user.role, "cashier");
    }

    #[tokio::test]
    async fn rejects_missing_token() {
        let pool = setup_pool().await.unwrap();
        let store = SessionStore::default();

        let error = require_role(&store, &pool, None, ANY_ROLE).await.unwrap_err();
        assert_eq!(error.code, "UNAUTHENTICATED");
    }

    #[tokio::test]
    async fn rejects_unknown_token() {
        let pool = setup_pool().await.unwrap();
        let store = SessionStore::default();

        let error = require_role(&store, &pool, Some("forged".into()), ANY_ROLE)
            .await
            .unwrap_err();
        assert_eq!(error.code, "UNAUTHENTICATED");
    }

    #[tokio::test]
    async fn rejects_insufficient_role() {
        let pool = setup_pool().await.unwrap();
        let store = store_with("tok-cashier", 2);

        let error = require_role(&store, &pool, Some("tok-cashier".into()), ADMIN_ONLY)
            .await
            .unwrap_err();
        assert_eq!(error.code, "FORBIDDEN");
    }

    #[tokio::test]
    async fn blocks_default_password_accounts_until_password_is_changed() {
        let pool = setup_pool().await.unwrap();
        let store = store_with("tok-force", 4);

        let error = require_role(&store, &pool, Some("tok-force".into()), ANY_ROLE)
            .await
            .unwrap_err();

        assert_eq!(error.code, "PASSWORD_CHANGE_REQUIRED");

        let user = require_user(&store, &pool, Some("tok-force".into()))
            .await
            .unwrap();
        assert_eq!(user.must_change_password, 1);
    }

    #[tokio::test]
    async fn rejects_and_evicts_deactivated_user() {
        let pool = setup_pool().await.unwrap();
        let store = store_with("tok-gone", 3);

        let error = require_role(&store, &pool, Some("tok-gone".into()), ANY_ROLE)
            .await
            .unwrap_err();

        assert_eq!(error.code, "UNAUTHENTICATED");
        assert!(store.user_id_for("tok-gone").is_none());
    }
}
