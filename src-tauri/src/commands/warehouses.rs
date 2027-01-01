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
