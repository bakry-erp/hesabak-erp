use sqlx::{QueryBuilder, Sqlite, Transaction};
use tauri::State;

use crate::{
    commands::util::{
        build_document_number, item_not_found_error, load_text_setting, normalize_optional_string,
    },
    db::DbPool,
    errors::AppError,
    models::purchase::{
        CreatePurchasePayload, PurchaseDetail, PurchaseDetailRow, PurchaseFilters, PurchaseInvoice,
        PurchaseInvoiceRow, PurchaseItem, PurchaseItemDetail, PurchaseItemPayload, PurchaseSummary,
        ItemPurchaseHistory, ItemBasePriceRow, LastItemPurchaseRow, ItemPurchaseStatsRow,
        UpdatePurchasePayload,
    },
};
use crate::commands::{auth::SessionStore, guard};
use crate::services::ledger::{
    post_purchase_invoice, post_purchase_invoice_as, reverse_latest_purchase_entry,
};

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct PurchaseStats {
    total_count: i64,
    paid_count: i64,
    deferred_count: i64,
    total_purchases_millieme: i64,
}

#[derive(Debug, sqlx::FromRow)]
struct ActiveItem {
    id: i64,
}

async fn get_active_item(
    tx: &mut Transaction<'_, Sqlite>,
    item_id: i64,
) -> Result<ActiveItem, AppError> {
    sqlx::query_as::<_, ActiveItem>(
        "SELECT id FROM items WHERE id = ? AND is_active = 1",
    )
    .bind(item_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(item_not_found_error)
}

async fn get_purchase_by_id(pool: &DbPool, purchase_id: i64) -> Result<PurchaseInvoice, AppError> {
    let purchase =
        sqlx::query_as::<_, PurchaseInvoiceRow>("SELECT * FROM purchase_invoices WHERE id = ?")
            .bind(purchase_id)
            .fetch_one(pool)
            .await?;

    let items = sqlx::query_as::<_, PurchaseItem>(
        "SELECT * FROM purchase_items WHERE purchase_id = ? ORDER BY id ASC",
    )
    .bind(purchase_id)
    .fetch_all(pool)
    .await?;

    Ok(purchase.with_items(items))
}

fn compute_line_total(line: &PurchaseItemPayload) -> i64 {
    (line.unit_cost_millieme * line.qty).max(0)
}

fn validate_purchase_input(
    items: &[PurchaseItemPayload],
    global_discount_millieme: i64,
    paid_millieme: i64,
) -> Result<(), AppError> {
    if items.is_empty() {
        return Err(AppError::validation("أضف صنفًا واحدًا على الأقل"));
    }

    if global_discount_millieme < 0 || paid_millieme < 0 {
        return Err(AppError::validation("قيم المبالغ غير صحيحة"));
    }

    for item in items {
        if item.qty <= 0 || item.unit_cost_millieme < 0 {
            return Err(AppError::validation("بيانات الأصناف غير صحيحة"));
        }
    }

    Ok(())
}

fn validate_payload(payload: &CreatePurchasePayload) -> Result<(), AppError> {
    validate_purchase_input(
        &payload.items,
        payload.global_discount_millieme,
        payload.paid_millieme,
    )
}

fn purchase_status_and_paid(
    payment_method: &str,
    requested_paid: i64,
    total: i64,
) -> (&'static str, i64) {
    if payment_method == "deferred" {
        return ("deferred", 0);
    }

    if requested_paid >= total {
        ("paid", requested_paid)
    } else if requested_paid > 0 {
        ("partial", requested_paid)
    } else {
        ("deferred", 0)
    }
}

async fn list_purchases_impl(
    pool: &DbPool,
    filters: PurchaseFilters,
) -> Result<Vec<PurchaseSummary>, AppError> {
    let mut query = QueryBuilder::<Sqlite>::new(
        r#"
        SELECT
          purchase_invoices.id,
          purchase_invoices.invoice_number,
          purchase_invoices.supplier_id,
          suppliers.name AS supplier_name,
          purchase_invoices.total_millieme,
          purchase_invoices.paid_millieme,
          purchase_invoices.payment_method,
          purchase_invoices.status,
          purchase_invoices.created_at
        FROM purchase_invoices
        LEFT JOIN suppliers ON suppliers.id = purchase_invoices.supplier_id
        WHERE 1 = 1
        "#,
    );

    if let Some(date_from) = normalize_optional_string(filters.date_from) {
        query.push(" AND date(purchase_invoices.created_at) >= date(");
        query.push_bind(date_from);
        query.push(")");
    }

    if let Some(date_to) = normalize_optional_string(filters.date_to) {
        query.push(" AND date(purchase_invoices.created_at) <= date(");
        query.push_bind(date_to);
        query.push(")");
    }

    if let Some(supplier_id) = filters.supplier_id {
        query.push(" AND purchase_invoices.supplier_id = ");
        query.push_bind(supplier_id);
    }

    if let Some(status) = normalize_optional_string(filters.status) {
        query.push(" AND purchase_invoices.status = ");
        query.push_bind(status);
    }

    let limit = filters.limit.unwrap_or(50).clamp(1, 1000);
    let offset = filters.offset.unwrap_or(0).max(0);

    query.push(" ORDER BY purchase_invoices.created_at DESC, purchase_invoices.id DESC LIMIT ");
    query.push_bind(limit);
    query.push(" OFFSET ");
    query.push_bind(offset);

    query
        .build_query_as::<PurchaseSummary>()
        .fetch_all(pool)
        .await
        .map_err(Into::into)
}

pub(crate) async fn get_purchase_detail_impl(
    pool: &DbPool,
    purchase_id: i64,
) -> Result<PurchaseDetail, AppError> {
    let purchase = sqlx::query_as::<_, PurchaseDetailRow>(
        r#"
        SELECT
          purchase_invoices.id,
          purchase_invoices.invoice_number,
          purchase_invoices.supplier_id,
          suppliers.name AS supplier_name,
          purchase_invoices.session_id,
          purchase_invoices.subtotal_millieme,
          purchase_invoices.discount_millieme,
          purchase_invoices.total_millieme,
          purchase_invoices.paid_millieme,
          purchase_invoices.payment_method,
          purchase_invoices.status,
          purchase_invoices.notes,
          purchase_invoices.created_at
        FROM purchase_invoices
        LEFT JOIN suppliers ON suppliers.id = purchase_invoices.supplier_id
        WHERE purchase_invoices.id = ?
        "#,
    )
    .bind(purchase_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::not_found("الفاتورة"))?;

    let items = sqlx::query_as::<_, PurchaseItemDetail>(
        r#"
        SELECT
          purchase_items.id,
          purchase_items.purchase_id,
          purchase_items.item_id,
          items.name_ar AS item_name_ar,
          purchase_items.qty,
          purchase_items.unit_cost_millieme,
          purchase_items.suggested_sell_price_millieme,
          purchase_items.total_millieme
        FROM purchase_items
        JOIN items ON items.id = purchase_items.item_id
        WHERE purchase_items.purchase_id = ?
        ORDER BY purchase_items.id ASC
        "#,
    )
    .bind(purchase_id)
    .fetch_all(pool)
    .await?;

    Ok(purchase.with_items(items))
}

async fn create_purchase_invoice_impl(
    pool: &DbPool,
    payload: CreatePurchasePayload,
) -> Result<PurchaseInvoice, AppError> {
    create_purchase_invoice_impl_as(pool, payload, None).await
}

async fn create_purchase_invoice_impl_as(
    pool: &DbPool,
    payload: CreatePurchasePayload,
    created_by: Option<i64>,
) -> Result<PurchaseInvoice, AppError> {
    validate_payload(&payload)?;

    let mut tx = pool.begin().await?;

    let mut validated_items = Vec::with_capacity(payload.items.len());
    for item in &payload.items {
        let active_item = get_active_item(&mut tx, item.item_id).await?;
        validated_items.push(active_item);
    }

    let (purchase_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM purchase_invoices")
            .fetch_one(&mut *tx)
            .await?;
    let purchase_prefix = load_text_setting(pool, "purchase_prefix", "PUR").await?;
    let invoice_number = build_document_number(&purchase_prefix, purchase_count + 1);

    let subtotal_millieme: i64 = payload.items.iter().map(compute_line_total).sum();
    let total_millieme = (subtotal_millieme - payload.global_discount_millieme).max(0);
    let payment_method = payload.payment_method.trim().to_owned();
    let (status, paid_millieme) =
        purchase_status_and_paid(&payment_method, payload.paid_millieme, total_millieme);
    let notes = normalize_optional_string(payload.notes);

    let result = sqlx::query(
        r#"
        INSERT INTO purchase_invoices (
          invoice_number,
          supplier_id,
          session_id,
          subtotal_millieme,
          discount_millieme,
          total_millieme,
          paid_millieme,
          payment_method,
          status,
          notes
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&invoice_number)
    .bind(payload.supplier_id)
    .bind(payload.session_id)
    .bind(subtotal_millieme)
    .bind(payload.global_discount_millieme)
    .bind(total_millieme)
    .bind(paid_millieme)
    .bind(&payment_method)
    .bind(status)
    .bind(notes)
    .execute(&mut *tx)
    .await?;

    let purchase_id = result.last_insert_rowid();
    sqlx::query("UPDATE purchase_invoices SET stock_cost_version=1 WHERE id=?")
        .bind(purchase_id)
        .execute(&mut *tx)
        .await?;

    let mut discount_remaining = payload.global_discount_millieme;
    let mut subtotal_remaining = subtotal_millieme;
    for (index, (item, active_item)) in payload.items.iter().zip(validated_items.iter()).enumerate() {
        let line_total = compute_line_total(item);
        let allocated_discount = if index + 1 == payload.items.len() {
            discount_remaining
        } else if subtotal_remaining > 0 {
            i64::try_from(
                (i128::from(line_total) * i128::from(discount_remaining))
                    / i128::from(subtotal_remaining),
            )
            .map_err(|_| AppError::validation("خصم الفاتورة تجاوز النطاق المسموح"))?
        } else {
            0
        };
        discount_remaining -= allocated_discount;
        subtotal_remaining -= line_total;
        let net_inventory_value = (line_total - allocated_discount).max(0);
        sqlx::query(
            r#"
            INSERT INTO purchase_items (
              purchase_id,
              item_id,
              qty,
              unit_cost_millieme,
              suggested_sell_price_millieme,
              total_millieme
            )
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(purchase_id)
        .bind(item.item_id)
        .bind(item.qty)
        .bind(item.unit_cost_millieme)
        .bind(item.suggested_sell_price_millieme)
        .bind(line_total)
        .execute(&mut *tx)
        .await?;

        let (stock_before, average_before): (i64, i64) = sqlx::query_as(
            "SELECT current_stock,average_cost_millieme FROM items WHERE id=?",
        )
        .bind(active_item.id)
        .fetch_one(&mut *tx)
        .await?;
        let stock_after = stock_before + item.qty;
        let new_average_cost = if stock_after > 0 {
            let previous_value = i128::from(stock_before.max(0))
                * i128::from(average_before.max(0));
            let received_value = i128::from(net_inventory_value);
            i64::try_from((previous_value + received_value + i128::from(stock_after / 2)) / i128::from(stock_after))
                .map_err(|_| AppError::validation("متوسط تكلفة المخزون تجاوز النطاق المسموح"))?
        } else if item.qty > 0 {
            net_inventory_value / item.qty
        } else {
            0
        };

        sqlx::query(
            r#"
            UPDATE items SET
              current_stock = current_stock + ?,
              buy_price_millieme = ?,
              average_cost_millieme = ?,
              updated_at = datetime('now')
            WHERE id = ?
            "#,
        )
        .bind(item.qty)
        .bind(item.unit_cost_millieme)
        .bind(new_average_cost)
        .bind(active_item.id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO stock_movements (
              item_id,
              delta,
              movement_type,
              reference_id,
              reference_type
            )
            VALUES (?, ?, 'purchase', ?, 'purchase')
            "#,
        )
        .bind(active_item.id)
        .bind(item.qty)
        .bind(purchase_id)
        .execute(&mut *tx)
        .await?;
    }

    if payload.supplier_id.is_some() && matches!(status, "deferred" | "partial") {
        let remaining_millieme = total_millieme - paid_millieme;
        sqlx::query("UPDATE suppliers SET balance_millieme = balance_millieme + ? WHERE id = ?")
            .bind(remaining_millieme)
            .bind(payload.supplier_id)
            .execute(&mut *tx)
            .await?;
    }

    post_purchase_invoice(&mut tx, purchase_id, created_by).await?;

    tx.commit().await?;

    get_purchase_by_id(pool, purchase_id).await
}

async fn update_purchase_invoice_impl(
    pool: &DbPool,
    payload: UpdatePurchasePayload,
) -> Result<PurchaseInvoice, AppError> {
    update_purchase_invoice_impl_as(pool, payload, None).await
}

async fn update_purchase_invoice_impl_as(
    pool: &DbPool,
    payload: UpdatePurchasePayload,
    created_by: Option<i64>,
) -> Result<PurchaseInvoice, AppError> {
    validate_purchase_input(
        &payload.items,
        payload.global_discount_millieme,
        payload.paid_millieme,
    )?;

    let invoice_date = normalize_optional_string(payload.invoice_date);

    let mut tx = pool.begin().await?;

    // Load the existing invoice so we can reverse its previous effects.
    let existing = sqlx::query_as::<_, PurchaseInvoiceRow>(
        "SELECT * FROM purchase_invoices WHERE id = ?",
    )
    .bind(payload.purchase_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("الفاتورة"))?;

    let stock_cost_version: i64 = sqlx::query_scalar(
        "SELECT stock_cost_version FROM purchase_invoices WHERE id=?",
    )
    .bind(payload.purchase_id)
    .fetch_one(&mut *tx)
    .await?;
    if stock_cost_version != 1 {
        return Err(AppError::validation(
            "لا يمكن تعديل فاتورة شراء تاريخية بأمان قبل إعادة بناء تكلفتها المخزنية؛ استخدم مستند تسوية/مردود موثق بدل تغيير التكلفة السابقة",
        ));
    }

    let existing_items = sqlx::query_as::<_, PurchaseItem>(
        "SELECT * FROM purchase_items WHERE purchase_id = ? ORDER BY id ASC",
    )
    .bind(payload.purchase_id)
    .fetch_all(&mut *tx)
    .await?;

    let revision_source_type =
        reverse_latest_purchase_entry(&mut tx, payload.purchase_id, created_by).await?;

    // Validate that every new line references an existing, active item before
    // mutating anything.
    let mut validated_items = Vec::with_capacity(payload.items.len());
    for item in &payload.items {
        let active_item = get_active_item(&mut tx, item.item_id).await?;
        validated_items.push(active_item);
    }

    // ── Reverse the old invoice's stock effects ──────────────────────────
    let mut old_discount_remaining = existing.discount_millieme;
    let mut old_subtotal_remaining = existing.subtotal_millieme;
    for (old_index, old_item) in existing_items.iter().enumerate() {
        let original_movement_id: Option<i64> = sqlx::query_scalar(
            "SELECT MIN(id) FROM stock_movements
             WHERE reference_id=? AND reference_type='purchase' AND item_id=?",
        )
        .bind(payload.purchase_id)
        .bind(old_item.item_id)
        .fetch_one(&mut *tx)
        .await?;

        if let Some(original_movement_id) = original_movement_id {
            let later_non_purchase_movements: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM stock_movements
                 WHERE item_id=? AND id>?
                   AND NOT (movement_type='purchase' AND reference_type='purchase')
                   AND NOT (movement_type='adjustment' AND reference_type='purchase_edit' AND reference_id=?)",
            )
            .bind(old_item.item_id)
            .bind(original_movement_id)
            .bind(payload.purchase_id)
            .fetch_one(&mut *tx)
            .await?;
            if later_non_purchase_movements > 0 {
                return Err(AppError::validation(
                    "لا يمكن تعديل فاتورة الشراء بعد حدوث بيع أو مرتجع أو تحويل أو جرد لاحق للصنف؛ استخدم مستند تسوية موثق بدلًا من تغيير التاريخ",
                ));
            }
        }

        let (stock_before, average_before): (i64, i64) = sqlx::query_as(
            "SELECT current_stock,average_cost_millieme FROM items WHERE id=?",
        )
        .bind(old_item.item_id)
        .fetch_one(&mut *tx)
        .await?;
        if stock_before < old_item.qty {
            return Err(AppError::validation(
                "لا يمكن تعديل فاتورة الشراء بأمان لأن الرصيد الحالي أقل من الكمية الأصلية؛ راجع حركات الصنف أولًا",
            ));
        }
        let stock_after = stock_before - old_item.qty;
        let old_discount_share = if old_index + 1 == existing_items.len() {
            old_discount_remaining
        } else if old_subtotal_remaining > 0 {
            i64::try_from(
                (i128::from(old_item.total_millieme) * i128::from(old_discount_remaining))
                    / i128::from(old_subtotal_remaining),
            )
            .map_err(|_| AppError::validation("تعذر حساب خصم فاتورة الشراء القديمة"))?
        } else {
            0
        };
        old_discount_remaining -= old_discount_share;
        old_subtotal_remaining -= old_item.total_millieme;
        let old_inventory_value = (old_item.total_millieme - old_discount_share).max(0);
        let remaining_value = i128::from(stock_before)
            * i128::from(average_before.max(0))
            - i128::from(old_inventory_value);
        let average_after = if stock_after > 0 && remaining_value > 0 {
            i64::try_from((remaining_value + i128::from(stock_after / 2)) / i128::from(stock_after))
                .map_err(|_| AppError::validation("تعذر إعادة حساب متوسط تكلفة المخزون"))?
        } else {
            0
        };
        sqlx::query(
            r#"
            UPDATE items SET
              current_stock = current_stock - ?,
              average_cost_millieme = ?,
              updated_at = datetime('now')
            WHERE id = ?
            "#,
        )
        .bind(old_item.qty)
        .bind(average_after)
        .bind(old_item.item_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO stock_movements (
              item_id,
              delta,
              movement_type,
              reference_id,
              reference_type,
              notes
            )
            VALUES (?, ?, 'adjustment', ?, 'purchase_edit', 'عكس فاتورة شراء عند التعديل')
            "#,
        )
        .bind(old_item.item_id)
        .bind(-old_item.qty)
        .bind(payload.purchase_id)
        .execute(&mut *tx)
        .await?;
    }

    // Reverse the old supplier balance impact (only deferred/partial added to it).
    if let Some(old_supplier_id) = existing.supplier_id {
        if matches!(existing.status.as_str(), "deferred" | "partial") {
            let old_remaining = existing.total_millieme - existing.paid_millieme;
            sqlx::query(
                "UPDATE suppliers SET balance_millieme = balance_millieme - ? WHERE id = ?",
            )
            .bind(old_remaining)
            .bind(old_supplier_id)
            .execute(&mut *tx)
            .await?;
        }
    }

    // Remove the old line items; they are fully replaced below.
    sqlx::query("DELETE FROM purchase_items WHERE purchase_id = ?")
        .bind(payload.purchase_id)
        .execute(&mut *tx)
        .await?;

    // ── Apply the edited invoice ─────────────────────────────────────────
    let subtotal_millieme: i64 = payload.items.iter().map(compute_line_total).sum();
    let total_millieme = (subtotal_millieme - payload.global_discount_millieme).max(0);
    let payment_method = payload.payment_method.trim().to_owned();
    let (status, paid_millieme) =
        purchase_status_and_paid(&payment_method, payload.paid_millieme, total_millieme);
    let notes = normalize_optional_string(payload.notes);

use sqlx::{QueryBuilder, Sqlite, Transaction};
use tauri::State;

use crate::{
    commands::util::{
        build_document_number, item_not_found_error, load_text_setting, normalize_optional_string,
    },
    db::DbPool,
    errors::AppError,
    models::purchase::{
        CreatePurchasePayload, PurchaseDetail, PurchaseDetailRow, PurchaseFilters, PurchaseInvoice,
        PurchaseInvoiceRow, PurchaseItem, PurchaseItemDetail, PurchaseItemPayload, PurchaseSummary,
        ItemPurchaseHistory, ItemBasePriceRow, LastItemPurchaseRow, ItemPurchaseStatsRow,
        UpdatePurchasePayload,
    },
};
use crate::commands::{auth::SessionStore, guard};
use crate::services::ledger::{
    post_purchase_invoice, post_purchase_invoice_as, reverse_latest_purchase_entry,
};

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct PurchaseStats {
    total_count: i64,
    paid_count: i64,
    deferred_count: i64,
    total_purchases_millieme: i64,
}

#[derive(Debug, sqlx::FromRow)]
struct ActiveItem {
    id: i64,
}

async fn get_active_item(
    tx: &mut Transaction<'_, Sqlite>,
    item_id: i64,
) -> Result<ActiveItem, AppError> {
    sqlx::query_as::<_, ActiveItem>(
        "SELECT id FROM items WHERE id = ? AND is_active = 1",
    )
    .bind(item_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(item_not_found_error)
}

async fn get_purchase_by_id(pool: &DbPool, purchase_id: i64) -> Result<PurchaseInvoice, AppError> {
    let purchase =
        sqlx::query_as::<_, PurchaseInvoiceRow>("SELECT * FROM purchase_invoices WHERE id = ?")
            .bind(purchase_id)
            .fetch_one(pool)
            .await?;

    let items = sqlx::query_as::<_, PurchaseItem>(
        "SELECT * FROM purchase_items WHERE purchase_id = ? ORDER BY id ASC",
    )
    .bind(purchase_id)
    .fetch_all(pool)
    .await?;

    Ok(purchase.with_items(items))
}

fn compute_line_total(line: &PurchaseItemPayload) -> i64 {
    (line.unit_cost_millieme * line.qty).max(0)
}

fn validate_purchase_input(
    items: &[PurchaseItemPayload],
    global_discount_millieme: i64,
    paid_millieme: i64,
) -> Result<(), AppError> {
    if items.is_empty() {
        return Err(AppError::validation("أضف صنفًا واحدًا على الأقل"));
    }

    if global_discount_millieme < 0 || paid_millieme < 0 {
        return Err(AppError::validation("قيم المبالغ غير صحيحة"));
    }

    for item in items {
        if item.qty <= 0 || item.unit_cost_millieme < 0 {
            return Err(AppError::validation("بيانات الأصناف غير صحيحة"));
        }
    }

    Ok(())
}

fn validate_payload(payload: &CreatePurchasePayload) -> Result<(), AppError> {
    validate_purchase_input(
        &payload.items,
        payload.global_discount_millieme,
        payload.paid_millieme,
    )
}

fn purchase_status_and_paid(
    payment_method: &str,
    requested_paid: i64,
    total: i64,
) -> (&'static str, i64) {
    if payment_method == "deferred" {
        return ("deferred", 0);
    }

    if requested_paid >= total {
        ("paid", requested_paid)
    } else if requested_paid > 0 {
        ("partial", requested_paid)
    } else {
        ("deferred", 0)
    }
}

async fn list_purchases_impl(
    pool: &DbPool,
    filters: PurchaseFilters,
) -> Result<Vec<PurchaseSummary>, AppError> {
    let mut query = QueryBuilder::<Sqlite>::new(
        r#"
        SELECT
          purchase_invoices.id,
          purchase_invoices.invoice_number,
          purchase_invoices.supplier_id,
          suppliers.name AS supplier_name,
          purchase_invoices.total_millieme,
          purchase_invoices.paid_millieme,
          purchase_invoices.payment_method,
          purchase_invoices.status,
          purchase_invoices.created_at
        FROM purchase_invoices
        LEFT JOIN suppliers ON suppliers.id = purchase_invoices.supplier_id
        WHERE 1 = 1
        "#,
    );

    if let Some(date_from) = normalize_optional_string(filters.date_from) {
        query.push(" AND date(purchase_invoices.created_at) >= date(");
        query.push_bind(date_from);
        query.push(")");
    }

    if let Some(date_to) = normalize_optional_string(filters.date_to) {
        query.push(" AND date(purchase_invoices.created_at) <= date(");
        query.push_bind(date_to);
        query.push(")");
    }

    if let Some(supplier_id) = filters.supplier_id {
        query.push(" AND purchase_invoices.supplier_id = ");
        query.push_bind(supplier_id);
    }

    if let Some(status) = normalize_optional_string(filters.status) {
        query.push(" AND purchase_invoices.status = ");
        query.push_bind(status);
    }

    let limit = filters.limit.unwrap_or(50).clamp(1, 1000);
    let offset = filters.offset.unwrap_or(0).max(0);

    query.push(" ORDER BY purchase_invoices.created_at DESC, purchase_invoices.id DESC LIMIT ");
    query.push_bind(limit);
    query.push(" OFFSET ");
    query.push_bind(offset);

    query
        .build_query_as::<PurchaseSummary>()
        .fetch_all(pool)
        .await
        .map_err(Into::into)
}

pub(crate) async fn get_purchase_detail_impl(
    pool: &DbPool,
    purchase_id: i64,
) -> Result<PurchaseDetail, AppError> {
    let purchase = sqlx::query_as::<_, PurchaseDetailRow>(
        r#"
        SELECT
          purchase_invoices.id,
          purchase_invoices.invoice_number,
          purchase_invoices.supplier_id,
          suppliers.name AS supplier_name,
          purchase_invoices.session_id,
          purchase_invoices.subtotal_millieme,
          purchase_invoices.discount_millieme,
          purchase_invoices.total_millieme,
          purchase_invoices.paid_millieme,
          purchase_invoices.payment_method,
          purchase_invoices.status,
          purchase_invoices.notes,
          purchase_invoices.created_at
        FROM purchase_invoices
        LEFT JOIN suppliers ON suppliers.id = purchase_invoices.supplier_id
        WHERE purchase_invoices.id = ?
        "#,
    )
    .bind(purchase_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::not_found("الفاتورة"))?;

    let items = sqlx::query_as::<_, PurchaseItemDetail>(
        r#"
        SELECT
          purchase_items.id,
          purchase_items.purchase_id,
          purchase_items.item_id,
          items.name_ar AS item_name_ar,
          purchase_items.qty,
          purchase_items.unit_cost_millieme,
          purchase_items.suggested_sell_price_millieme,
          purchase_items.total_millieme
        FROM purchase_items
        JOIN items ON items.id = purchase_items.item_id
        WHERE purchase_items.purchase_id = ?
        ORDER BY purchase_items.id ASC
        "#,
    )
    .bind(purchase_id)
    .fetch_all(pool)
    .await?;

    Ok(purchase.with_items(items))
}

async fn create_purchase_invoice_impl(
    pool: &DbPool,
    payload: CreatePurchasePayload,
) -> Result<PurchaseInvoice, AppError> {
    create_purchase_invoice_impl_as(pool, payload, None).await
}

async fn create_purchase_invoice_impl_as(
    pool: &DbPool,
    payload: CreatePurchasePayload,
    created_by: Option<i64>,
) -> Result<PurchaseInvoice, AppError> {
    validate_payload(&payload)?;

    let mut tx = pool.begin().await?;

    let mut validated_items = Vec::with_capacity(payload.items.len());
    for item in &payload.items {
        let active_item = get_active_item(&mut tx, item.item_id).await?;
        validated_items.push(active_item);
    }

    let (purchase_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM purchase_invoices")
            .fetch_one(&mut *tx)
            .await?;
    let purchase_prefix = load_text_setting(pool, "purchase_prefix", "PUR").await?;
    let invoice_number = build_document_number(&purchase_prefix, purchase_count + 1);

    let subtotal_millieme: i64 = payload.items.iter().map(compute_line_total).sum();
    let total_millieme = (subtotal_millieme - payload.global_discount_millieme).max(0);
    let payment_method = payload.payment_method.trim().to_owned();
    let (status, paid_millieme) =
        purchase_status_and_paid(&payment_method, payload.paid_millieme, total_millieme);
    let notes = normalize_optional_string(payload.notes);

    let result = sqlx::query(
        r#"
        INSERT INTO purchase_invoices (
          invoice_number,
          supplier_id,
          session_id,
          subtotal_millieme,
          discount_millieme,
          total_millieme,
          paid_millieme,
          payment_method,
          status,
          notes
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&invoice_number)
    .bind(payload.supplier_id)
    .bind(payload.session_id)
    .bind(subtotal_millieme)
    .bind(payload.global_discount_millieme)
    .bind(total_millieme)
    .bind(paid_millieme)
    .bind(&payment_method)
    .bind(status)
    .bind(notes)
    .execute(&mut *tx)
    .await?;

    let purchase_id = result.last_insert_rowid();
    sqlx::query("UPDATE purchase_invoices SET stock_cost_version=1 WHERE id=?")
        .bind(purchase_id)
        .execute(&mut *tx)
        .await?;

    let mut discount_remaining = payload.global_discount_millieme;
    let mut subtotal_remaining = subtotal_millieme;
    for (index, (item, active_item)) in payload.items.iter().zip(validated_items.iter()).enumerate() {
        let line_total = compute_line_total(item);
        let allocated_discount = if index + 1 == payload.items.len() {
            discount_remaining
        } else if subtotal_remaining > 0 {
            i64::try_from(
                (i128::from(line_total) * i128::from(discount_remaining))
                    / i128::from(subtotal_remaining),
            )
            .map_err(|_| AppError::validation("خصم الفاتورة تجاوز النطاق المسموح"))?
        } else {
            0
        };
        discount_remaining -= allocated_discount;
        subtotal_remaining -= line_total;
        let net_inventory_value = (line_total - allocated_discount).max(0);
        sqlx::query(
            r#"
            INSERT INTO purchase_items (
              purchase_id,
              item_id,
              qty,
              unit_cost_millieme,
              suggested_sell_price_millieme,
              total_millieme
            )
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(purchase_id)
        .bind(item.item_id)
        .bind(item.qty)
        .bind(item.unit_cost_millieme)
        .bind(item.suggested_sell_price_millieme)
        .bind(line_total)
        .execute(&mut *tx)
        .await?;

        let (stock_before, average_before): (i64, i64) = sqlx::query_as(
            "SELECT current_stock,average_cost_millieme FROM items WHERE id=?",
        )
        .bind(active_item.id)
        .fetch_one(&mut *tx)
        .await?;
        let stock_after = stock_before + item.qty;
        let new_average_cost = if stock_after > 0 {
            let previous_value = i128::from(stock_before.max(0))
                * i128::from(average_before.max(0));
            let received_value = i128::from(net_inventory_value);
            i64::try_from((previous_value + received_value + i128::from(stock_after / 2)) / i128::from(stock_after))
                .map_err(|_| AppError::validation("متوسط تكلفة المخزون تجاوز النطاق المسموح"))?
        } else if item.qty > 0 {
            net_inventory_value / item.qty
        } else {
            0
        };

        sqlx::query(
            r#"
            UPDATE items SET
              current_stock = current_stock + ?,
              buy_price_millieme = ?,
              average_cost_millieme = ?,
              updated_at = datetime('now')
            WHERE id = ?
            "#,
        )
        .bind(item.qty)
        .bind(item.unit_cost_millieme)
        .bind(new_average_cost)
        .bind(active_item.id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO stock_movements (
              item_id,
              delta,
              movement_type,
              reference_id,
              reference_type
            )
            VALUES (?, ?, 'purchase', ?, 'purchase')
            "#,
        )
        .bind(active_item.id)
        .bind(item.qty)
        .bind(purchase_id)
        .execute(&mut *tx)
        .await?;
    }

    if payload.supplier_id.is_some() && matches!(status, "deferred" | "partial") {
        let remaining_millieme = total_millieme - paid_millieme;
        sqlx::query("UPDATE suppliers SET balance_millieme = balance_millieme + ? WHERE id = ?")
            .bind(remaining_millieme)
            .bind(payload.supplier_id)
            .execute(&mut *tx)
            .await?;
    }

    post_purchase_invoice(&mut tx, purchase_id, created_by).await?;

    tx.commit().await?;

    get_purchase_by_id(pool, purchase_id).await
}

async fn update_purchase_invoice_impl(
    pool: &DbPool,
    payload: UpdatePurchasePayload,
) -> Result<PurchaseInvoice, AppError> {
    update_purchase_invoice_impl_as(pool, payload, None).await
}

async fn update_purchase_invoice_impl_as(
    pool: &DbPool,
    payload: UpdatePurchasePayload,
    created_by: Option<i64>,
) -> Result<PurchaseInvoice, AppError> {
    validate_purchase_input(
        &payload.items,
        payload.global_discount_millieme,
        payload.paid_millieme,
    )?;

    let invoice_date = normalize_optional_string(payload.invoice_date);

    let mut tx = pool.begin().await?;

    // Load the existing invoice so we can reverse its previous effects.
    let existing = sqlx::query_as::<_, PurchaseInvoiceRow>(
        "SELECT * FROM purchase_invoices WHERE id = ?",
    )
    .bind(payload.purchase_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("الفاتورة"))?;

    let stock_cost_version: i64 = sqlx::query_scalar(
        "SELECT stock_cost_version FROM purchase_invoices WHERE id=?",
    )
    .bind(payload.purchase_id)
    .fetch_one(&mut *tx)
    .await?;
    if stock_cost_version != 1 {
        return Err(AppError::validation(
            "لا يمكن تعديل فاتورة شراء تاريخية بأمان قبل إعادة بناء تكلفتها المخزنية؛ استخدم مستند تسوية/مردود موثق بدل تغيير التكلفة السابقة",
        ));
    }

    let existing_items = sqlx::query_as::<_, PurchaseItem>(
        "SELECT * FROM purchase_items WHERE purchase_id = ? ORDER BY id ASC",
    )
    .bind(payload.purchase_id)
    .fetch_all(&mut *tx)
    .await?;

    let revision_source_type =
        reverse_latest_purchase_entry(&mut tx, payload.purchase_id, created_by).await?;

    // Validate that every new line references an existing, active item before
    // mutating anything.
    let mut validated_items = Vec::with_capacity(payload.items.len());
    for item in &payload.items {
        let active_item = get_active_item(&mut tx, item.item_id).await?;
        validated_items.push(active_item);
    }

    // ── Reverse the old invoice's stock effects ──────────────────────────
    let mut old_discount_remaining = existing.discount_millieme;
    let mut old_subtotal_remaining = existing.subtotal_millieme;
    for (old_index, old_item) in existing_items.iter().enumerate() {
        let original_movement_id: Option<i64> = sqlx::query_scalar(
            "SELECT MIN(id) FROM stock_movements
             WHERE reference_id=? AND reference_type='purchase' AND item_id=?",
        )
        .bind(payload.purchase_id)
        .bind(old_item.item_id)
        .fetch_one(&mut *tx)
        .await?;

        if let Some(original_movement_id) = original_movement_id {
            let later_non_purchase_movements: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM stock_movements
                 WHERE item_id=? AND id>?
                   AND NOT (movement_type='purchase' AND reference_type='purchase')
                   AND NOT (movement_type='adjustment' AND reference_type='purchase_edit' AND reference_id=?)",
            )
            .bind(old_item.item_id)
            .bind(original_movement_id)
            .bind(payload.purchase_id)
            .fetch_one(&mut *tx)
            .await?;
            if later_non_purchase_movements > 0 {
                return Err(AppError::validation(
                    "لا يمكن تعديل فاتورة الشراء بعد حدوث بيع أو مرتجع أو تحويل أو جرد لاحق للصنف؛ استخدم مستند تسوية موثق بدلًا من تغيير التاريخ",
                ));
            }
        }

        let (stock_before, average_before): (i64, i64) = sqlx::query_as(
            "SELECT current_stock,average_cost_millieme FROM items WHERE id=?",
        )
        .bind(old_item.item_id)
        .fetch_one(&mut *tx)
        .await?;
        if stock_before < old_item.qty {
            return Err(AppError::validation(
                "لا يمكن تعديل فاتورة الشراء بأمان لأن الرصيد الحالي أقل من الكمية الأصلية؛ راجع حركات الصنف أولًا",
            ));
        }
        let stock_after = stock_before - old_item.qty;
        let old_discount_share = if old_index + 1 == existing_items.len() {
            old_discount_remaining
        } else if old_subtotal_remaining > 0 {
            i64::try_from(
                (i128::from(old_item.total_millieme) * i128::from(old_discount_remaining))
                    / i128::from(old_subtotal_remaining),
            )
            .map_err(|_| AppError::validation("تعذر حساب خصم فاتورة الشراء القديمة"))?
        } else {
            0
        };
        old_discount_remaining -= old_discount_share;
        old_subtotal_remaining -= old_item.total_millieme;
        let old_inventory_value = (old_item.total_millieme - old_discount_share).max(0);
        let remaining_value = i128::from(stock_before)
            * i128::from(average_before.max(0))
            - i128::from(old_inventory_value);
        let average_after = if stock_after > 0 && remaining_value > 0 {
            i64::try_from((remaining_value + i128::from(stock_after / 2)) / i128::from(stock_after))
                .map_err(|_| AppError::validation("تعذر إعادة حساب متوسط تكلفة المخزون"))?
        } else {
            0
        };
        sqlx::query(
            r#"
            UPDATE items SET
              current_stock = current_stock - ?,
              average_cost_millieme = ?,
              updated_at = datetime('now')
            WHERE id = ?
            "#,
        )
        .bind(old_item.qty)
        .bind(average_after)
        .bind(old_item.item_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO stock_movements (
              item_id,
              delta,
              movement_type,
              reference_id,
              reference_type,
              notes
            )
            VALUES (?, ?, 'adjustment', ?, 'purchase_edit', 'عكس فاتورة شراء عند التعديل')
            "#,
        )
        .bind(old_item.item_id)
        .bind(-old_item.qty)
        .bind(payload.purchase_id)
        .execute(&mut *tx)
        .await?;
    }

    // Reverse the old supplier balance impact (only deferred/partial added to it).
    if let Some(old_supplier_id) = existing.supplier_id {
        if matches!(existing.status.as_str(), "deferred" | "partial") {
            let old_remaining = existing.total_millieme - existing.paid_millieme;
            sqlx::query(
                "UPDATE suppliers SET balance_millieme = balance_millieme - ? WHERE id = ?",
            )
            .bind(old_remaining)
            .bind(old_supplier_id)
            .execute(&mut *tx)
            .await?;
        }
    }

    // Remove the old line items; they are fully replaced below.
    sqlx::query("DELETE FROM purchase_items WHERE purchase_id = ?")
        .bind(payload.purchase_id)
        .execute(&mut *tx)
        .await?;

    // ── Apply the edited invoice ─────────────────────────────────────────
    let subtotal_millieme: i64 = payload.items.iter().map(compute_line_total).sum();
    let total_millieme = (subtotal_millieme - payload.global_discount_millieme).max(0);
    let payment_method = payload.payment_method.trim().to_owned();
    let (status, paid_millieme) =
        purchase_status_and_paid(&payment_method, payload.paid_millieme, total_millieme);
    let notes = normalize_optional_string(payload.notes);

