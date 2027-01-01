use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tauri::State;

use crate::{
    commands::{auth::SessionStore, guard},
    db::DbPool,
    errors::AppError,
};

#[derive(Debug, Serialize, FromRow)]
pub struct Warehouse {
    pub id: i64,
    pub code: String,
    pub name_ar: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub is_main: i64,
    pub is_active: i64,
    pub created_at: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct WarehouseStockRow {
    pub warehouse_id: i64,
    pub warehouse_name: String,
    pub item_id: i64,
    pub item_name_ar: String,
    pub barcode: Option<String>,
    pub quantity: i64,
    pub total_stock: i64,
    pub min_stock: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct StockTransferSummary {
    pub id: i64,
    pub transfer_no: String,
    pub from_warehouse_id: i64,
    pub from_warehouse_name: String,
    pub to_warehouse_id: i64,
    pub to_warehouse_name: String,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub item_count: i64,
    pub total_units: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWarehousePayload {
    pub code: String,
    pub name_ar: String,
    pub address: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferLinePayload {
    pub item_id: i64,
    pub quantity: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTransferPayload {
    pub from_warehouse_id: i64,
    pub to_warehouse_id: i64,
    pub notes: Option<String>,
    pub items: Vec<TransferLinePayload>,
}

#[tauri::command]
pub async fn list_warehouses(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<Vec<Warehouse>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_CASHIER).await?;
    sqlx::query_as::<_, Warehouse>(
        "SELECT id,code,name_ar,address,phone,is_main,is_active,created_at
         FROM warehouses WHERE is_active=1 ORDER BY is_main DESC,name_ar ASC",
    )
    .fetch_all(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn create_warehouse(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    payload: CreateWarehousePayload,
) -> Result<Warehouse, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    let code = payload.code.trim();
    let name = payload.name_ar.trim();
    if code.is_empty() || name.is_empty() {
        return Err(AppError::validation("كود المخزن واسم المخزن مطلوبان"));
    }
    let result = sqlx::query(
        "INSERT INTO warehouses(code,name_ar,address,phone,is_main,is_active)
         VALUES(?,?,?, ?,0,1)",
    )
    .bind(code)
    .bind(name)
    .bind(payload.address.as_deref().map(str::trim).filter(|v| !v.is_empty()))
    .bind(payload.phone.as_deref().map(str::trim).filter(|v| !v.is_empty()))
    .execute(&*pool)
    .await?;

    sqlx::query_as::<_, Warehouse>(
        "SELECT id,code,name_ar,address,phone,is_main,is_active,created_at FROM warehouses WHERE id=?",
    )
    .bind(result.last_insert_rowid())
    .fetch_one(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn list_warehouse_stock(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    warehouse_id: Option<i64>,
    search: Option<String>,
) -> Result<Vec<WarehouseStockRow>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_CASHIER).await?;
    let search = search.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    sqlx::query_as::<_, WarehouseStockRow>(
        "SELECT w.id AS warehouse_id,w.name_ar AS warehouse_name,
                i.id AS item_id,i.name_ar AS item_name_ar,i.barcode,
                COALESCE(ws.quantity,0) AS quantity,i.current_stock AS total_stock,
                i.min_stock
         FROM warehouses w
         CROSS JOIN items i
         LEFT JOIN warehouse_stock ws ON ws.warehouse_id=w.id AND ws.item_id=i.id
         WHERE w.is_active=1 AND i.is_active=1
           AND (? IS NULL OR w.id=?)
           AND (? IS NULL OR i.name_ar LIKE '%' || ? || '%' OR i.barcode=?)
           AND (COALESCE(ws.quantity,0) <> 0 OR i.min_stock > 0)
         ORDER BY w.is_main DESC,i.name_ar ASC",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(search.as_deref())
    .bind(search.as_deref())
    .bind(search.as_deref())
    .fetch_all(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn transfer_stock(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    payload: CreateTransferPayload,
) -> Result<i64, AppError> {
    let user = guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_CASHIER).await?;
    if payload.from_warehouse_id <= 0
        || payload.to_warehouse_id <= 0
        || payload.from_warehouse_id == payload.to_warehouse_id
    {
        return Err(AppError::validation("اختر مخزنين مختلفين للتحويل"));
    }
    if payload.items.is_empty() {
        return Err(AppError::validation("أضف صنفًا واحدًا على الأقل للتحويل"));
    }

    let mut tx = pool.begin().await?;
    let active_warehouses: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM warehouses WHERE id IN (?,?) AND is_active=1",
    )
    .bind(payload.from_warehouse_id)
    .bind(payload.to_warehouse_id)
    .fetch_one(&mut *tx)
    .await?;
    if active_warehouses != 2 {
        return Err(AppError::validation("أحد المخزنين غير موجود أو غير نشط"));
    }

    let transfer_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM stock_transfers")
            .fetch_one(&mut *tx)
            .await?;
    let transfer_no = format!("TRF-{:06}", transfer_count + 1);
    let notes = payload.notes.as_deref().map(str::trim).filter(|v| !v.is_empty());

    let result = sqlx::query(
        "INSERT INTO stock_transfers(transfer_no,from_warehouse_id,to_warehouse_id,status,notes,created_by)
         VALUES(?,?,?,'posted',?,?)",
    )
    .bind(&transfer_no)
    .bind(payload.from_warehouse_id)
    .bind(payload.to_warehouse_id)
    .bind(notes)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    let transfer_id = result.last_insert_rowid();

    let mut seen = std::collections::HashSet::new();
    for line in &payload.items {
        if line.item_id <= 0 || line.quantity <= 0 || !seen.insert(line.item_id) {
            return Err(AppError::validation("الأصناف يجب أن تكون صحيحة وغير مكررة والكمية موجبة"));
        }
        let item: Option<(String,)> = sqlx::query_as(
            "SELECT name_ar FROM items WHERE id=? AND is_active=1",
        )
        .bind(line.item_id)
        .fetch_optional(&mut *tx)
        .await?;
        if item.is_none() {
            return Err(AppError::not_found("الصنف"));
        }

        let available: i64 = sqlx::query_scalar(
            "SELECT COALESCE(quantity,0) FROM warehouse_stock WHERE warehouse_id=? AND item_id=?",
        )
        .bind(payload.from_warehouse_id)
        .bind(line.item_id)
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or(0);
        if available < line.quantity {
            return Err(AppError::validation("الكمية المتاحة في المخزن المصدر لا تكفي للتحويل"));
        }

        sqlx::query(
            "INSERT INTO stock_transfer_items(transfer_id,item_id,quantity) VALUES(?,?,?)",
        )
        .bind(transfer_id)
        .bind(line.item_id)
        .bind(line.quantity)
        .execute(&mut *tx)
        .await?;

        // Stock movements are the only source that changes warehouse balances.
        // Transfer-out and transfer-in net to zero at item aggregate level.
        for (warehouse_id, delta, direction) in [
            (payload.from_warehouse_id, -line.quantity, "transfer_out"),
            (payload.to_warehouse_id, line.quantity, "transfer_in"),
        ] {
            sqlx::query(
                "INSERT INTO stock_movements(item_id,delta,movement_type,reference_id,reference_type,notes,warehouse_id)
                 VALUES(?,?,'adjustment',?,?,?,?)",
            )
            .bind(line.item_id)
            .bind(delta)
            .bind(transfer_id)
            .bind(direction)
            .bind(notes)
            .bind(warehouse_id)
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;
    Ok(transfer_id)
}

#[tauri::command]
pub async fn list_stock_transfers(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<Vec<StockTransferSummary>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_CASHIER).await?;
    sqlx::query_as::<_, StockTransferSummary>(
        "SELECT st.id,st.transfer_no,st.from_warehouse_id,fw.name_ar AS from_warehouse_name,
                st.to_warehouse_id,tw.name_ar AS to_warehouse_name,st.status,st.notes,st.created_at,
                COUNT(sti.id) AS item_count,COALESCE(SUM(sti.quantity),0) AS total_units
         FROM stock_transfers st
         JOIN warehouses fw ON fw.id=st.from_warehouse_id
         JOIN warehouses tw ON tw.id=st.to_warehouse_id
         LEFT JOIN stock_transfer_items sti ON sti.transfer_id=st.id
         GROUP BY st.id ORDER BY st.id DESC LIMIT 200",
    )
    .fetch_all(&*pool)
    .await
    .map_err(Into::into)
}


#[derive(Debug, Serialize, FromRow)]
pub struct StockCountSummary {
    pub id: i64,
    pub count_no: String,
    pub warehouse_id: i64,
    pub warehouse_name: String,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub line_count: i64,
    pub counted_line_count: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct StockCountLine {
    pub id: i64,
    pub count_id: i64,
    pub item_id: i64,
    pub item_name_ar: String,
    pub barcode: Option<String>,
    pub expected_quantity: i64,
    pub counted_quantity: Option<i64>,
    pub difference: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateStockCountPayload {
    pub warehouse_id: i64,
    pub notes: Option<String>,
}

#[tauri::command]
pub async fn create_stock_count(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    payload: CreateStockCountPayload,
) -> Result<i64, AppError> {
    let user = guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_CASHIER).await?;
    let mut tx = pool.begin().await?;

    let warehouse_active: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM warehouses WHERE id=? AND is_active=1",
    )
    .bind(payload.warehouse_id)
    .fetch_one(&mut *tx)
    .await?;
    if warehouse_active == 0 {
        return Err(AppError::not_found("المخزن"));
    }

    let count_number: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(id),0)+1 FROM stock_count_sessions",
    )
    .fetch_one(&mut *tx)
    .await?;
    let count_no = format!("CNT-{:06}", count_number);
    let result = sqlx::query(
        "INSERT INTO stock_count_sessions(count_no,warehouse_id,status,notes,created_by)
         VALUES(?,?,'draft',?,?)",
    )
    .bind(count_no)
    .bind(payload.warehouse_id)
    .bind(payload.notes.as_deref().map(str::trim).filter(|v| !v.is_empty()))
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    let count_id = result.last_insert_rowid();

    sqlx::query(
        "INSERT INTO stock_count_lines(count_id,item_id,expected_quantity)
         SELECT ?,i.id,COALESCE(ws.quantity,0)
         FROM items i
         LEFT JOIN warehouse_stock ws ON ws.item_id=i.id AND ws.warehouse_id=?
         WHERE i.is_active=1",
    )
    .bind(count_id)
    .bind(payload.warehouse_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(count_id)
}

#[tauri::command]
pub async fn list_stock_counts(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<Vec<StockCountSummary>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_CASHIER).await?;
    sqlx::query_as::<_, StockCountSummary>(
        "SELECT sc.id,sc.count_no,sc.warehouse_id,w.name_ar AS warehouse_name,
                sc.status,sc.notes,sc.created_at,
                COUNT(scl.id) AS line_count,
                SUM(CASE WHEN scl.counted_quantity IS NOT NULL THEN 1 ELSE 0 END) AS counted_line_count
         FROM stock_count_sessions sc
         JOIN warehouses w ON w.id=sc.warehouse_id
         LEFT JOIN stock_count_lines scl ON scl.count_id=sc.id
         GROUP BY sc.id
         ORDER BY sc.id DESC LIMIT 100",
    )
    .fetch_all(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn get_stock_count_lines(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    count_id: i64,
) -> Result<Vec<StockCountLine>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_CASHIER).await?;
    sqlx::query_as::<_, StockCountLine>(
        "SELECT scl.id,scl.count_id,scl.item_id,i.name_ar AS item_name_ar,i.barcode,
                scl.expected_quantity,scl.counted_quantity,scl.difference
         FROM stock_count_lines scl
         JOIN items i ON i.id=scl.item_id
         WHERE scl.count_id=?
         ORDER BY i.name_ar ASC",
    )
    .bind(count_id)
    .fetch_all(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn set_stock_count_quantity(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    line_id: i64,
    counted_quantity: i64,
) -> Result<bool, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_CASHIER).await?;
    if counted_quantity < 0 {
        return Err(AppError::validation("الكمية الفعلية لا يمكن أن تكون سالبة"));
    }

    let mut tx = pool.begin().await?;
    let line: Option<(i64, i64, String)> = sqlx::query_as(
        "SELECT scl.count_id,scl.expected_quantity,sc.status
         FROM stock_count_lines scl
         JOIN stock_count_sessions sc ON sc.id=scl.count_id
         WHERE scl.id=?",
    )
    .bind(line_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((count_id, expected, status)) = line else {
        return Err(AppError::not_found("سطر الجرد"));
    };
    if !matches!(status.as_str(), "draft" | "counted") {
        return Err(AppError::validation("جلسة الجرد مغلقة ولا تقبل تعديلات"));
    }

    sqlx::query(
        "UPDATE stock_count_lines SET counted_quantity=?,difference=? WHERE id=?",
    )
    .bind(counted_quantity)
    .bind(counted_quantity - expected)
    .bind(line_id)
    .execute(&mut *tx)
    .await?;

    let remaining: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM stock_count_lines WHERE count_id=? AND counted_quantity IS NULL",
    )
    .bind(count_id)
    .fetch_one(&mut *tx)
    .await?;
    let new_status = if remaining == 0 { "counted" } else { "draft" };
    sqlx::query("UPDATE stock_count_sessions SET status=? WHERE id=?")
        .bind(new_status)
        .bind(count_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(true)
}

#[tauri::command]
pub async fn post_stock_count(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    count_id: i64,
) -> Result<bool, AppError> {
    let _user = guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    let mut tx = pool.begin().await?;

    let count: Option<(i64, String)> = sqlx::query_as(
        "SELECT warehouse_id,status FROM stock_count_sessions WHERE id=?",
    )
    .bind(count_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((warehouse_id, status)) = count else {
        return Err(AppError::not_found("جلسة الجرد"));
    };
    if !matches!(status.as_str(), "draft" | "counted") {
        return Err(AppError::validation("جلسة الجرد ليست قابلة للترحيل"));
    }

    let incomplete: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM stock_count_lines WHERE count_id=? AND counted_quantity IS NULL",
    )
    .bind(count_id)
    .fetch_one(&mut *tx)
    .await?;
    if incomplete > 0 {
        return Err(AppError::validation("أكمل تسجيل الكميات الفعلية لكل الأصناف أولًا"));
    }

    let lines = sqlx::query_as::<_, (i64, i64)>(
        "SELECT item_id,difference FROM stock_count_lines
         WHERE count_id=? AND COALESCE(difference,0) <> 0",
    )
    .bind(count_id)
    .fetch_all(&mut *tx)
    .await?;

    for (item_id, delta) in lines {
        sqlx::query(
            "UPDATE items SET current_stock=current_stock+?,updated_at=datetime('now') WHERE id=?",
        )
        .bind(delta)
        .bind(item_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO stock_movements(item_id,delta,movement_type,reference_id,reference_type,notes,warehouse_id)
             VALUES(?,?,'adjustment',?,'stock_count','تسوية جرد مرحّلة',?)",
        )
        .bind(item_id)
        .bind(delta)
        .bind(count_id)
        .bind(warehouse_id)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        "UPDATE stock_count_sessions SET status='posted',posted_at=datetime('now') WHERE id=?",
    )
    .bind(count_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(true)
}
