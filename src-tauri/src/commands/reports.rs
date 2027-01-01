use std::time::Instant;

use chrono::NaiveDate;
use tauri::State;

use crate::{commands::util::normalize_optional_string, db::DbPool, errors::AppError};
use crate::commands::{auth::SessionStore, guard};

#[derive(Debug, serde::Serialize)]
pub struct DailySalesReport {
    pub date: String,
    pub invoice_count: i64,
    pub total_millieme: i64,
    pub cash_millieme: i64,
    pub card_millieme: i64,
    pub deferred_millieme: i64,
    pub discount_millieme: i64,
    pub items_sold: i64,
    pub avg_invoice_millieme: i64,
}

#[derive(Debug, sqlx::FromRow)]
struct DailySalesTotals {
    invoice_count: i64,
    total_millieme: i64,
    cash_millieme: i64,
    card_millieme: i64,
    deferred_millieme: i64,
    discount_millieme: i64,
}

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct PeriodSalesRow {
    pub period_label: String,
    pub invoice_count: i64,
    pub total_millieme: i64,
    pub discount_millieme: i64,
}

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct TopItemRow {
    pub item_id: i64,
    pub name_ar: String,
    pub total_qty_sold: i64,
    pub total_revenue_millieme: i64,
    pub total_cost_millieme: i64,
    pub gross_profit_millieme: i64,
}

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct LowStockItem {
    pub item_id: i64,
    pub name_ar: String,
    pub current_stock: i64,
    pub min_stock: i64,
    pub shortage: i64,
    pub last_sale_date: Option<String>,
}

#[derive(Debug, serde::Serialize)]
pub struct ProfitReport {
    pub gross_revenue_millieme: i64,
    pub total_discount_millieme: i64,
    pub net_revenue_millieme: i64,
    pub cost_of_goods_millieme: i64,
    pub gross_profit_millieme: i64,
    pub total_expenses_millieme: i64,
    pub net_profit_millieme: i64,
    pub profit_margin_percent: f64,
}

#[derive(Debug, sqlx::FromRow)]
struct RevenueTotals {
    gross_revenue_millieme: i64,
    total_discount_millieme: i64,
    net_revenue_millieme: i64,
}

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct PaymentMethodRow {
    pub method: String,
    pub invoice_count: i64,
    pub total_millieme: i64,
    pub percentage: f64,
}

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct CustomerBalanceRow {
    pub customer_id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub balance_millieme: i64,
    pub deferred_invoice_count: i64,
    pub oldest_invoice_date: Option<String>,
}

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct SupplierBalanceRow {
    pub supplier_id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub balance_millieme: i64,
    pub deferred_invoice_count: i64,
    pub oldest_invoice_date: Option<String>,
}

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct CustomerProfitRow {
    pub customer_id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub invoice_count: i64,
    pub total_revenue_millieme: i64,
    pub total_cost_millieme: i64,
    pub gross_profit_millieme: i64,
}

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct StockValuationRow {
    pub item_id: i64,
    pub name_ar: String,
    pub barcode: Option<String>,
    pub current_stock: i64,
    pub buy_price_millieme: i64,
    pub sell_price_millieme: i64,
    pub cost_value_millieme: i64,
    pub retail_value_millieme: i64,
    pub potential_profit_millieme: i64,
}

fn log_slow_query(name: &str, start: Instant) {
    let elapsed = start.elapsed();
    if elapsed.as_millis() > 200 {
        eprintln!("SLOW QUERY: {name} took {}ms", elapsed.as_millis());
    }
}

async fn default_local_date(pool: &DbPool) -> Result<String, AppError> {
    sqlx::query_scalar::<_, String>("SELECT DATE(datetime('now', 'localtime'))")
        .fetch_one(pool)
        .await
        .map_err(Into::into)
}

async fn report_daily_sales_impl(
    pool: &DbPool,
    date: Option<String>,
) -> Result<DailySalesReport, AppError> {
    let report_date = match normalize_optional_string(date) {
        Some(date) => date,
        None => default_local_date(pool).await?,
    };

    let totals = sqlx::query_as::<_, DailySalesTotals>(
        r#"
        SELECT
          COUNT(*) AS invoice_count,
          COALESCE(SUM(total_millieme), 0) AS total_millieme,
          COALESCE(SUM(CASE WHEN payment_method = 'cash' THEN paid_millieme ELSE 0 END), 0) AS cash_millieme,
          COALESCE(SUM(CASE WHEN payment_method = 'card' THEN paid_millieme ELSE 0 END), 0) AS card_millieme,
          COALESCE(SUM(total_millieme - paid_millieme), 0) AS deferred_millieme,
          COALESCE(SUM(discount_millieme), 0) AS discount_millieme
        FROM invoices
        WHERE DATE(created_at) = ?
          AND status != 'cancelled'
        "#,
    )
    .bind(&report_date)
    .fetch_one(pool)
    .await?;

    let items_sold = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COALESCE(SUM(ii.qty), 0)
        FROM invoice_items ii
        JOIN invoices inv ON inv.id = ii.invoice_id
        WHERE DATE(inv.created_at) = ? AND inv.status != 'cancelled'
        "#,
    )
    .bind(&report_date)
    .fetch_one(pool)
    .await?;

    // Returns processed today reduce the day's net revenue. Cash refunds also
    // reduce the cash figure; credit refunds reduce the customer's balance
    // (handled at return time) rather than cash, so they only affect the total.
    let (returns_total_millieme, returns_cash_millieme): (i64, i64) = sqlx::query_as(
        r#"
        SELECT
          COALESCE(SUM(total_millieme), 0),
          COALESCE(SUM(CASE WHEN refund_method = 'cash' THEN total_millieme ELSE 0 END), 0)
        FROM returns
        WHERE DATE(created_at) = ?
          AND status != 'cancelled'
        "#,
    )
    .bind(&report_date)
    .fetch_one(pool)
    .await?;

    let total_millieme = totals.total_millieme - returns_total_millieme;
    let cash_millieme = totals.cash_millieme - returns_cash_millieme;

    let avg_invoice_millieme = if totals.invoice_count > 0 {
        totals.total_millieme / totals.invoice_count
    } else {
        0
    };

    Ok(DailySalesReport {
        date: report_date,
        invoice_count: totals.invoice_count,
        total_millieme,
        cash_millieme,
        card_millieme: totals.card_millieme,
        deferred_millieme: totals.deferred_millieme,
        discount_millieme: totals.discount_millieme,
        items_sold,
        avg_invoice_millieme,
    })
}

async fn report_sales_by_period_impl(
    pool: &DbPool,
    date_from: String,
    date_to: String,
    group_by: String,
) -> Result<Vec<PeriodSalesRow>, AppError> {
    let period_expression = match group_by.trim() {
        "day" => "DATE(created_at)",
        "week" => "STRFTIME('%Y-W%W', created_at)",
        "month" => "STRFTIME('%Y-%m', created_at)",
        _ => return Err(AppError::validation("تجميع التقرير غير صحيح")),
    };

    let sql = format!(
        r#"
        SELECT
          {period_expression} AS period_label,
          COUNT(*) AS invoice_count,
          COALESCE(SUM(total_millieme), 0) AS total_millieme,
          COALESCE(SUM(discount_millieme), 0) AS discount_millieme
        FROM invoices
        WHERE DATE(created_at) BETWEEN ? AND ?
          AND status != 'cancelled'
        GROUP BY {period_expression}
        ORDER BY period_label ASC
        "#
    );

    sqlx::query_as::<_, PeriodSalesRow>(&sql)
        .bind(date_from)
        .bind(date_to)
        .fetch_all(pool)
        .await
        .map_err(Into::into)
}

async fn report_top_items_impl(
    pool: &DbPool,
    date_from: Option<String>,
    date_to: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<TopItemRow>, AppError> {
    let date_from = normalize_optional_string(date_from);
    let date_to = normalize_optional_string(date_to);
    let limit = limit.unwrap_or(10).max(1);

    sqlx::query_as::<_, TopItemRow>(
        r#"
        SELECT
          ii.item_id,
          i.name_ar,
          COALESCE(SUM(ii.qty), 0) AS total_qty_sold,
          COALESCE(SUM(ii.total_millieme), 0) AS total_revenue_millieme,
          COALESCE(SUM(ii.qty * ii.unit_cost_millieme), 0) AS total_cost_millieme,
          COALESCE(SUM(ii.total_millieme), 0) - COALESCE(SUM(ii.qty * ii.unit_cost_millieme), 0) AS gross_profit_millieme
        FROM invoice_items ii
        JOIN items i ON i.id = ii.item_id
        JOIN invoices inv ON inv.id = ii.invoice_id
        WHERE inv.status != 'cancelled'
          AND (? IS NULL OR DATE(inv.created_at) >= ?)
          AND (? IS NULL OR DATE(inv.created_at) <= ?)
        GROUP BY ii.item_id, i.name_ar
        ORDER BY total_qty_sold DESC
        LIMIT ?
        "#,
    )
    .bind(&date_from)
    .bind(&date_from)
    .bind(&date_to)
    .bind(&date_to)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(Into::into)
}

async fn report_low_stock_impl(
    pool: &DbPool,
    threshold: Option<i64>,
) -> Result<Vec<LowStockItem>, AppError> {
    sqlx::query_as::<_, LowStockItem>(
        r#"
        SELECT
          i.id AS item_id,
          i.name_ar,
          i.current_stock,
          i.min_stock,
          (i.min_stock - i.current_stock) AS shortage,
          DATE(MAX(inv.created_at)) AS last_sale_date
        FROM items i
        LEFT JOIN invoice_items ii ON ii.item_id = i.id
        LEFT JOIN invoices inv ON inv.id = ii.invoice_id AND inv.status != 'cancelled'
        WHERE i.is_active = 1
          AND i.current_stock <= COALESCE(?, i.min_stock)
        GROUP BY i.id, i.name_ar, i.current_stock, i.min_stock
        ORDER BY shortage DESC
        "#,
    )
    .bind(threshold)
    .fetch_all(pool)
    .await
    .map_err(Into::into)
}

async fn report_profit_analysis_impl(
    pool: &DbPool,
    date_from: String,
    date_to: String,
) -> Result<ProfitReport, AppError> {
    // Profit is calculated on sales excluding VAT. Per-line and invoice discounts
    // are both reported; customer receipts are not recognized as revenue again.
    let revenue = sqlx::query_as::<_, RevenueTotals>(
        r#"
        SELECT
          COALESCE(SUM(inv.subtotal_millieme + COALESCE(line_discounts.total_discount,0)),0)
            AS gross_revenue_millieme,
          COALESCE(SUM(inv.discount_millieme + COALESCE(line_discounts.total_discount,0)),0)
            AS total_discount_millieme,
          COALESCE(SUM(inv.subtotal_millieme - inv.discount_millieme),0)
            AS net_revenue_millieme
        FROM invoices inv
        LEFT JOIN (
          SELECT invoice_id,SUM(discount_millieme) AS total_discount
          FROM invoice_items GROUP BY invoice_id
        ) line_discounts ON line_discounts.invoice_id=inv.id
        WHERE DATE(inv.created_at) BETWEEN ? AND ?
          AND inv.status != 'cancelled'
        "#,
    )
    .bind(&date_from)
    .bind(&date_to)
    .fetch_one(pool)
    .await?;

    let returns_revenue_millieme = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COALESCE(SUM(
          CASE WHEN inv.total_millieme>0
            THEN CAST(ret.total_millieme*(inv.subtotal_millieme-inv.discount_millieme)/inv.total_millieme AS INTEGER)
            ELSE 0 END
        ),0)
        FROM returns ret
        JOIN invoices inv ON inv.id=ret.original_invoice_id
        WHERE DATE(ret.created_at) BETWEEN ? AND ?
          AND ret.status != 'cancelled'
        "#,
    )
    .bind(&date_from)
    .bind(&date_to)
    .fetch_one(pool)
    .await?;

    let sales_cost_millieme = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COALESCE(SUM(ii.qty*ii.unit_cost_millieme),0)
        FROM invoice_items ii
        JOIN invoices inv ON inv.id=ii.invoice_id
        WHERE DATE(inv.created_at) BETWEEN ? AND ?
          AND inv.status != 'cancelled'
        "#,
    )
    .bind(&date_from)
    .bind(&date_to)
    .fetch_one(pool)
    .await?;

    let returned_cost_millieme = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COALESCE(SUM(ri.qty*ri.unit_cost_millieme),0)
        FROM return_items ri
        JOIN returns ret ON ret.id=ri.return_id
        WHERE DATE(ret.created_at) BETWEEN ? AND ?
          AND ret.status != 'cancelled'
        "#,
    )
    .bind(&date_from)
    .bind(&date_to)
    .fetch_one(pool)
    .await?;

    let total_expenses_millieme = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COALESCE(SUM(amount_millieme), 0)
        FROM expenses
        WHERE DATE(created_at) BETWEEN ? AND ?
        "#,
    )
    .bind(&date_from)
    .bind(&date_to)
    .fetch_one(pool)
    .await?;

    let net_revenue_millieme = revenue.net_revenue_millieme - returns_revenue_millieme;
    let cost_of_goods_millieme = sales_cost_millieme - returned_cost_millieme;
    let gross_profit_millieme = net_revenue_millieme - cost_of_goods_millieme;
    let net_profit_millieme = gross_profit_millieme - total_expenses_millieme;
    let profit_margin_percent = if net_revenue_millieme > 0 {
        (net_profit_millieme as f64 / net_revenue_millieme as f64) * 100.0
    } else {
        0.0
    };

    Ok(ProfitReport {
        gross_revenue_millieme: revenue.gross_revenue_millieme,
        total_discount_millieme: revenue.total_discount_millieme,
        net_revenue_millieme,
        cost_of_goods_millieme,
        gross_profit_millieme,
        total_expenses_millieme,
        net_profit_millieme,
        profit_margin_percent,
    })
}


#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct FinancialOverviewReport {
    pub gross_sales_revenue_millieme: i64,
    pub sales_returns_discounts_millieme: i64,
    pub net_sales_millieme: i64,
    pub cost_of_goods_sold_millieme: i64,
    pub gross_profit_millieme: i64,
    pub other_income_millieme: i64,
    pub other_expenses_millieme: i64,
    pub net_profit_millieme: i64,
    pub profit_margin_percent: f64,
    pub receivables_millieme: i64,
    pub payables_millieme: i64,
    pub cash_and_bank_millieme: i64,
    pub inventory_cost_value_millieme: i64,
    pub inventory_retail_value_millieme: i64,
    pub has_posted_entries: i64,
}

async fn report_financial_overview_impl(
    pool: &DbPool,
    date_from: String,
    date_to: String,
) -> Result<FinancialOverviewReport, AppError> {
    let from = NaiveDate::parse_from_str(&date_from, "%Y-%m-%d")
        .map_err(|_| AppError::validation("تاريخ بداية التقرير غير صالح"))?;
    let to = NaiveDate::parse_from_str(&date_to, "%Y-%m-%d")
        .map_err(|_| AppError::validation("تاريخ نهاية التقرير غير صالح"))?;
    if from > to {
        return Err(AppError::validation("تاريخ بداية التقرير يجب ألا يتجاوز تاريخ النهاية"));
    }

    // Profit and loss comes from posted double-entry journals. Customer receipts
    // are balance-sheet movements, not revenue a second time; purchases remain
    // inventory assets until sold and recognized through the COGS account.
    sqlx::query_as::<_, FinancialOverviewReport>(
        r#"
        WITH RECURSIVE
        sales_tree(id) AS (
          SELECT id FROM chart_of_accounts WHERE code = '4000'
          UNION ALL
          SELECT child.id
          FROM chart_of_accounts child
          JOIN sales_tree parent ON child.parent_id = parent.id
        ),
        contra_sales_tree(id) AS (
          SELECT id FROM chart_of_accounts WHERE code = '4200'
          UNION ALL
          SELECT child.id
          FROM chart_of_accounts child
          JOIN contra_sales_tree parent ON child.parent_id = parent.id
        ),
        cogs_tree(id) AS (
          SELECT id FROM chart_of_accounts WHERE code = '5000'
          UNION ALL
          SELECT child.id
          FROM chart_of_accounts child
          JOIN cogs_tree parent ON child.parent_id = parent.id
        ),
        receivables_tree(id) AS (
          SELECT id FROM chart_of_accounts WHERE code = '1400'
          UNION ALL
          SELECT child.id
          FROM chart_of_accounts child
          JOIN receivables_tree parent ON child.parent_id = parent.id
        ),
        payables_tree(id) AS (
          SELECT id FROM chart_of_accounts WHERE code IN ('2100', '2400')
          UNION ALL
          SELECT child.id
          FROM chart_of_accounts child
          JOIN payables_tree parent ON child.parent_id = parent.id
        ),
        cash_bank_tree(id) AS (
          SELECT id FROM chart_of_accounts WHERE code IN ('1100', '1200')
          UNION ALL
          SELECT child.id
          FROM chart_of_accounts child
          JOIN cash_bank_tree parent ON child.parent_id = parent.id
        ),
        period_balances AS (
          SELECT jl.account_id,
                 SUM(jl.debit_millieme) AS debits,
                 SUM(jl.credit_millieme) AS credits
          FROM journal_lines jl
          JOIN journal_entries je ON je.id = jl.journal_entry_id
          WHERE je.status = 'posted'
            AND je.entry_date >= ?
            AND je.entry_date <= ?
          GROUP BY jl.account_id
        ),
        closing_balances AS (
          SELECT jl.account_id,
                 SUM(jl.debit_millieme) AS debits,
                 SUM(jl.credit_millieme) AS credits
          FROM journal_lines jl
          JOIN journal_entries je ON je.id = jl.journal_entry_id
          WHERE je.status = 'posted'
            AND je.entry_date <= ?
          GROUP BY jl.account_id
        ),
        profit_components AS (
          SELECT
            COALESCE((
              SELECT SUM(b.credits - b.debits)
              FROM period_balances b
              JOIN chart_of_accounts a ON a.id = b.account_id
              WHERE a.account_type = 'revenue'
                AND a.id IN (SELECT id FROM sales_tree)
                AND a.id NOT IN (SELECT id FROM contra_sales_tree)
            ), 0) AS gross_sales_revenue_millieme,
            COALESCE((
              SELECT SUM(ii.discount_millieme)
              FROM invoice_items ii
              JOIN invoices inv ON inv.id = ii.invoice_id
              WHERE DATE(inv.created_at) >= ?
                AND DATE(inv.created_at) <= ?
                AND inv.status != 'cancelled'
            ), 0) AS line_discounts_millieme,
            COALESCE((
              SELECT SUM(b.debits - b.credits)
              FROM period_balances b
              JOIN chart_of_accounts a ON a.id = b.account_id
              WHERE (
                a.id IN (SELECT id FROM contra_sales_tree)
                OR (a.account_type = 'expense' AND a.id IN (SELECT id FROM sales_tree))
              )
            ), 0) AS sales_returns_discounts_millieme,
            COALESCE((
              SELECT SUM(b.debits - b.credits)
              FROM period_balances b
              JOIN chart_of_accounts a ON a.id = b.account_id
              WHERE a.account_type = 'expense'
                AND a.id IN (SELECT id FROM cogs_tree)
            ), 0) AS cost_of_goods_sold_millieme,
            COALESCE((
              SELECT SUM(b.credits - b.debits)
              FROM period_balances b
              JOIN chart_of_accounts a ON a.id = b.account_id
              WHERE a.account_type = 'revenue'
                AND a.id NOT IN (SELECT id FROM sales_tree)
            ), 0) AS other_income_millieme,
            COALESCE((
              SELECT SUM(b.debits - b.credits)
              FROM period_balances b
              JOIN chart_of_accounts a ON a.id = b.account_id
              WHERE a.account_type = 'expense'
                AND a.id NOT IN (SELECT id FROM sales_tree)
                AND a.id NOT IN (SELECT id FROM cogs_tree)
            ), 0) AS other_expenses_millieme
        ),
        balance_components AS (
          SELECT
            COALESCE((
              SELECT SUM(b.debits - b.credits)
              FROM closing_balances b
              WHERE b.account_id IN (SELECT id FROM receivables_tree)
            ), 0) AS receivables_millieme,
            COALESCE((
              SELECT SUM(b.credits - b.debits)
              FROM closing_balances b
              WHERE b.account_id IN (SELECT id FROM payables_tree)
            ), 0) AS payables_millieme,
            COALESCE((
              SELECT SUM(b.debits - b.credits)
              FROM closing_balances b
              WHERE b.account_id IN (SELECT id FROM cash_bank_tree)
            ), 0) AS cash_and_bank_millieme,
            COALESCE((
              SELECT SUM(current_stock * average_cost_millieme)
              FROM items WHERE is_active = 1 AND current_stock > 0
            ), 0) AS inventory_cost_value_millieme,
            COALESCE((
              SELECT SUM(current_stock * sell_price_millieme)
              FROM items WHERE is_active = 1 AND current_stock > 0
            ), 0) AS inventory_retail_value_millieme
        )
        SELECT
          p.gross_sales_revenue_millieme + p.line_discounts_millieme
            AS gross_sales_revenue_millieme,
          p.sales_returns_discounts_millieme + p.line_discounts_millieme
            AS sales_returns_discounts_millieme,
          p.gross_sales_revenue_millieme - p.sales_returns_discounts_millieme
            AS net_sales_millieme,
          p.cost_of_goods_sold_millieme,
          p.gross_sales_revenue_millieme
            - p.sales_returns_discounts_millieme
            - p.cost_of_goods_sold_millieme AS gross_profit_millieme,
          p.other_income_millieme,
          p.other_expenses_millieme,
          p.gross_sales_revenue_millieme
            - p.sales_returns_discounts_millieme
            - p.cost_of_goods_sold_millieme
            + p.other_income_millieme
            - p.other_expenses_millieme AS net_profit_millieme,
          CASE
            WHEN p.gross_sales_revenue_millieme - p.sales_returns_discounts_millieme > 0
            THEN (
              (
                p.gross_sales_revenue_millieme
                - p.sales_returns_discounts_millieme
                - p.cost_of_goods_sold_millieme
                + p.other_income_millieme
                - p.other_expenses_millieme
              ) * 100.0
              / (p.gross_sales_revenue_millieme - p.sales_returns_discounts_millieme)
            )
            ELSE 0.0
          END AS profit_margin_percent,
          b.receivables_millieme,
          b.payables_millieme,
          b.cash_and_bank_millieme,
          b.inventory_cost_value_millieme,
          b.inventory_retail_value_millieme,
          CASE WHEN EXISTS (
            SELECT 1 FROM journal_entries
            WHERE status = 'posted' AND entry_date >= ? AND entry_date <= ?
          ) THEN 1 ELSE 0 END AS has_posted_entries
        FROM profit_components p
        CROSS JOIN balance_components b
        "#,
    )
    .bind(&date_from)
    .bind(&date_to)
    .bind(&date_from)
    .bind(&date_to)
    .bind(&date_to)
    .bind(&date_from)
    .bind(&date_to)
    .fetch_one(pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn report_financial_overview(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    date_from: String,
    date_to: String,
) -> Result<FinancialOverviewReport, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;

    let start = Instant::now();
    let result = report_financial_overview_impl(&pool, date_from, date_to).await;
    log_slow_query("report_financial_overview", start);
    result
}

#[cfg(test)]
mod financial_overview_tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn finance_test_pool() -> DbPool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("SQLite test pool should open");

        for statement in [
            "CREATE TABLE chart_of_accounts (id INTEGER PRIMARY KEY, code TEXT NOT NULL, account_type TEXT NOT NULL, parent_id INTEGER)",
            "CREATE TABLE journal_entries (id INTEGER PRIMARY KEY, entry_date TEXT NOT NULL, status TEXT NOT NULL)",
            "CREATE TABLE journal_lines (id INTEGER PRIMARY KEY, journal_entry_id INTEGER NOT NULL, account_id INTEGER NOT NULL, debit_millieme INTEGER NOT NULL DEFAULT 0, credit_millieme INTEGER NOT NULL DEFAULT 0)",
            "CREATE TABLE items (id INTEGER PRIMARY KEY, is_active INTEGER NOT NULL, current_stock INTEGER NOT NULL, average_cost_millieme INTEGER NOT NULL, sell_price_millieme INTEGER NOT NULL)",
            "CREATE TABLE invoices (id INTEGER PRIMARY KEY, created_at TEXT NOT NULL, status TEXT NOT NULL)",
            "CREATE TABLE invoice_items (id INTEGER PRIMARY KEY, invoice_id INTEGER NOT NULL, discount_millieme INTEGER NOT NULL DEFAULT 0)",
        ] {
            sqlx::query(statement)
                .execute(&pool)
                .await
                .expect("test schema statement should run");
        }

        sqlx::query(
            "INSERT INTO chart_of_accounts(id,code,account_type,parent_id) VALUES
             (1,'4000','revenue',NULL),
             (2,'4100','revenue',1),
             (3,'4200','revenue',1),
             (4,'5000','expense',NULL),
             (5,'6000','expense',NULL),
             (6,'6100','expense',5),
             (7,'4500','revenue',NULL),
             (8,'1100','asset',NULL),
             (9,'1110','asset',8),
             (10,'1400','asset',NULL),
             (11,'2100','liability',NULL),
             (12,'1300','asset',NULL)"
        )
        .execute(&pool)
        .await
        .expect("test accounts should be seeded");

        sqlx::query(
            "INSERT INTO items(id,is_active,current_stock,average_cost_millieme,sell_price_millieme) VALUES
             (1,1,5,2000,5000),
             (2,1,0,3000,6000)"
        )
        .execute(&pool)
        .await
        .expect("test stock should be seeded");

        sqlx::query(
            "INSERT INTO invoices(id,created_at,status) VALUES (1,'2027-01-05 10:00:00','paid')"
        )
        .execute(&pool)
        .await
        .expect("test invoice should be seeded");

        sqlx::query(
            "INSERT INTO invoice_items(id,invoice_id,discount_millieme) VALUES (1,1,5000)"
        )
        .execute(&pool)
        .await
        .expect("test invoice line discount should be seeded");

        sqlx::query(
            "INSERT INTO journal_entries(id,entry_date,status) VALUES
             (1,'2027-01-05','posted'),
             (2,'2027-01-06','posted'),
             (3,'2027-01-07','posted'),
             (4,'2027-01-08','posted'),
             (5,'2027-01-09','posted'),
             (6,'2027-01-10','posted'),
             (7,'2026-12-31','posted'),
             (8,'2027-01-11','draft')"
        )
        .execute(&pool)
        .await
        .expect("test entries should be seeded");

        sqlx::query(
            "INSERT INTO journal_lines(journal_entry_id,account_id,debit_millieme,credit_millieme) VALUES
             (1,9,70000,0),(1,10,30000,0),(1,2,0,100000),
             (2,3,10000,0),(2,9,0,10000),
             (3,4,40000,0),(3,12,0,40000),
             (4,9,5000,0),(4,7,0,5000),
             (5,6,15000,0),(5,9,0,15000),
             (6,12,8000,0),(6,11,0,8000),
             (7,2,0,900000),
             (8,2,0,700000)"
        )
        .execute(&pool)
        .await
        .expect("test journal lines should be seeded");

        pool
    }

    #[tokio::test]
    async fn financial_overview_uses_posted_ledger_and_separates_balance_sheet_values() {
        let pool = finance_test_pool().await;
        let report = report_financial_overview_impl(
            &pool,
            "2027-01-01".to_owned(),
            "2027-01-31".to_owned(),
        )
        .await
        .expect("financial overview should calculate");

        assert_eq!(report.gross_sales_revenue_millieme, 105_000);
        assert_eq!(report.sales_returns_discounts_millieme, 15_000);
        assert_eq!(report.net_sales_millieme, 90_000);
        assert_eq!(report.cost_of_goods_sold_millieme, 40_000);
        assert_eq!(report.gross_profit_millieme, 50_000);
        assert_eq!(report.other_income_millieme, 5_000);
        assert_eq!(report.other_expenses_millieme, 15_000);
        assert_eq!(report.net_profit_millieme, 40_000);
        assert_eq!(report.receivables_millieme, 30_000);
        assert_eq!(report.payables_millieme, 8_000);
        assert_eq!(report.cash_and_bank_millieme, 50_000);
        assert_eq!(report.inventory_cost_value_millieme, 10_000);
        assert_eq!(report.inventory_retail_value_millieme, 25_000);
        assert_eq!(report.has_posted_entries, 1);
    }

    #[tokio::test]
    async fn financial_overview_rejects_reversed_periods() {
        let pool = finance_test_pool().await;
        let error = report_financial_overview_impl(
            &pool,
            "2027-02-01".to_owned(),
            "2027-01-01".to_owned(),
        )
        .await
        .expect_err("reversed period must be rejected");

        assert_eq!(error.code, "VALIDATION_ERROR");
    }
}

async fn report_payment_methods_impl(
    pool: &DbPool,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<Vec<PaymentMethodRow>, AppError> {
    let date_from = normalize_optional_string(date_from);
    let date_to = normalize_optional_string(date_to);

    sqlx::query_as::<_, PaymentMethodRow>(
        r#"
        WITH method_totals AS (
          SELECT
            payment_method AS method,
            COUNT(*) AS invoice_count,
            COALESCE(SUM(total_millieme), 0) AS total_millieme
          FROM invoices
          WHERE status != 'cancelled'
            AND (? IS NULL OR DATE(created_at) >= ?)
            AND (? IS NULL OR DATE(created_at) <= ?)
          GROUP BY payment_method
        ),
        grand_total AS (
          SELECT COALESCE(SUM(total_millieme), 0) AS amount FROM method_totals
        )
        SELECT
          method,
          invoice_count,
          total_millieme,
          CASE
            WHEN grand_total.amount > 0 THEN (total_millieme * 100.0 / grand_total.amount)
            ELSE 0.0
          END AS percentage
        FROM method_totals, grand_total
        ORDER BY total_millieme DESC
        "#,
    )
    .bind(&date_from)
    .bind(&date_from)
    .bind(&date_to)
    .bind(&date_to)
    .fetch_all(pool)
    .await
    .map_err(Into::into)
}

async fn report_customer_balances_impl(
    pool: &DbPool,
) -> Result<Vec<CustomerBalanceRow>, AppError> {
    sqlx::query_as::<_, CustomerBalanceRow>(
        r#"
        SELECT
          c.id AS customer_id,
          c.name,
          c.phone,
          c.balance_millieme,
          COALESCE(COUNT(inv.id), 0) AS deferred_invoice_count,
          DATE(MIN(inv.created_at)) AS oldest_invoice_date
        FROM customers c
        LEFT JOIN invoices inv
          ON inv.customer_id = c.id
         AND inv.status != 'cancelled'
         AND inv.total_millieme > inv.paid_millieme
        WHERE c.balance_millieme > 0
        GROUP BY c.id, c.name, c.phone, c.balance_millieme
        ORDER BY c.balance_millieme DESC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(Into::into)
}

async fn report_supplier_balances_impl(
    pool: &DbPool,
) -> Result<Vec<SupplierBalanceRow>, AppError> {
    sqlx::query_as::<_, SupplierBalanceRow>(
        r#"
        SELECT
          s.id AS supplier_id,
          s.name,
          s.phone,
          s.balance_millieme,
          COALESCE(COUNT(pi.id), 0) AS deferred_invoice_count,
          DATE(MIN(pi.created_at)) AS oldest_invoice_date
        FROM suppliers s
        LEFT JOIN purchase_invoices pi
          ON pi.supplier_id = s.id
         AND pi.total_millieme > pi.paid_millieme
        WHERE s.balance_millieme > 0
        GROUP BY s.id, s.name, s.phone, s.balance_millieme
        ORDER BY s.balance_millieme DESC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(Into::into)
}

async fn report_customer_profits_impl(
    pool: &DbPool,
    date_from: Option<String>,
    date_to: Option<String>,
    search: Option<String>,
) -> Result<Vec<CustomerProfitRow>, AppError> {
    let date_from = normalize_optional_string(date_from);
    let date_to = normalize_optional_string(date_to);
    let search = normalize_optional_string(search);

    sqlx::query_as::<_, CustomerProfitRow>(
        r#"
        SELECT
          c.id AS customer_id,
          c.name,
          c.phone,
          COUNT(DISTINCT inv.id) AS invoice_count,
          COALESCE(SUM(ii.total_millieme), 0) AS total_revenue_millieme,
          COALESCE(SUM(ii.qty * ii.unit_cost_millieme), 0) AS total_cost_millieme,
          COALESCE(SUM(ii.total_millieme), 0) - COALESCE(SUM(ii.qty * ii.unit_cost_millieme), 0) AS gross_profit_millieme
        FROM customers c
        JOIN invoices inv ON inv.customer_id = c.id AND inv.status != 'cancelled'
        JOIN invoice_items ii ON ii.invoice_id = inv.id
        JOIN items i ON i.id = ii.item_id
        WHERE (? IS NULL OR DATE(inv.created_at) >= ?)
          AND (? IS NULL OR DATE(inv.created_at) <= ?)
          AND (? IS NULL OR c.name LIKE '%' || ? || '%' OR c.phone LIKE '%' || ? || '%')
        GROUP BY c.id, c.name, c.phone
        ORDER BY gross_profit_millieme DESC
        "#,
    )
    .bind(&date_from)
    .bind(&date_from)
    .bind(&date_to)
    .bind(&date_to)
    .bind(&search)
    .bind(&search)
    .bind(&search)
    .fetch_all(pool)
    .await
    .map_err(Into::into)
}

async fn report_item_profits_impl(
    pool: &DbPool,
    date_from: Option<String>,
    date_to: Option<String>,
    search: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<TopItemRow>, AppError> {
    let date_from = normalize_optional_string(date_from);
    let date_to = normalize_optional_string(date_to);
    let search = normalize_optional_string(search);
    let limit = limit.unwrap_or(50).max(1);

    sqlx::query_as::<_, TopItemRow>(
        r#"
        SELECT
          ii.item_id,
          i.name_ar,
          COALESCE(SUM(ii.qty), 0) AS total_qty_sold,
          COALESCE(SUM(ii.total_millieme), 0) AS total_revenue_millieme,
          COALESCE(SUM(ii.qty * ii.unit_cost_millieme), 0) AS total_cost_millieme,
          COALESCE(SUM(ii.total_millieme), 0) - COALESCE(SUM(ii.qty * ii.unit_cost_millieme), 0) AS gross_profit_millieme
        FROM invoice_items ii
        JOIN items i ON i.id = ii.item_id
        JOIN invoices inv ON inv.id = ii.invoice_id
        WHERE inv.status != 'cancelled'
          AND (? IS NULL OR DATE(inv.created_at) >= ?)
          AND (? IS NULL OR DATE(inv.created_at) <= ?)
          AND (? IS NULL OR i.name_ar LIKE '%' || ? || '%' OR i.barcode = ?)
        GROUP BY ii.item_id, i.name_ar
        ORDER BY gross_profit_millieme DESC
        LIMIT ?
        "#,
    )
    .bind(&date_from)
    .bind(&date_from)
    .bind(&date_to)
    .bind(&date_to)
    .bind(&search)
    .bind(&search)
    .bind(&search)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(Into::into)
}

async fn report_stock_valuation_impl(
    pool: &DbPool,
    search: Option<String>,
) -> Result<Vec<StockValuationRow>, AppError> {
    let search = normalize_optional_string(search);

    sqlx::query_as::<_, StockValuationRow>(
        r#"
        SELECT
          i.id AS item_id,
          i.name_ar,
          i.barcode,
          i.current_stock,
          i.average_cost_millieme AS buy_price_millieme,
          i.sell_price_millieme,
          i.current_stock * i.average_cost_millieme AS cost_value_millieme,
          i.current_stock * i.sell_price_millieme AS retail_value_millieme,
          i.current_stock * (i.sell_price_millieme - i.average_cost_millieme) AS potential_profit_millieme
        FROM items i
        WHERE i.is_active = 1
          AND i.current_stock > 0
          AND (? IS NULL OR i.name_ar LIKE '%' || ? || '%' OR i.barcode = ?)
        ORDER BY cost_value_millieme DESC
        "#,
    )
    .bind(&search)
    .bind(&search)
    .bind(&search)
    .fetch_all(pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn report_daily_sales(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    date: Option<String>,
) -> Result<DailySalesReport, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;

    let start = Instant::now();
    let result = report_daily_sales_impl(&pool, date).await;
    log_slow_query("report_daily_sales", start);
    result
}

#[tauri::command]
pub async fn report_sales_by_period(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    date_from: String,
    date_to: String,
    group_by: String,
) -> Result<Vec<PeriodSalesRow>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;

    let start = Instant::now();
    let result = report_sales_by_period_impl(&pool, date_from, date_to, group_by).await;
    log_slow_query("report_sales_by_period", start);
    result
}

#[tauri::command]
pub async fn report_top_items(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    date_from: Option<String>,
    date_to: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<TopItemRow>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;

    let start = Instant::now();
    let result = report_top_items_impl(&pool, date_from, date_to, limit).await;
    log_slow_query("report_top_items", start);
    result
}

#[tauri::command]
pub async fn report_low_stock(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    threshold: Option<i64>,
) -> Result<Vec<LowStockItem>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ANY_ROLE).await?;

    let start = Instant::now();
    let result = report_low_stock_impl(&pool, threshold).await;
    log_slow_query("report_low_stock", start);
    result
}

#[tauri::command]
pub async fn report_profit_analysis(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    date_from: String,
    date_to: String,
) -> Result<ProfitReport, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;

    let start = Instant::now();
    let result = report_profit_analysis_impl(&pool, date_from, date_to).await;
    log_slow_query("report_profit_analysis", start);
    result
}

#[tauri::command]
pub async fn report_payment_methods(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<Vec<PaymentMethodRow>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;

    let start = Instant::now();
    let result = report_payment_methods_impl(&pool, date_from, date_to).await;
    log_slow_query("report_payment_methods", start);
    result
}

#[tauri::command]
pub async fn report_customer_balances(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<Vec<CustomerBalanceRow>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;

    let start = Instant::now();
    let result = report_customer_balances_impl(&pool).await;
    log_slow_query("report_customer_balances", start);
    result
}

#[tauri::command]
pub async fn report_supplier_balances(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<Vec<SupplierBalanceRow>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;

    let start = Instant::now();
    let result = report_supplier_balances_impl(&pool).await;
    log_slow_query("report_supplier_balances", start);
    result
}

#[tauri::command]
pub async fn report_customer_profits(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    date_from: Option<String>,
    date_to: Option<String>,
    search: Option<String>,
) -> Result<Vec<CustomerProfitRow>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;

    let start = Instant::now();
    let result = report_customer_profits_impl(&pool, date_from, date_to, search).await;
    log_slow_query("report_customer_profits", start);
    result
}

#[tauri::command]
pub async fn report_item_profits(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    date_from: Option<String>,
    date_to: Option<String>,
    search: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<TopItemRow>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;

    let start = Instant::now();
    let result = report_item_profits_impl(&pool, date_from, date_to, search, limit).await;
    log_slow_query("report_item_profits", start);
    result
}

#[tauri::command]
pub async fn report_stock_valuation(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    search: Option<String>,
) -> Result<Vec<StockValuationRow>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;

    let start = Instant::now();
    let result = report_stock_valuation_impl(&pool, search).await;
    log_slow_query("report_stock_valuation", start);
    result
}
