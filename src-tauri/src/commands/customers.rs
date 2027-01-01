use sqlx::{QueryBuilder, Sqlite};
use tauri::State;

use crate::{
    commands::util::normalize_optional_string,
    db::DbPool,
    errors::AppError,
    models::import::CsvImportReport,
    models::customer::{CreateCustomerPayload, Customer, UpdateCustomerPayload},
};
use crate::commands::{auth::SessionStore, guard};
use crate::services::ledger::post_customer_balance_change;

#[derive(Debug, serde::Deserialize)]
struct CustomerCsvRow {
    name: String,
    phone: Option<String>,
    address: Option<String>,
    balance_millieme: Option<String>,
    credit_limit_millieme: Option<String>,
    notes: Option<String>,
}

fn validate_name(value: &str) -> Result<String, AppError> {
    let name = value.trim().to_owned();
    if name.is_empty() {
        return Err(AppError::validation("الاسم مطلوب"));
    }

    Ok(name)
}

async fn get_customer_by_id(pool: &DbPool, id: i64) -> Result<Customer, AppError> {
    sqlx::query_as::<_, Customer>("SELECT * FROM customers WHERE id = ? AND is_active = 1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::not_found("العميل"))
}

async fn list_customers_impl(
    pool: &DbPool,
    search: Option<String>,
) -> Result<Vec<Customer>, AppError> {
    let mut query = QueryBuilder::<Sqlite>::new(
        "SELECT * FROM customers WHERE is_active = 1",
    );

    if let Some(search) = normalize_optional_string(search) {
        query.push(" AND (name LIKE ");
        query.push_bind(format!("%{search}%"));
        query.push(" OR phone LIKE ");
        query.push_bind(format!("%{search}%"));
        query.push(")");
    }

    query.push(" ORDER BY name ASC");

    query
        .build_query_as::<Customer>()
        .fetch_all(pool)
        .await
        .map_err(Into::into)
}

async fn create_customer_impl(
    pool: &DbPool,
    payload: CreateCustomerPayload,
    created_by: Option<i64>,
) -> Result<Customer, AppError> {
    let name = validate_name(&payload.name)?;
    let opening_balance = payload.balance_millieme.unwrap_or(0);
    let mut tx = pool.begin().await?;

    let result = sqlx::query(
        r#"
        INSERT INTO customers (
          name,
          phone,
          address,
          balance_millieme,
          credit_limit_millieme,
          notes
        )
        VALUES (?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(name)
    .bind(normalize_optional_string(payload.phone))
    .bind(normalize_optional_string(payload.address))
    .bind(opening_balance)
    .bind(payload.credit_limit_millieme.unwrap_or(0))
    .bind(normalize_optional_string(payload.notes))
    .execute(&mut *tx)
    .await?;

    let customer_id = result.last_insert_rowid();
    if opening_balance != 0 {
        let adjustment = sqlx::query(
            "INSERT INTO opening_balance_adjustments(entity_type,entity_id,old_balance_millieme,new_balance_millieme,created_by)
             VALUES('customer',?,0,?,?)",
        )
        .bind(customer_id)
        .bind(opening_balance)
        .bind(created_by)
        .execute(&mut *tx)
        .await?;

        post_customer_balance_change(
            &mut tx,
            "customer_opening_balance",
            adjustment.last_insert_rowid(),
            0,
            opening_balance,
            created_by,
        )
        .await?;
    }
    tx.commit().await?;

    get_customer_by_id(pool, customer_id).await
}

async fn update_customer_impl(
    pool: &DbPool,
    id: i64,
    payload: UpdateCustomerPayload,
    created_by: Option<i64>,
) -> Result<Customer, AppError> {
    if let Some(name) = payload.name.as_ref() {
        validate_name(name)?;
    }

    let requested_balance = payload.balance_millieme;
    let mut tx = pool.begin().await?;
    let old_balance: Option<i64> = sqlx::query_scalar(
        "SELECT balance_millieme FROM customers WHERE id=? AND is_active=1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let old_balance = old_balance.ok_or_else(|| AppError::not_found("العميل"))?;

    let mut query = QueryBuilder::<Sqlite>::new("UPDATE customers SET ");
    let mut has_updates = false;

    let mut push_separator = |query: &mut QueryBuilder<Sqlite>| {
        if has_updates {
            query.push(", ");
        } else {
            has_updates = true;
        }
    };

    if let Some(name) = payload.name {
        push_separator(&mut query);
        query.push("name = ").push_bind(validate_name(&name)?);
    }

    if let Some(phone) = payload.phone {
        push_separator(&mut query);
        query
            .push("phone = ")
            .push_bind(normalize_optional_string(Some(phone)));
    }

    if let Some(address) = payload.address {
        push_separator(&mut query);
        query
            .push("address = ")
            .push_bind(normalize_optional_string(Some(address)));
    }

    if let Some(balance_millieme) = payload.balance_millieme {
        push_separator(&mut query);
        query
            .push("balance_millieme = ")
            .push_bind(balance_millieme);
    }

    if let Some(credit_limit_millieme) = payload.credit_limit_millieme {
        push_separator(&mut query);
        query
            .push("credit_limit_millieme = ")
            .push_bind(credit_limit_millieme);
    }

    if let Some(notes) = payload.notes {
        push_separator(&mut query);
        query
            .push("notes = ")
            .push_bind(normalize_optional_string(Some(notes)));
    }

    if !has_updates {
        tx.rollback().await?;
        return get_customer_by_id(pool, id).await;
    }

    query.push(" WHERE id = ");
    query.push_bind(id);
    query.push(" AND is_active = 1");

    let result = query.build().execute(&mut *tx).await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found("العميل"));
    }

    if let Some(new_balance) = requested_balance {
        if new_balance != old_balance {
            let adjustment = sqlx::query(
                "INSERT INTO opening_balance_adjustments(entity_type,entity_id,old_balance_millieme,new_balance_millieme,created_by)
                 VALUES('customer',?,?,?,?)",
            )
            .bind(id)
            .bind(old_balance)
            .bind(new_balance)
            .bind(created_by)
            .execute(&mut *tx)
            .await?;

            post_customer_balance_change(
                &mut tx,
                "customer_balance_adjustment",
                adjustment.last_insert_rowid(),
                old_balance,
                new_balance,
                created_by,
            )
            .await?;
        }
    }

    tx.commit().await?;
    get_customer_by_id(pool, id).await
}

async fn delete_customer_impl(pool: &DbPool, id: i64) -> Result<bool, AppError> {
    let result = sqlx::query("UPDATE customers SET is_active = 0 WHERE id = ? AND is_active = 1")
        .bind(id)
        .execute(pool)
        .await?;

    Ok(result.rows_affected() > 0)
}

async fn import_customers_csv_impl(
    pool: &DbPool,
    file_path: String,
    created_by: Option<i64>,
) -> Result<CsvImportReport, AppError> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .flexible(true)
        .from_path(&file_path)
        .map_err(|error| csv_error("الملف", &error.to_string()))?;

    let mut report = CsvImportReport::default();

    for (index, row) in reader.deserialize::<CustomerCsvRow>().enumerate() {
        match row {
            Ok(row) => {
                let balance_millieme = parse_optional_i64(row.balance_millieme.as_deref())?;
                let credit_limit_millieme = parse_optional_i64(row.credit_limit_millieme.as_deref())?;

                let payload = CreateCustomerPayload {
                    name: row.name,
                    phone: row.phone,
                    address: row.address,
                    balance_millieme,
                    credit_limit_millieme,
                    notes: row.notes,
                };

                match create_customer_impl(pool, payload, created_by).await {
                    Ok(_) => report.imported += 1,
                    Err(error) => {
                        report.skipped += 1;
                        report
                            .errors
                            .push(format!("السطر {}: {}", index + 2, error.message_ar));
                    }
                }
            }
            Err(error) => {
                report.skipped += 1;
                report
                    .errors
                    .push(format!("السطر {}: {error}", index + 2));
            }
        }
    }

    Ok(report)
}

fn parse_optional_i64(value: Option<&str>) -> Result<Option<i64>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };

    let trimmed = value.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        trimmed.parse::<i64>().map(Some).map_err(|_| {
            AppError::validation("قيمة رقمية غير صحيحة في ملف CSV")
        })
    }
}

fn csv_error(entity_ar: &str, message: &str) -> AppError {
    AppError::new(
        "CSV_IMPORT_ERROR",
        &format!("تعذر قراءة ملف {entity_ar}"),
        message,
    )
}

#[tauri::command]
pub async fn list_customers(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    search: Option<String>,
) -> Result<Vec<Customer>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;

    list_customers_impl(&pool, search).await
}

#[tauri::command]
pub async fn get_customer(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    id: i64,
) -> Result<Customer, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;

    get_customer_by_id(&pool, id).await
}

#[tauri::command]
pub async fn create_customer(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    payload: CreateCustomerPayload,
) -> Result<Customer, AppError> {
    let user = guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;

    create_customer_impl(&pool, payload, Some(user.id)).await
}

#[tauri::command]
pub async fn update_customer(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    id: i64,
    payload: UpdateCustomerPayload,
) -> Result<Customer, AppError> {
    let user = guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;

    update_customer_impl(&pool, id, payload, Some(user.id)).await
}

#[tauri::command]
pub async fn delete_customer(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    id: i64,
) -> Result<bool, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;

    delete_customer_impl(&pool, id).await
}

#[tauri::command]
pub async fn import_customers_csv(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    file_path: String,
) -> Result<CsvImportReport, AppError> {
    let user = guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;

    import_customers_csv_impl(&pool, file_path, Some(user.id)).await
}

#[cfg(test)]
mod tests {
    use sqlx::{
        sqlite::{SqliteConnectOptions, SqlitePoolOptions},
        ConnectOptions,
    };

    use super::*;

    async fn test_pool() -> Result<DbPool, AppError> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);

        let db_path = std::env::temp_dir().join(format!(
            "safqah-customers-test-{}-{}.db",
            std::process::id(),
            nanos
        ));

        let options = SqliteConnectOptions::new()
            .filename(&db_path)
            .create_if_missing(true)
            .disable_statement_logging();

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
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

        Ok(pool)
    }

    #[tokio::test]
    async fn customer_crud_flow_works() -> Result<(), AppError> {
        let pool = test_pool().await?;

        let created = create_customer_impl(
            &pool,
            CreateCustomerPayload {
                name: "عميل اختبار".to_owned(),
                phone: Some("0100".to_owned()),
                address: Some("القاهرة".to_owned()),
                balance_millieme: Some(12500),
                credit_limit_millieme: Some(50000),
                notes: Some("ملاحظات".to_owned()),
            },
            None,
        )
        .await?;
        assert_eq!(created.name, "عميل اختبار");

        let listed = list_customers_impl(&pool, Some("اختبار".to_owned())).await?;
        assert_eq!(listed.len(), 1);

        let fetched = get_customer_by_id(&pool, created.id).await?;
        assert_eq!(fetched.phone.as_deref(), Some("0100"));

        let updated = update_customer_impl(
            &pool,
            created.id,
            UpdateCustomerPayload {
                name: Some("عميل محدث".to_owned()),
                phone: Some("0111".to_owned()),
                address: None,
                balance_millieme: Some(20000),
                credit_limit_millieme: Some(75000),
                notes: Some(String::new()),
            },
            None,
        )
        .await?;
        assert_eq!(updated.name, "عميل محدث");
        assert_eq!(updated.balance_millieme, 20000);
        assert_eq!(updated.credit_limit_millieme, 75000);
        assert!(updated.notes.is_none());

        let receivables_balance: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(jl.debit_millieme-jl.credit_millieme),0)
             FROM journal_lines jl
             JOIN chart_of_accounts a ON a.id=jl.account_id
             JOIN journal_entries je ON je.id=jl.journal_entry_id
             WHERE a.code='1400' AND je.status='posted'",
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(receivables_balance, 20000);

        let opening_source_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM opening_balance_adjustments
             WHERE entity_type='customer' AND entity_id=?",
        )
        .bind(created.id)
        .fetch_one(&pool)
        .await?;
        assert_eq!(opening_source_count, 2);

        let deleted = delete_customer_impl(&pool, created.id).await?;
        assert!(deleted);

        let listed_after_delete = list_customers_impl(&pool, Some("محدث".to_owned())).await?;
        assert!(listed_after_delete.is_empty());

        Ok(())
    }
}
