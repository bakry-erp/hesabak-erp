use chrono::Datelike;
use sqlx::{sqlite::Sqlite, Transaction};
use crate::errors::AppError;

#[derive(Clone, Copy, Debug)]
pub struct PostingLine {
    pub account_code: &'static str,
    pub account_name: &'static str,
    pub account_type: &'static str,
    pub debit_millieme: i64,
    pub credit_millieme: i64,
}

async fn ensure_account(
    tx: &mut Transaction<'_, Sqlite>,
    code: &str,
    name_ar: &str,
    account_type: &str,
) -> Result<i64, AppError> {
    sqlx::query(
        "INSERT OR IGNORE INTO chart_of_accounts(code,name_ar,account_type,is_control)
         VALUES(?,?,?,1)",
    )
    .bind(code)
    .bind(name_ar)
    .bind(account_type)
    .execute(&mut **tx)
    .await?;

    sqlx::query_scalar("SELECT id FROM chart_of_accounts WHERE code=?")
        .bind(code)
        .fetch_one(&mut **tx)
        .await
        .map_err(Into::into)
}

async fn ensure_open_period(
    tx: &mut Transaction<'_, Sqlite>,
    entry_date: &str,
) -> Result<i64, AppError> {
    let date = entry_date.get(0..10).unwrap_or(entry_date);
    let parsed = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|_| AppError::validation("تاريخ الحركة غير صالح لإنشاء الفترة المالية"))?;

    let existing: Option<(i64, String)> = sqlx::query_as(
        "SELECT id,status FROM fiscal_periods
         WHERE starts_on<=? AND ends_on>=?
         ORDER BY starts_on DESC LIMIT 1",
    )
    .bind(date)
    .bind(date)
    .fetch_optional(&mut **tx)
    .await?;

    if let Some((id, status)) = existing {
        if status != "open" {
            return Err(AppError::validation("الفترة المالية مغلقة ولا تقبل ترحيل الحركة"));
        }
        return Ok(id);
    }

    let year = parsed.year();
    let starts_on = format!("{year:04}-01-01");
    let ends_on = format!("{year:04}-12-31");
    let overlapping: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM fiscal_periods
         WHERE starts_on<=? AND ends_on>=?",
    )
    .bind(&ends_on)
    .bind(&starts_on)
    .fetch_one(&mut **tx)
    .await?;
    if overlapping > 0 {
        return Err(AppError::validation("تاريخ الحركة يقع خارج نطاق فترة مالية موجودة؛ راجع إعداد الفترات"));
    }

    let name = format!("السنة المالية {year}");
    let result = sqlx::query(
        "INSERT INTO fiscal_periods(name,starts_on,ends_on,status) VALUES(?,?,?,'open')",
    )
    .bind(name)
    .bind(&starts_on)
    .bind(&ends_on)
    .execute(&mut **tx)
    .await?;
    Ok(result.last_insert_rowid())
}

pub async fn post_balanced_entry(
    tx: &mut Transaction<'_, Sqlite>,
    entry_date: &str,
    description: &str,
    source_type: &str,
    source_id: i64,
    created_by: Option<i64>,
    lines: &[PostingLine],
) -> Result<bool, AppError> {
    if source_id <= 0 || source_type.trim().is_empty() {
        return Err(AppError::validation("مرجع القيد المحاسبي غير صالح"));
    }
    let exists: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM journal_entries WHERE source_type=? AND source_id=?",
    )
    .bind(source_type)
    .bind(source_id)
    .fetch_one(&mut **tx)
    .await?;
    if exists > 0 {
        return Ok(false);
    }
    if lines.len() < 2 {
        return Err(AppError::validation("القيد المحاسبي يحتاج إلى سطرين على الأقل"));
    }

    let mut debit_total: i128 = 0;
    let mut credit_total: i128 = 0;
    for line in lines {
        if line.debit_millieme < 0
            || line.credit_millieme < 0
            || (line.debit_millieme > 0) == (line.credit_millieme > 0)
        {
            return Err(AppError::validation("سطر القيد المحاسبي غير صالح"));
        }
        debit_total += i128::from(line.debit_millieme);
        credit_total += i128::from(line.credit_millieme);
    }
    if debit_total <= 0 || debit_total != credit_total {
        return Err(AppError::validation("القيد المحاسبي غير متوازن"));
    }

    let period_id = ensure_open_period(tx, entry_date).await?;
    let next_number: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(id),0)+1 FROM journal_entries",
    )
    .fetch_one(&mut **tx)
    .await?;
    let entry_no = format!("AUTO-{next_number:08}");

    let result = sqlx::query(
        "INSERT INTO journal_entries(entry_no,entry_date,description,source_type,source_id,period_id,status,created_by)
         VALUES(?,?,?,?,?,?,'draft',?)",
    )
    .bind(entry_no)
    .bind(&entry_date[..10.min(entry_date.len())])
    .bind(description)
    .bind(source_type)
    .bind(source_id)
    .bind(period_id)
    .bind(created_by)
    .execute(&mut **tx)
    .await?;
    let entry_id = result.last_insert_rowid();

    for line in lines {
        let account_id = ensure_account(
            tx,
            line.account_code,
            line.account_name,
            line.account_type,
        )
        .await?;
        sqlx::query(
            "INSERT INTO journal_lines(journal_entry_id,account_id,debit_millieme,credit_millieme)
             VALUES(?,?,?,?)",
        )
        .bind(entry_id)
        .bind(account_id)
        .bind(line.debit_millieme)
        .bind(line.credit_millieme)
        .execute(&mut **tx)
        .await?;
    }

    sqlx::query(
        "UPDATE journal_entries SET status='posted',posted_at=datetime('now') WHERE id=?",
    )
    .bind(entry_id)
    .execute(&mut **tx)
    .await?;
    Ok(true)
}

fn payment_account(method: &str) -> (&'static str, &'static str) {
    match method {
        "bank" | "transfer" => ("1210", "الحساب البنكي الرئيسي"),
        "card" | "split" => ("1220", "متحصلات إلكترونية قيد التسوية"),
        _ => ("1110", "الخزينة الرئيسية"),
    }
}

pub async fn post_sale_invoice(
    tx: &mut Transaction<'_, Sqlite>,
    invoice_id: i64,
    created_by: Option<i64>,
) -> Result<(), AppError> {
    let invoice: (String, i64, i64, i64, i64, i64, String, String) = sqlx::query_as(
        "SELECT DATE(created_at),subtotal_millieme,discount_millieme,tax_millieme,
                total_millieme,paid_millieme,payment_method,status
         FROM invoices WHERE id=?",
    )
    .bind(invoice_id)
    .fetch_one(&mut **tx)
    .await?;
    if invoice.7 == "cancelled" {
        return Ok(());
    }

    let mut lines = Vec::new();
    if invoice.5 > 0 {
        let (cash_code, cash_name) = payment_account(if invoice.6 == "deferred" { "cash" } else { &invoice.6 });
        lines.push(PostingLine {
            account_code: cash_code,
            account_name: cash_name,
            account_type: "asset",
            debit_millieme: invoice.5,
            credit_millieme: 0,
        });
    }
    let receivable = invoice.4 - invoice.5;
    if receivable > 0 {
        lines.push(PostingLine {
            account_code: "1400",
            account_name: "العملاء",
            account_type: "asset",
            debit_millieme: receivable,
            credit_millieme: 0,
        });
    }
    if invoice.2 > 0 {
        lines.push(PostingLine {
            account_code: "4200",
            account_name: "مردودات وخصومات المبيعات",
            account_type: "expense",
            debit_millieme: invoice.2,
            credit_millieme: 0,
        });
    }
    let sales_gross = invoice.1;
    if sales_gross > 0 {
        lines.push(PostingLine {
            account_code: "4100",
            account_name: "إيرادات المبيعات",
            account_type: "revenue",
            debit_millieme: 0,
            credit_millieme: sales_gross,
        });
    }
    if invoice.3 > 0 {
        lines.push(PostingLine {
            account_code: "2200",
            account_name: "ضريبة القيمة المضافة المستحقة",
            account_type: "liability",
            debit_millieme: 0,
            credit_millieme: invoice.3,
        });
    }

    if !lines.is_empty() {
        post_balanced_entry(
            tx,
            &invoice.0,
            "إثبات فاتورة مبيعات",
            "sale_invoice",
            invoice_id,
            created_by,
            &lines,
        )
        .await?;
    }

    let cogs: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(qty*unit_cost_millieme),0) FROM invoice_items WHERE invoice_id=?",
    )
    .bind(invoice_id)
    .fetch_one(&mut **tx)
    .await?;
    if cogs > 0 {
        let cogs_lines = [
            PostingLine {
                account_code: "5000",
                account_name: "تكلفة البضاعة المباعة",
                account_type: "expense",
                debit_millieme: cogs,
                credit_millieme: 0,
            },
            PostingLine {
                account_code: "1300",
                account_name: "المخزون",
                account_type: "asset",
                debit_millieme: 0,
                credit_millieme: cogs,
            },
        ];
        post_balanced_entry(
            tx,
            &invoice.0,
            "إثبات تكلفة البضاعة المباعة",
            "sale_cogs",
            invoice_id,
            created_by,
            &cogs_lines,
        )
        .await?;
    }
    Ok(())
}

pub async fn post_purchase_invoice(
    tx: &mut Transaction<'_, Sqlite>,
    purchase_id: i64,
    created_by: Option<i64>,
) -> Result<(), AppError> {
    post_purchase_invoice_as(tx, purchase_id, created_by, "purchase_invoice").await
}

pub async fn post_purchase_invoice_as(
    tx: &mut Transaction<'_, Sqlite>,
    purchase_id: i64,
    created_by: Option<i64>,
    source_type: &str,
) -> Result<(), AppError> {
    let invoice: (String, i64, i64, i64, i64, String, Option<i64>) = sqlx::query_as(
        "SELECT DATE(created_at),subtotal_millieme,discount_millieme,total_millieme,paid_millieme,payment_method,supplier_id
         FROM purchase_invoices WHERE id=?",
    )
    .bind(purchase_id)
    .fetch_one(&mut **tx)
    .await?;

    if invoice.3 <= 0 {
        return Ok(());
    }

    let mut lines = vec![PostingLine {
        account_code: "1300",
        account_name: "المخزون",
        account_type: "asset",
        debit_millieme: invoice.3,
        credit_millieme: 0,
    }];
    if invoice.4 > 0 {
        let (cash_code, cash_name) = payment_account(&invoice.5);
        lines.push(PostingLine {
            account_code: cash_code,
            account_name: cash_name,
            account_type: "asset",
            debit_millieme: 0,
            credit_millieme: invoice.4,
        });
    }
    let payable = invoice.3 - invoice.4;
    if payable > 0 {
        let (payable_code, payable_name) = if invoice.6.is_some() {
            ("2100", "الموردون")
        } else {
            ("2400", "التزامات مشتريات غير مسندة")
        };
        lines.push(PostingLine {
            account_code: payable_code,
            account_name: payable_name,
            account_type: "liability",
            debit_millieme: 0,
            credit_millieme: payable,
        });
    }
    post_balanced_entry(
        tx,
        &invoice.0,
        "إثبات فاتورة مشتريات",
        source_type,
        purchase_id,
        created_by,
        &lines,
    )
    .await?;
    Ok(())
}


pub async fn post_sales_return(
    tx: &mut Transaction<'_, Sqlite>,
    return_id: i64,
    created_by: Option<i64>,
) -> Result<(), AppError> {
    let details: (String, i64, String, Option<i64>, Option<i64>) = sqlx::query_as(
        "SELECT DATE(r.created_at),r.total_millieme,r.refund_method,i.customer_id,c.balance_millieme
         FROM returns r
         JOIN invoices i ON i.id=r.original_invoice_id
         LEFT JOIN customers c ON c.id=i.customer_id
         WHERE r.id=?",
    )
    .bind(return_id)
    .fetch_one(&mut **tx)
    .await?;

    if details.1 > 0 {
        let base_return: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(CASE WHEN i.total_millieme>0
                        THEN CAST(ri.total_millieme*(i.subtotal_millieme-i.discount_millieme)/i.total_millieme AS INTEGER)
                        ELSE ri.total_millieme END),0)
             FROM return_items ri
             JOIN returns r ON r.id=ri.return_id
             JOIN invoices i ON i.id=r.original_invoice_id
             WHERE ri.return_id=?",
        )
        .bind(return_id)
        .fetch_one(&mut **tx)
        .await?;
        let tax_return = (details.1 - base_return).max(0);

        let mut lines = Vec::new();
        if base_return > 0 {
            lines.push(PostingLine {
                account_code: "4200",
                account_name: "مردودات وخصومات المبيعات",
                account_type: "revenue",
                debit_millieme: base_return,
                credit_millieme: 0,
            });
        }
        if tax_return > 0 {
            lines.push(PostingLine {
                account_code: "2200",
                account_name: "ضريبة القيمة المضافة المستحقة",
                account_type: "liability",
                debit_millieme: tax_return,
                credit_millieme: 0,
            });
        }
        if details.2 == "cash" {
            lines.push(PostingLine {
                account_code: "1110",
                account_name: "الخزينة الرئيسية",
                account_type: "asset",
                debit_millieme: 0,
                credit_millieme: details.1,
            });
        } else {
            // Credit returns first settle any customer receivable. Any excess
            // becomes a customer credit liability, never a negative receivable.
            let balance_after_return = details.4.unwrap_or(0);
            let balance_before_return = balance_after_return.saturating_add(details.1);
            let receivable_applied = if details.3.is_some() {
                balance_before_return.max(0).min(details.1)
            } else {
                0
            };
            let customer_credit = details.1 - receivable_applied;

            if receivable_applied > 0 {
                lines.push(PostingLine {
                    account_code: "1400",
                    account_name: "العملاء",
                    account_type: "asset",
                    debit_millieme: 0,
                    credit_millieme: receivable_applied,
                });
            }
            if customer_credit > 0 {
                lines.push(PostingLine {
                    account_code: "2300",
                    account_name: "أرصدة دائنة للعملاء",
                    account_type: "liability",
                    debit_millieme: 0,
                    credit_millieme: customer_credit,
                });
            }
        }

        post_balanced_entry(
            tx,
            &details.0,
            "إثبات مردودات مبيعات",
            "sales_return",
            return_id,
            created_by,
            &lines,
        )
        .await?;
    }

    let cogs: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(qty*unit_cost_millieme),0) FROM return_items WHERE return_id=?",
    )
    .bind(return_id)
    .fetch_one(&mut **tx)
    .await?;
    if cogs > 0 {
        let cogs_lines = [
            PostingLine {
                account_code: "1300",
                account_name: "المخزون",
                account_type: "asset",
                debit_millieme: cogs,
                credit_millieme: 0,
            },
            PostingLine {
                account_code: "5000",
                account_name: "تكلفة البضاعة المباعة",
                account_type: "expense",
                debit_millieme: 0,
                credit_millieme: cogs,
            },
        ];
        post_balanced_entry(
            tx,
            &details.0,
            "عكس تكلفة البضاعة المرتجعة",
            "sales_return_cogs",
            return_id,
            created_by,
            &cogs_lines,
        )
        .await?;
    }
    Ok(())
}

/// Reverses the most recent posted purchase-invoice entry before an edit.
/// The original remains immutable; the reversal is a separate, balanced posted entry.
pub async fn reverse_latest_purchase_entry(
    tx: &mut Transaction<'_, Sqlite>,
    purchase_id: i64,
    created_by: Option<i64>,
) -> Result<Option<String>, AppError> {
    let original: Option<(i64, String)> = sqlx::query_as(
        "SELECT id,source_type FROM journal_entries
         WHERE source_id=?
           AND source_type LIKE 'purchase_invoice%'
           AND reversal_of IS NULL
           AND status='posted'
         ORDER BY id DESC LIMIT 1",
    )
    .bind(purchase_id)
    .fetch_optional(&mut **tx)
    .await?;

    let Some((original_id, _original_type)) = original else {
        return Ok(None);
    };

    let revision_number: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM journal_entries
         WHERE source_id=? AND source_type LIKE 'purchase_invoice%'
           AND reversal_of IS NULL",
    )
    .bind(purchase_id)
    .fetch_one(&mut **tx)
    .await?;
    let reversal_type = format!("purchase_invoice_reversal_{revision_number}");
    let revision_type = format!("purchase_invoice_revision_{revision_number}");

    let today: String = sqlx::query_scalar("SELECT DATE('now','localtime')")
        .fetch_one(&mut **tx)
        .await?;
    let period_id = ensure_open_period(tx, &today).await?;
    let next_number: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(id),0)+1 FROM journal_entries",
    )
    .fetch_one(&mut **tx)
    .await?;
    let entry_no = format!("REV-{next_number:08}");
    let reversal_id = sqlx::query(
        "INSERT INTO journal_entries(entry_no,entry_date,description,source_type,source_id,period_id,status,reversal_of,created_by)
         VALUES(?,?,? ,?,?,?,'draft',?,?)",
    )
    .bind(entry_no)
    .bind(&today)
    .bind("عكس قيد فاتورة مشتريات معدّلة")
    .bind(&reversal_type)
    .bind(original_id)
    .bind(period_id)
    .bind(original_id)
    .bind(created_by)
    .execute(&mut **tx)
    .await?
    .last_insert_rowid();

    let original_lines: Vec<(i64, i64, i64)> = sqlx::query_as(
        "SELECT account_id,debit_millieme,credit_millieme
         FROM journal_lines WHERE journal_entry_id=? ORDER BY id ASC",
    )
    .bind(original_id)
    .fetch_all(&mut **tx)
    .await?;
    if original_lines.len() < 2 {
        return Err(AppError::validation("القيد الأصلي غير مكتمل ولا يمكن عكسه بأمان"));
    }

    for (account_id, debit, credit) in original_lines {
        sqlx::query(
            "INSERT INTO journal_lines(journal_entry_id,account_id,debit_millieme,credit_millieme)
             VALUES(?,?,?,?)",
        )
        .bind(reversal_id)
        .bind(account_id)
        .bind(credit)
        .bind(debit)
        .execute(&mut **tx)
        .await?;
    }

    sqlx::query(
        "UPDATE journal_entries SET status='posted',posted_at=datetime('now') WHERE id=?",
    )
    .bind(reversal_id)
    .execute(&mut **tx)
    .await?;

    Ok(Some(revision_type))
}


pub async fn post_customer_payment(
    tx: &mut Transaction<'_, Sqlite>,
    payment_id: i64,
    receivable_applied_millieme: i64,
    created_by: Option<i64>,
) -> Result<(), AppError> {
    let payment: (String, i64, String, i64) = sqlx::query_as(
        "SELECT DATE(created_at),amount_millieme,method,entity_id
         FROM payments WHERE id=? AND entity_type='customer' AND direction='in'",
    )
    .bind(payment_id)
    .fetch_one(&mut **tx)
    .await?;
    if receivable_applied_millieme < 0 || receivable_applied_millieme > payment.1 {
        return Err(AppError::validation("توزيع تحصيل العميل غير صحيح"));
    }

    let (cash_code, cash_name) = payment_account(&payment.2);
    let credit_excess = payment.1 - receivable_applied_millieme;
    let mut lines = vec![PostingLine {
        account_code: cash_code,
        account_name: cash_name,
        account_type: "asset",
        debit_millieme: payment.1,
        credit_millieme: 0,
    }];
    if receivable_applied_millieme > 0 {
        lines.push(PostingLine {
            account_code: "1400",
            account_name: "العملاء",
            account_type: "asset",
            debit_millieme: 0,
            credit_millieme: receivable_applied_millieme,
        });
    }
    if credit_excess > 0 {
        lines.push(PostingLine {
            account_code: "2300",
            account_name: "أرصدة دائنة للعملاء",
            account_type: "liability",
            debit_millieme: 0,
            credit_millieme: credit_excess,
        });
    }

    post_balanced_entry(
        tx,
        &payment.0,
        "تحصيل من عميل",
        "customer_payment",
        payment_id,
        created_by,
        &lines,
    )
    .await?;
    Ok(())
}

pub async fn post_supplier_payment(
    tx: &mut Transaction<'_, Sqlite>,
    payment_id: i64,
    payable_applied_millieme: i64,
    created_by: Option<i64>,
) -> Result<(), AppError> {
    let payment: (String, i64, String, i64) = sqlx::query_as(
        "SELECT DATE(created_at),amount_millieme,method,entity_id
         FROM payments WHERE id=? AND entity_type='supplier' AND direction='out'",
    )
    .bind(payment_id)
    .fetch_one(&mut **tx)
    .await?;
    if payable_applied_millieme < 0 || payable_applied_millieme > payment.1 {
        return Err(AppError::validation("توزيع دفعة المورد غير صحيح"));
    }

    let (cash_code, cash_name) = payment_account(&payment.2);
    let supplier_advance = payment.1 - payable_applied_millieme;
    let mut lines = Vec::new();
    if payable_applied_millieme > 0 {
        lines.push(PostingLine {
            account_code: "2100",
            account_name: "الموردون",
            account_type: "liability",
            debit_millieme: payable_applied_millieme,
            credit_millieme: 0,
        });
    }
    if supplier_advance > 0 {
        lines.push(PostingLine {
            account_code: "1500",
            account_name: "دفعات مقدمة للموردين",
            account_type: "asset",
            debit_millieme: supplier_advance,
            credit_millieme: 0,
        });
    }
    lines.push(PostingLine {
        account_code: cash_code,
        account_name: cash_name,
        account_type: "asset",
        debit_millieme: 0,
        credit_millieme: payment.1,
    });

    post_balanced_entry(
        tx,
        &payment.0,
        "سداد إلى مورد",
        "supplier_payment",
        payment_id,
        created_by,
        &lines,
    )
    .await?;
    Ok(())
}

pub async fn post_expense(
    tx: &mut Transaction<'_, Sqlite>,
    expense_id: i64,
    created_by: Option<i64>,
) -> Result<(), AppError> {
    let (date, amount): (String, i64) = sqlx::query_as(
        "SELECT DATE(created_at),amount_millieme FROM expenses WHERE id=?",
    )
    .bind(expense_id)
    .fetch_one(&mut **tx)
    .await?;
    if amount <= 0 {
        return Err(AppError::validation("قيمة المصروف غير صحيحة"));
    }
    let lines = [
        PostingLine {
            account_code: "6400",
            account_name: "مصروفات تشغيلية عامة",
            account_type: "expense",
            debit_millieme: amount,
            credit_millieme: 0,
        },
        PostingLine {
            account_code: "1110",
            account_name: "الخزينة الرئيسية",
            account_type: "asset",
            debit_millieme: 0,
            credit_millieme: amount,
        },
    ];
    post_balanced_entry(
        tx,
        &date,
        "إثبات مصروف تشغيلي",
        "expense",
        expense_id,
        created_by,
        &lines,
    )
    .await?;
    Ok(())
}


/// Posts a change to the signed customer balance without treating it as sales
/// revenue. Positive balances are receivables; negative balances are customer
/// credits owed by the shop.
pub async fn post_customer_balance_change(
    tx: &mut Transaction<'_, Sqlite>,
    source_type: &str,
    source_id: i64,
    old_balance_millieme: i64,
    new_balance_millieme: i64,
    created_by: Option<i64>,
) -> Result<(), AppError> {
    if old_balance_millieme == new_balance_millieme {
        return Ok(());
    }

    let old_credit = old_balance_millieme
        .checked_neg()
        .ok_or_else(|| AppError::validation("رصيد العميل أكبر من الحد المسموح"))?
        .max(0);
    let new_credit = new_balance_millieme
        .checked_neg()
        .ok_or_else(|| AppError::validation("رصيد العميل أكبر من الحد المسموح"))?
        .max(0);
    let receivable_delta = new_balance_millieme.max(0)
        .checked_sub(old_balance_millieme.max(0))
        .ok_or_else(|| AppError::validation("تغيير رصيد العميل خارج النطاق المسموح"))?;
    let credit_delta = new_credit
        .checked_sub(old_credit)
        .ok_or_else(|| AppError::validation("تغيير رصيد العميل خارج النطاق المسموح"))?;
    let net_debit_delta = receivable_delta
        .checked_sub(credit_delta)
        .ok_or_else(|| AppError::validation("تغيير رصيد العميل خارج النطاق المسموح"))?;

    let mut lines = Vec::new();
    if receivable_delta > 0 {
        lines.push(PostingLine {
            account_code: "1400",
            account_name: "العملاء",
            account_type: "asset",
            debit_millieme: receivable_delta,
            credit_millieme: 0,
        });
    } else if receivable_delta < 0 {
        lines.push(PostingLine {
            account_code: "1400",
            account_name: "العملاء",
            account_type: "asset",
            debit_millieme: 0,
            credit_millieme: receivable_delta.checked_neg().ok_or_else(|| {
                AppError::validation("تغيير رصيد العميل خارج النطاق المسموح")
            })?,
        });
    }

    if credit_delta > 0 {
        lines.push(PostingLine {
            account_code: "2300",
            account_name: "أرصدة دائنة للعملاء",
            account_type: "liability",
            debit_millieme: 0,
            credit_millieme: credit_delta,
        });
    } else if credit_delta < 0 {
        lines.push(PostingLine {
            account_code: "2300",
            account_name: "أرصدة دائنة للعملاء",
            account_type: "liability",
            debit_millieme: credit_delta.checked_neg().ok_or_else(|| {
                AppError::validation("تغيير رصيد العميل خارج النطاق المسموح")
            })?,
            credit_millieme: 0,
        });
    }

    if net_debit_delta > 0 {
        lines.push(PostingLine {
            account_code: "3200",
            account_name: "أرصدة افتتاحية وتسويات أرصدة سابقة",
            account_type: "equity",
            debit_millieme: 0,
            credit_millieme: net_debit_delta,
        });
    } else if net_debit_delta < 0 {
        lines.push(PostingLine {
            account_code: "3200",
            account_name: "أرصدة افتتاحية وتسويات أرصدة سابقة",
            account_type: "equity",
            debit_millieme: net_debit_delta.checked_neg().ok_or_else(|| {
                AppError::validation("تغيير رصيد العميل خارج النطاق المسموح")
            })?,
            credit_millieme: 0,
        });
    }

    let entry_date = chrono::Local::now().format("%Y-%m-%d").to_string();
    post_balanced_entry(
        tx,
        &entry_date,
        "إثبات/تسوية رصيد افتتاحي لعميل",
        source_type,
        source_id,
        created_by,
        &lines,
    )
    .await?;
    Ok(())
}

/// Posts a change to the signed supplier balance. Positive balances are
/// payables; negative balances are advances paid to the supplier.
pub async fn post_supplier_balance_change(
    tx: &mut Transaction<'_, Sqlite>,
    source_type: &str,
    source_id: i64,
    old_balance_millieme: i64,
    new_balance_millieme: i64,
    created_by: Option<i64>,
) -> Result<(), AppError> {
    if old_balance_millieme == new_balance_millieme {
        return Ok(());
    }

    let old_advance = old_balance_millieme
        .checked_neg()
        .ok_or_else(|| AppError::validation("رصيد المورد أكبر من الحد المسموح"))?
        .max(0);
    let new_advance = new_balance_millieme
        .checked_neg()
        .ok_or_else(|| AppError::validation("رصيد المورد أكبر من الحد المسموح"))?
        .max(0);
    let payable_delta = new_balance_millieme.max(0)
        .checked_sub(old_balance_millieme.max(0))
        .ok_or_else(|| AppError::validation("تغيير رصيد المورد خارج النطاق المسموح"))?;
    let advance_delta = new_advance
        .checked_sub(old_advance)
        .ok_or_else(|| AppError::validation("تغيير رصيد المورد خارج النطاق المسموح"))?;
    let net_debit_delta = advance_delta
        .checked_sub(payable_delta)
        .ok_or_else(|| AppError::validation("تغيير رصيد المورد خارج النطاق المسموح"))?;

    let mut lines = Vec::new();
    if payable_delta > 0 {
        lines.push(PostingLine {
            account_code: "2100",
            account_name: "الموردون",
            account_type: "liability",
            debit_millieme: 0,
            credit_millieme: payable_delta,
        });
    } else if payable_delta < 0 {
        lines.push(PostingLine {
            account_code: "2100",
            account_name: "الموردون",
            account_type: "liability",
            debit_millieme: payable_delta.checked_neg().ok_or_else(|| {
                AppError::validation("تغيير رصيد المورد خارج النطاق المسموح")
            })?,
            credit_millieme: 0,
        });
    }

    if advance_delta > 0 {
        lines.push(PostingLine {
            account_code: "1500",
            account_name: "دفعات مقدمة للموردين",
            account_type: "asset",
            debit_millieme: advance_delta,
            credit_millieme: 0,
        });
    } else if advance_delta < 0 {
        lines.push(PostingLine {
            account_code: "1500",
            account_name: "دفعات مقدمة للموردين",
            account_type: "asset",
            debit_millieme: 0,
            credit_millieme: advance_delta.checked_neg().ok_or_else(|| {
                AppError::validation("تغيير رصيد المورد خارج النطاق المسموح")
            })?,
        });
    }

    if net_debit_delta > 0 {
        lines.push(PostingLine {
            account_code: "3200",
            account_name: "أرصدة افتتاحية وتسويات أرصدة سابقة",
            account_type: "equity",
            debit_millieme: 0,
            credit_millieme: net_debit_delta,
        });
    } else if net_debit_delta < 0 {
        lines.push(PostingLine {
            account_code: "3200",
            account_name: "أرصدة افتتاحية وتسويات أرصدة سابقة",
            account_type: "equity",
            debit_millieme: net_debit_delta.checked_neg().ok_or_else(|| {
                AppError::validation("تغيير رصيد المورد خارج النطاق المسموح")
            })?,
            credit_millieme: 0,
        });
    }

    let entry_date = chrono::Local::now().format("%Y-%m-%d").to_string();
    post_balanced_entry(
        tx,
        &entry_date,
        "إثبات/تسوية رصيد افتتاحي لمورد",
        source_type,
        source_id,
        created_by,
        &lines,
    )
    .await?;
    Ok(())
}
