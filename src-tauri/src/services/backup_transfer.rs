use std::{fs, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Column, Connection, Row, TypeInfo, ValueRef};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use crate::{db::DbPool, errors::AppError};

const JSON_BACKUP_FORMAT: &str = "hesabak-erp-json-backup";
const JSON_BACKUP_VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
struct JsonDatabaseBackup {
    format: String,
    format_version: u32,
    application: String,
    created_at: String,
    tables: Vec<JsonTable>,
}

#[derive(Debug, Serialize, Deserialize)]
struct JsonTable {
    name: String,
    columns: Vec<String>,
    rows: Vec<Vec<Value>>,
}

fn io_error(code: &str, message: &str, detail: impl std::fmt::Display) -> AppError {
    AppError::new(code, message, &detail.to_string())
}

fn quote_identifier(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

fn unique_stamp() -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos()).unwrap_or_default();
    format!("{}_{}", chrono::Local::now().format("%Y%m%d_%H%M%S"), nanos)
}

async fn table_names(pool: &DbPool) -> Result<Vec<String>, AppError> {
    let rows = sqlx::query(
        "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name"
    ).fetch_all(pool).await?;
    rows.into_iter().map(|row| row.try_get::<String, _>("name").map_err(AppError::from)).collect()
}

async fn table_columns(pool: &DbPool, table: &str) -> Result<Vec<String>, AppError> {
    let sql = format!("PRAGMA table_info({})", quote_identifier(table));
    let rows = sqlx::query(&sql).fetch_all(pool).await?;
    rows.into_iter().map(|row| row.try_get::<String, _>("name").map_err(AppError::from)).collect()
}

fn row_value(row: &sqlx::sqlite::SqliteRow, index: usize) -> Result<Value, AppError> {
    let raw = row.try_get_raw(index)?;
    if raw.is_null() {
        return Ok(Value::Null);
    }
    let kind = raw.type_info().name().to_ascii_uppercase();
    let value = match kind.as_str() {
        "INTEGER" => Value::from(row.try_get::<i64, _>(index)?),
        "REAL" => {
            let number = row.try_get::<f64, _>(index)?;
            serde_json::Number::from_f64(number).map(Value::Number).unwrap_or(Value::Null)
        }
        "BLOB" => Value::Array(
            row.try_get::<Vec<u8>, _>(index)?.into_iter().map(Value::from).collect()
        ),
        _ => Value::String(row.try_get::<String, _>(index)?),
    };
    Ok(value)
}

pub async fn export_json(pool: &DbPool, path: &Path) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    let names = table_names(pool).await?;
    let mut tables = Vec::with_capacity(names.len());

    for name in names {
        let columns = table_columns(&pool, &name).await?;
        let sql = format!("SELECT * FROM {}", quote_identifier(&name));
        let rows = sqlx::query(&sql).fetch_all(&mut *tx).await?;
        let mut records = Vec::with_capacity(rows.len());
        for row in rows {
            let mut record = Vec::with_capacity(columns.len());
            for index in 0..columns.len() {
                record.push(row_value(&row, index)?);
            }
            records.push(record);
        }
        tables.push(JsonTable { name, columns, rows: records });
    }
    tx.commit().await?;

    let backup = JsonDatabaseBackup {
        format: JSON_BACKUP_FORMAT.to_owned(),
        format_version: JSON_BACKUP_VERSION,
        application: "Hesabak ERP".to_owned(),
        created_at: chrono::Local::now().to_rfc3339(),
        tables,
    };
    let bytes = serde_json::to_vec_pretty(&backup)
        .map_err(|error| io_error("JSON_BACKUP_FAILED", "تعذر تجهيز نسخة JSON", error))?;
    write_atomic(path, &bytes)?;
    Ok(())
}

pub async fn export_csv(pool: &DbPool, path: &Path) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    let names = table_names(pool).await?;
    let mut writer = csv::Writer::from_path(path)
        .map_err(|error| io_error("CSV_BACKUP_FAILED", "تعذر إنشاء نسخة CSV", error))?;
    writer.write_record(["table_name", "row_number", "record_json"])
        .map_err(|error| io_error("CSV_BACKUP_FAILED", "تعذر كتابة نسخة CSV", error))?;

    for name in names {
        let columns = table_columns(pool, &name).await?;
        let sql = format!("SELECT * FROM {}", quote_identifier(&name));
        let rows = sqlx::query(&sql).fetch_all(&mut *tx).await?;
        for (row_number, row) in rows.iter().enumerate() {
            let mut record = serde_json::Map::new();
            for (index, column) in columns.iter().enumerate() {
                record.insert(column.clone(), row_value(row, index)?);
            }
            let json = serde_json::to_string(&Value::Object(record))
                .map_err(|error| io_error("CSV_BACKUP_FAILED", "تعذر ترميز سجل CSV", error))?;
            writer.write_record([name.as_str(), &row_number.to_string(), &json])
                .map_err(|error| io_error("CSV_BACKUP_FAILED", "تعذر كتابة سجل CSV", error))?;
        }
    }
    tx.commit().await?;
    writer.flush().map_err(|error| io_error("CSV_BACKUP_FAILED", "تعذر إكمال ملف CSV", error))?;
    Ok(())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let temp = path.with_extension(format!("{}.tmp", path.extension().and_then(|e| e.to_str()).unwrap_or("backup")));
    fs::write(&temp, bytes)
        .map_err(|error| io_error("BACKUP_WRITE_FAILED", "تعذر حفظ ملف النسخة الاحتياطية", error))?;
    fs::rename(&temp, path).or_else(|_| {
        fs::copy(&temp, path)?;
        fs::remove_file(&temp)?;
        Ok::<(), std::io::Error>(())
    }).map_err(|error| io_error("BACKUP_WRITE_FAILED", "تعذر اعتماد ملف النسخة الاحتياطية", error))?;
    Ok(())
}

fn bind_value<'q>(
    query: sqlx::query::Query<'q, sqlx::Sqlite, sqlx::sqlite::SqliteArguments<'q>>,
    value: &Value,
) -> sqlx::query::Query<'q, sqlx::Sqlite, sqlx::sqlite::SqliteArguments<'q>>
{
    match value {
        Value::Null => query.bind(Option::<String>::None),
        Value::Bool(value) => query.bind(if *value { 1_i64 } else { 0_i64 }),
        Value::Number(value) if value.is_i64() => query.bind(value.as_i64().unwrap_or_default()),
        Value::Number(value) if value.is_u64() => query.bind(value.as_u64().unwrap_or_default() as i64),
        Value::Number(value) => query.bind(value.as_f64().unwrap_or_default()),
        Value::String(value) => query.bind(value.clone()),
        Value::Array(values) if values.iter().all(|v| v.as_u64().map(|n| n <= 255).unwrap_or(false)) => {
            query.bind(values.iter().map(|v| v.as_u64().unwrap_or_default() as u8).collect::<Vec<u8>>())
        }
        other => query.bind(other.to_string()),
    }
}

async fn populate_json_database(pool: &DbPool, backup: &JsonDatabaseBackup, preserved_backup_dir: &str) -> Result<(), AppError> {
    let current_tables = table_names(pool).await?;
    let current_set: std::collections::HashSet<String> = current_tables.iter().cloned().collect();
    let mut available_columns = std::collections::HashMap::new();
    for table in &current_tables {
        available_columns.insert(table.clone(), table_columns(pool, table).await?);
    }

    // Temporarily remove triggers on the isolated staging database. This is
    // essential for append-only audit tables; every trigger is restored before
    // the staged database can be committed.
    let trigger_rows = sqlx::query("SELECT name, sql FROM sqlite_master WHERE type='trigger' AND sql IS NOT NULL")
        .fetch_all(pool).await?;
    let mut triggers = Vec::new();
    for row in trigger_rows {
        triggers.push((row.try_get::<String, _>("name")?, row.try_get::<String, _>("sql")?));
    }
    for (name, _) in &triggers {
        sqlx::query(&format!("DROP TRIGGER IF EXISTS {}", quote_identifier(name)))
            .execute(pool).await?;
    }

    let result = async {
        let mut connection = pool.acquire().await?;
        sqlx::query("PRAGMA foreign_keys=OFF").execute(&mut *connection).await?;
        let mut tx = connection.begin().await?;

        for table in &current_tables {
            sqlx::query(&format!("DELETE FROM {}", quote_identifier(table)))
                .execute(&mut *tx).await?;
        }

        for table in &backup.tables {
            if !current_set.contains(&table.name) || table.columns.is_empty() {
                continue;
            }
            let available = available_columns.get(&table.name).expect("table schema was collected");
            let selected: Vec<(usize, String)> = table.columns.iter().enumerate()
                .filter(|(_, name)| available.contains(name))
                .map(|(index, name)| (index, name.clone()))
                .collect();
            if selected.is_empty() { continue; }

            let column_sql = selected.iter().map(|(_, name)| quote_identifier(name)).collect::<Vec<_>>().join(",");
            let placeholders = vec!["?"; selected.len()].join(",");
            let sql = format!("INSERT INTO {} ({}) VALUES ({})", quote_identifier(&table.name), column_sql, placeholders);

            for record in &table.rows {
                if record.len() != table.columns.len() {
                    return Err(AppError::new("INVALID_JSON_BACKUP", "ملف JSON غير مكتمل أو تالف", "A JSON backup row has an invalid column count"));
                }
                let mut query = sqlx::query(&sql);
                for (index, _) in &selected {
                    query = bind_value(query, &record[*index]);
                }
                query.execute(&mut *tx).await.map_err(|error| {
                    io_error("JSON_RESTORE_FAILED", "تعذر استيراد بيانات JSON؛ لم يتم اعتماد الاستيراد", error)
                })?;
            }
        }

        if current_set.contains("settings") {
            sqlx::query("INSERT INTO settings(key,value,updated_at) VALUES('backup_directory', ?, datetime('now')) ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=datetime('now')")
                .bind(preserved_backup_dir).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok::<(), AppError>(())
    }.await;

    // Recreate all original trigger SQL even if data import fails; staging is
    // disposable, but returning an accurate error helps diagnose the bad file.
    for (_, sql) in &triggers {
        sqlx::query(sql).execute(pool).await?;
    }
    result
}

async fn validate_database(path: &Path) -> Result<(), AppError> {
    let options = SqliteConnectOptions::new().filename(path).read_only(true).foreign_keys(true);
    let pool = SqlitePoolOptions::new().max_connections(1).connect_with(options).await
        .map_err(|error| io_error("INVALID_SQLITE_BACKUP", "ملف SQLite لا يمكن فتحه", error))?;
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check").fetch_one(&pool).await
        .map_err(|error| io_error("INVALID_SQLITE_BACKUP", "تعذر فحص سلامة قاعدة البيانات", error))?;
    if integrity != "ok" {
        pool.close().await;
        return Err(AppError::new("INVALID_SQLITE_BACKUP", "قاعدة البيانات المستوردة غير سليمة", &integrity));
    }
    for required in ["settings", "users", "customers", "items", "invoices", "_sqlx_migrations"] {
        let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?")
            .bind(required).fetch_one(&pool).await?;
        if exists == 0 {
            pool.close().await;
            return Err(AppError::new("INVALID_SQLITE_BACKUP", "ملف SQLite لا يحتوي جداول حسابك الأساسية", &format!("Missing required table: {required}")));
        }
    }
    let foreign_key_violations = sqlx::query("PRAGMA foreign_key_check").fetch_all(&pool).await?;
    if !foreign_key_violations.is_empty() {
        pool.close().await;
        return Err(AppError::new("INVALID_SQLITE_BACKUP", "قاعدة البيانات تحتوي علاقات غير سليمة", "SQLite foreign_key_check failed"));
    }
    pool.close().await;
    Ok(())
}

fn replace_database_file(source: &Path, target: &Path) -> Result<(), AppError> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let sidecar = PathBuf::from(format!("{}{}", target.display(), suffix));
        let _ = fs::remove_file(sidecar);
    }
    let staged = target.with_file_name(format!("hesabak_restore_{}.db", unique_stamp()));
    fs::copy(source, &staged)
        .map_err(|error| io_error("RESTORE_FAILED", "تعذر تجهيز قاعدة البيانات المستوردة", error))?;
    if target.exists() {
        fs::remove_file(target)
            .map_err(|error| io_error("RESTORE_FAILED", "تعذر استبدال قاعدة البيانات الحالية بعد حفظ نسخة أمان", error))?;
    }
    fs::rename(&staged, target).or_else(|_| {
        fs::copy(&staged, target)?;
        fs::remove_file(&staged)?;
        Ok::<(), std::io::Error>(())
    }).map_err(|error| io_error("RESTORE_FAILED", "تعذر اعتماد قاعدة البيانات المستوردة", error))?;
    Ok(())
}

pub async fn import_json(pool: &DbPool, current_db_path: &Path, source: &Path, backup_dir: &Path) -> Result<(), AppError> {
    let bytes = fs::read(source)
        .map_err(|error| io_error("JSON_IMPORT_FAILED", "تعذر قراءة ملف JSON", error))?;
    let backup: JsonDatabaseBackup = serde_json::from_slice(&bytes)
        .map_err(|error| io_error("INVALID_JSON_BACKUP", "ملف JSON غير صالح أو ليس نسخة حسابك الاحتياطية", error))?;
    if backup.format != JSON_BACKUP_FORMAT || backup.format_version != JSON_BACKUP_VERSION || backup.application != "Hesabak ERP" {
        return Err(AppError::new("UNSUPPORTED_JSON_BACKUP", "صيغة نسخة JSON غير مدعومة", "Unsupported JSON backup format, version or application"));
    }
    let mut seen_tables = std::collections::HashSet::new();
    for required in ["settings", "users", "customers", "items", "invoices", "_sqlx_migrations"] {
        if !backup.tables.iter().any(|table| table.name == required) {
            return Err(AppError::new("INVALID_JSON_BACKUP", "نسخة JSON لا تحتوي جداول حسابك الأساسية", &format!("Missing table: {required}")));
        }
    }
    for table in &backup.tables {
        if !seen_tables.insert(table.name.clone()) {
            return Err(AppError::new("INVALID_JSON_BACKUP", "ملف JSON يحتوي جدولًا مكررًا", &table.name));
        }
        if table.name.is_empty() || table.name.len() > 128 || table.name.contains('\0') {
            return Err(AppError::new("INVALID_JSON_BACKUP", "اسم جدول غير صالح داخل النسخة", "Invalid table identifier"));
        }
    }

    sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)").execute(pool).await?;
    let temp_path = current_db_path.with_file_name(format!("hesabak_json_import_{}.db", unique_stamp()));
    fs::copy(current_db_path, &temp_path)
        .map_err(|error| io_error("JSON_IMPORT_FAILED", "تعذر تجهيز قاعدة مؤقتة آمنة للاستيراد", error))?;
    let options = SqliteConnectOptions::new().filename(&temp_path).foreign_keys(false);
    let temp_pool = SqlitePoolOptions::new().max_connections(1).connect_with(options).await
        .map_err(|error| io_error("JSON_IMPORT_FAILED", "تعذر فتح قاعدة الاستيراد المؤقتة", error))?;

    let import_result = async {
        populate_json_database(&temp_pool, &backup, &backup_dir.to_string_lossy()).await?;
        let integrity: String = sqlx::query_scalar("PRAGMA integrity_check").fetch_one(&temp_pool).await?;
        if integrity != "ok" {
            return Err(AppError::new("JSON_RESTORE_FAILED", "فشل فحص سلامة البيانات بعد الاستيراد", &integrity));
        }
        let violations = sqlx::query("PRAGMA foreign_key_check").fetch_all(&temp_pool).await?;
        if !violations.is_empty() {
            return Err(AppError::new("JSON_RESTORE_FAILED", "النسخة تحتوي علاقات غير متوافقة؛ لم يتم استبدال البيانات", "Foreign key validation failed"));
        }
        Ok::<(), AppError>(())
    }.await;
    temp_pool.close().await;

    if let Err(error) = import_result {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }

    pool.close().await;
    replace_database_file(&temp_path, current_db_path)?;
    let _ = fs::remove_file(&temp_path);
    Ok(())
}

pub async fn import_sqlite(pool: &DbPool, current_db_path: &Path, source: &Path, backup_dir: &Path) -> Result<(), AppError> {
    validate_database(source).await?;
    let temp_path = current_db_path.with_file_name(format!("hesabak_sqlite_import_{}.db", unique_stamp()));
    fs::copy(source, &temp_path)
        .map_err(|error| io_error("SQLITE_IMPORT_FAILED", "تعذر تجهيز ملف SQLite للاستيراد", error))?;
    let temp_pool = SqlitePoolOptions::new().max_connections(1)
        .connect_with(SqliteConnectOptions::new().filename(&temp_path).foreign_keys(false))
        .await.map_err(|error| io_error("SQLITE_IMPORT_FAILED", "تعذر فتح النسخة المستوردة", error))?;
    sqlx::query("INSERT INTO settings(key,value,updated_at) VALUES('backup_directory', ?, datetime('now')) ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=datetime('now')")
        .bind(backup_dir.to_string_lossy().to_string()).execute(&temp_pool).await?;
    temp_pool.close().await;

    pool.close().await;
    replace_database_file(&temp_path, current_db_path)?;
    let _ = fs::remove_file(&temp_path);
    Ok(())
}
