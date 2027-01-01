use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};
use tauri::State;

use crate::{
    commands::{auth::SessionStore, guard},
    db::DbPool,
    errors::AppError,
};

#[derive(Debug, Serialize, FromRow)]
pub struct ChartAccount {
    pub id: i64,
    pub code: String,
    pub name_ar: String,
    pub name_en: Option<String>,
    pub account_type: String,
    pub parent_id: Option<i64>,
    pub is_control: i64,
    pub is_active: i64,
    pub created_at: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct FiscalPeriod {
    pub id: i64,
    pub name: String,
    pub starts_on: String,
    pub ends_on: String,
    pub status: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct JournalEntrySummary {
    pub id: i64,
    pub entry_no: String,
    pub entry_date: String,
    pub description: String,
    pub source_type: String,
    pub source_id: Option<i64>,
    pub period_id: Option<i64>,
    pub status: String,
    pub reversal_of: Option<i64>,
    pub posted_at: Option<String>,
    pub created_at: String,
    pub total_debit_millieme: i64,
    pub total_credit_millieme: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TrialBalanceRow {
    pub account_id: i64,
    pub code: String,
    pub name_ar: String,
    pub account_type: String,
    pub total_debit_millieme: i64,
    pub total_credit_millieme: i64,
    pub debit_balance_millieme: i64,
    pub credit_balance_millieme: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateChartAccountPayload {
    pub code: String,
    pub name_ar: String,
    pub name_en: Option<String>,
    pub account_type: String,
    pub parent_id: Option<i64>,
    pub is_control: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateFiscalPeriodPayload {
    pub name: String,
    pub starts_on: String,
    pub ends_on: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalLineInput {
    pub account_id: i64,
    pub debit_millieme: i64,
    pub credit_millieme: i64,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateJournalEntryPayload {
    pub entry_date: String,
    pub description: String,
    pub period_id: i64,
    pub lines: Vec<JournalLineInput>,
}

const ACCOUNT_TYPES: &[&str] = &["asset", "liability", "equity", "revenue", "expense"];

fn validate_iso_date(value: &str, label: &str) -> Result<(), AppError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| AppError::validation(&format!("{label} يجب أن يكون بصيغة YYYY-MM-DD")))
}

fn validate_journal_lines(lines: &[JournalLineInput]) -> Result<(i64, i64), AppError> {
    if lines.len() < 2 {
        return Err(AppError::validation("القيد يجب أن يحتوي على سطرين على الأقل"));
    }

    let mut debit_total: i128 = 0;
    let mut credit_total: i128 = 0;

    for line in lines {
        if line.account_id <= 0 || line.debit_millieme < 0 || line.credit_millieme < 0 {
            return Err(AppError::validation("بيانات سطر القيد غير صحيحة"));
        }
        let has_debit = line.debit_millieme > 0;
        let has_credit = line.credit_millieme > 0;
        if has_debit == has_credit {
            return Err(AppError::validation("كل سطر يجب أن يكون مدينًا أو دائنًا فقط"));
        }
        debit_total += i128::from(line.debit_millieme);
        credit_total += i128::from(line.credit_millieme);
    }

    if debit_total <= 0 || debit_total != credit_total {
        return Err(AppError::validation("القيد غير متوازن: إجمالي المدين يجب أن يساوي إجمالي الدائن"));
    }

    let debit = i64::try_from(debit_total)
        .map_err(|_| AppError::validation("إجمالي المدين أكبر من النطاق المسموح"))?;
    let credit = i64::try_from(credit_total)
        .map_err(|_| AppError::validation("إجمالي الدائن أكبر من النطاق المسموح"))?;
    Ok((debit, credit))
}

async fn validate_period(
    pool: &SqlitePool,
    period_id: i64,
    entry_date: &str,
) -> Result<(), AppError> {
    validate_iso_date(entry_date, "تاريخ القيد")?;
    let period = sqlx::query_as::<_, (String, String, String)>(
        "SELECT starts_on, ends_on, status FROM fiscal_periods WHERE id = ?",
    )
    .bind(period_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::not_found("الفترة المالية"))?;

    if period.2 != "open" {
        return Err(AppError::validation("الفترة المالية مغلقة ولا تقبل قيودًا جديدة"));
    }
    if entry_date < period.0.as_str() || entry_date > period.1.as_str() {
        return Err(AppError::validation("تاريخ القيد خارج نطاق الفترة المالية"));
    }
    Ok(())
}

#[tauri::command]
pub async fn list_chart_accounts(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<Vec<ChartAccount>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;
    sqlx::query_as::<_, ChartAccount>(
        "SELECT id, code, name_ar, name_en, account_type, parent_id, is_control, is_active, created_at
         FROM chart_of_accounts ORDER BY code ASC",
    )
    .fetch_all(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn create_chart_account(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    payload: CreateChartAccountPayload,
) -> Result<ChartAccount, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;
    let code = payload.code.trim();
    let name_ar = payload.name_ar.trim();
    if code.is_empty() || name_ar.is_empty() {
        return Err(AppError::validation("كود الحساب واسم الحساب مطلوبان"));
    }
    if !ACCOUNT_TYPES.contains(&payload.account_type.as_str()) {
        return Err(AppError::validation("نوع الحساب غير صالح"));
    }
    if let Some(parent_id) = payload.parent_id {
        let exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM chart_of_accounts WHERE id = ? AND is_active = 1",
        )
        .bind(parent_id)
        .fetch_one(&*pool)
        .await?;
        if exists == 0 {
            return Err(AppError::not_found("الحساب الرئيسي"));
        }
    }

    let result = sqlx::query(
        "INSERT INTO chart_of_accounts(code, name_ar, name_en, account_type, parent_id, is_control)
         VALUES(?, ?, ?, ?, ?, ?)",
    )
    .bind(code)
    .bind(name_ar)
    .bind(payload.name_en.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(payload.account_type)
    .bind(payload.parent_id)
    .bind(if payload.is_control.unwrap_or(false) { 1_i64 } else { 0_i64 })
    .execute(&*pool)
    .await?;

    sqlx::query_as::<_, ChartAccount>(
        "SELECT id, code, name_ar, name_en, account_type, parent_id, is_control, is_active, created_at
         FROM chart_of_accounts WHERE id = ?",
    )
    .bind(result.last_insert_rowid())
    .fetch_one(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn list_fiscal_periods(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<Vec<FiscalPeriod>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;
    sqlx::query_as::<_, FiscalPeriod>(
        "SELECT id, name, starts_on, ends_on, status FROM fiscal_periods ORDER BY starts_on DESC",
    )
    .fetch_all(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn create_fiscal_period(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    payload: CreateFiscalPeriodPayload,
) -> Result<FiscalPeriod, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_ONLY).await?;
    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::validation("اسم الفترة المالية مطلوب"));
    }
    validate_iso_date(&payload.starts_on, "تاريخ البداية")?;
    validate_iso_date(&payload.ends_on, "تاريخ النهاية")?;
    if payload.starts_on > payload.ends_on {
        return Err(AppError::validation("تاريخ بداية الفترة يجب ألا يتجاوز تاريخ نهايتها"));
    }
    let overlap: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM fiscal_periods WHERE starts_on <= ? AND ends_on >= ?",
    )
    .bind(&payload.ends_on)
    .bind(&payload.starts_on)
    .fetch_one(&*pool)
    .await?;
    if overlap > 0 {
        return Err(AppError::validation("نطاق الفترة يتداخل مع فترة مالية موجودة"));
    }

    let result = sqlx::query(
        "INSERT INTO fiscal_periods(name, starts_on, ends_on, status) VALUES(?, ?, ?, 'open')",
    )
    .bind(name)
    .bind(&payload.starts_on)
    .bind(&payload.ends_on)
    .execute(&*pool)
    .await?;

    sqlx::query_as::<_, FiscalPeriod>(
        "SELECT id, name, starts_on, ends_on, status FROM fiscal_periods WHERE id = ?",
    )
    .bind(result.last_insert_rowid())
    .fetch_one(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn create_journal_entry(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    payload: CreateJournalEntryPayload,
) -> Result<i64, AppError> {
    let current_user = guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;
    let description = payload.description.trim();
    if description.is_empty() {
        return Err(AppError::validation("وصف القيد مطلوب"));
    }
    validate_period(&pool, payload.period_id, &payload.entry_date).await?;
    let _totals = validate_journal_lines(&payload.lines)?;

    let mut tx = pool.begin().await?;
    let next_number: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(id), 0) + 1 FROM journal_entries",
    )
    .fetch_one(&mut *tx)
    .await?;
    let entry_no = format!("JE-{next_number:06}");

    let result = sqlx::query(
        "INSERT INTO journal_entries(entry_no, entry_date, description, source_type, period_id, status, created_by)
         VALUES(?, ?, ?, 'manual', ?, 'draft', (SELECT id FROM users WHERE id = ?))",
    )
    .bind(entry_no)
    .bind(&payload.entry_date)
    .bind(description)
    .bind(payload.period_id)
    .bind(current_user.id)
    .execute(&mut *tx)
    .await?;
    let entry_id = result.last_insert_rowid();

    for line in &payload.lines {
        let account_exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM chart_of_accounts WHERE id = ? AND is_active = 1",
        )
        .bind(line.account_id)
        .fetch_one(&mut *tx)
        .await?;
        if account_exists == 0 {
            return Err(AppError::not_found("حساب في سطر القيد"));
        }

        sqlx::query(
            "INSERT INTO journal_lines(journal_entry_id, account_id, description, debit_millieme, credit_millieme)
             VALUES(?, ?, ?, ?, ?)",
        )
        .bind(entry_id)
        .bind(line.account_id)
        .bind(line.description.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(line.debit_millieme)
        .bind(line.credit_millieme)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(entry_id)
}

#[tauri::command]
pub async fn post_journal_entry(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    entry_id: i64,
) -> Result<bool, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;
    if entry_id <= 0 {
        return Err(AppError::validation("رقم القيد غير صحيح"));
    }

    let mut tx = pool.begin().await?;
    let status: Option<(String, Option<i64>)> = sqlx::query_as(
        "SELECT status, period_id FROM journal_entries WHERE id = ?",
    )
    .bind(entry_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((status, period_id)) = status else {
        return Err(AppError::not_found("القيد"));
    };
    if status != "draft" {
        return Err(AppError::validation("لا يمكن ترحيل قيد ليس في حالة مسودة"));
    }
    let period_id = period_id.ok_or_else(|| AppError::validation("القيد غير مرتبط بفترة مالية"))?;

    let (line_count, debit_total, credit_total): (i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(debit_millieme),0), COALESCE(SUM(credit_millieme),0)
         FROM journal_lines WHERE journal_entry_id = ?",
    )
    .bind(entry_id)
    .fetch_one(&mut *tx)
    .await?;
    if line_count < 2 || debit_total <= 0 || debit_total != credit_total {
        return Err(AppError::validation("القيد غير متوازن أو لا يحتوي على سطرين على الأقل"));
    }
    let entry_date: String = sqlx::query_scalar(
        "SELECT entry_date FROM journal_entries WHERE id = ?",
    )
    .bind(entry_id)
    .fetch_one(&mut *tx)
    .await?;
    validate_period(&pool, period_id, &entry_date).await?;

    sqlx::query(
        "UPDATE journal_entries SET status = 'posted', posted_at = datetime('now') WHERE id = ?",
    )
    .bind(entry_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(true)
}

#[tauri::command]
pub async fn list_journal_entries(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<Vec<JournalEntrySummary>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;
    if let Some(ref date) = date_from {
        validate_iso_date(date, "تاريخ البداية")?;
    }
    if let Some(ref date) = date_to {
        validate_iso_date(date, "تاريخ النهاية")?;
    }

    sqlx::query_as::<_, JournalEntrySummary>(
        "SELECT je.id, je.entry_no, je.entry_date, je.description, je.source_type, je.source_id,
                je.period_id, je.status, je.reversal_of, je.posted_at, je.created_at,
                COALESCE(SUM(jl.debit_millieme),0) AS total_debit_millieme,
                COALESCE(SUM(jl.credit_millieme),0) AS total_credit_millieme
         FROM journal_entries je
         LEFT JOIN journal_lines jl ON jl.journal_entry_id = je.id
         WHERE (? IS NULL OR je.entry_date >= ?)
           AND (? IS NULL OR je.entry_date <= ?)
         GROUP BY je.id
         ORDER BY je.entry_date DESC, je.id DESC
         LIMIT 500",
    )
    .bind(date_from.as_deref())
    .bind(date_from.as_deref())
    .bind(date_to.as_deref())
    .bind(date_to.as_deref())
    .fetch_all(&*pool)
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn get_trial_balance(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<Vec<TrialBalanceRow>, AppError> {
    guard::require_role(&sessions, &pool, token, guard::ADMIN_OR_ACCOUNTANT).await?;
    if let Some(ref date) = date_from {
        validate_iso_date(date, "تاريخ البداية")?;
    }
    if let Some(ref date) = date_to {
        validate_iso_date(date, "تاريخ النهاية")?;
    }

    let rows = sqlx::query_as::<_, (i64, String, String, String, i64, i64)>(
        "SELECT a.id, a.code, a.name_ar, a.account_type,
                COALESCE(totals.total_debit_millieme,0),
                COALESCE(totals.total_credit_millieme,0)
         FROM chart_of_accounts a
         LEFT JOIN (
             SELECT jl.account_id,
                    SUM(jl.debit_millieme) AS total_debit_millieme,
                    SUM(jl.credit_millieme) AS total_credit_millieme
             FROM journal_lines jl
             INNER JOIN journal_entries je ON je.id = jl.journal_entry_id
             WHERE je.status = 'posted'
               AND (? IS NULL OR je.entry_date >= ?)
               AND (? IS NULL OR je.entry_date <= ?)
             GROUP BY jl.account_id
         ) totals ON totals.account_id = a.id
         WHERE a.is_active = 1
         ORDER BY a.code ASC",
    )
    .bind(date_from.as_deref())
    .bind(date_from.as_deref())
    .bind(date_to.as_deref())
    .bind(date_to.as_deref())
    .fetch_all(&*pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|(account_id, code, name_ar, account_type, debit, credit)| {
            let is_debit_normal = matches!(account_type.as_str(), "asset" | "expense");
            let net = debit - credit;
            TrialBalanceRow {
                account_id,
                code,
                name_ar,
                account_type,
                total_debit_millieme: debit,
                total_credit_millieme: credit,
                debit_balance_millieme: if is_debit_normal { net.max(0) } else { (-net).max(0) },
                credit_balance_millieme: if is_debit_normal { (-net).max(0) } else { net.max(0) },
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(account_id: i64, debit: i64, credit: i64) -> JournalLineInput {
        JournalLineInput {
            account_id,
            debit_millieme: debit,
            credit_millieme: credit,
            description: None,
        }
    }

    #[test]
    fn accepts_balanced_journal_lines() {
        let result = validate_journal_lines(&[line(1, 1500, 0), line(2, 0, 1500)]);
        assert_eq!(result.unwrap(), (1500, 1500));
    }

    #[test]
    fn rejects_unbalanced_journal_lines() {
        let result = validate_journal_lines(&[line(1, 1500, 0), line(2, 0, 1499)]);
        assert!(result.is_err());
    }

    #[test]
    fn rejects_lines_with_both_sides_or_neither_side() {
        assert!(validate_journal_lines(&[line(1, 1500, 500), line(2, 0, 1000)]).is_err());
        assert!(validate_journal_lines(&[line(1, 0, 0), line(2, 0, 1000)]).is_err());
    }

    #[test]
    fn rejects_zero_or_negative_account_ids() {
        assert!(validate_journal_lines(&[line(0, 1000, 0), line(2, 0, 1000)]).is_err());
    }

    #[test]
    fn validates_iso_dates() {
        assert!(validate_iso_date("2027-01-01", "date").is_ok());
        assert!(validate_iso_date("01/01/2027", "date").is_err());
    }
}
