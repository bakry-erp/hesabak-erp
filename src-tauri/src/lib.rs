mod commands;
mod db;
mod errors;
mod models;
mod services;

use serde::Serialize;
use tauri::{Manager, State};

use commands::branches::{create_branch, list_branches, set_branch_active, update_branch};
use commands::{
    accounting::{
        create_chart_account, create_fiscal_period, create_journal_entry, get_trial_balance,
        list_chart_accounts, list_fiscal_periods, list_journal_entries, post_journal_entry,
    },
    warehouses::{
        create_warehouse, list_warehouses, list_warehouse_stock, list_stock_transfers, transfer_stock,
        create_stock_count, list_stock_counts, get_stock_count_lines,
        set_stock_count_quantity, post_stock_count,
    },
    auth::{
        change_own_password, create_user, deactivate_user, get_current_user, list_login_users, list_users, login, logout, update_user,
        SessionStore,
    },
    customers::{create_customer, delete_customer, get_customer, list_customers, update_customer},
    finance::{
        create_expense, get_all_deferred_invoices, get_cash_summary, get_customer_ledger,
        list_expense_categories, list_expenses, list_payments, record_customer_payment,
        record_invoice_payment, record_supplier_payment,
    },
    force_error, ping,
    inventory::get_item_movements,
    inventory::adjust_stock,
    license::{activate_local_license, get_local_license_device_info, get_local_license_status},
    items::{
        create_category, create_item, delete_category, delete_item, get_item_by_barcode,
        list_categories, list_items, update_item,
    },
    print::{
        generate_invoice_pdf, get_barcode_print_data, get_invoice_print_data,
        get_label_printer_list, get_purchase_print_data, get_return_print_data, list_printers,
        open_whatsapp_with_invoice,
    },
    reports::{
        report_customer_balances, report_customer_profits, report_daily_sales, report_financial_overview, report_item_profits,
        report_low_stock, report_payment_methods, report_profit_analysis, report_sales_by_period,
        report_stock_valuation, report_supplier_balances, report_top_items,
    },
    sales::{
        create_return, create_sale_invoice, get_invoice_detail, get_invoice_stats, list_invoices,
        search_items,
    },
    purchases::{
        create_purchase_invoice, get_item_purchase_history, get_purchase_detail, get_purchase_stats,
        list_purchases, update_purchase_invoice,
    },
    backup::{get_backup_directory, import_json_backup, import_sqlite_backup, list_backups, restore_backup, set_backup_directory, trigger_backup},
    notifications::{delete_notification, get_notification_preferences, get_unread_notification_count, list_notifications, mark_all_notifications_read, mark_notification_read, update_notification_preferences},
    sessions::{
        close_session, get_active_session, get_session_sales_total_millieme, open_session,
    },
    suppliers::{create_supplier, delete_supplier, get_supplier, list_suppliers, update_supplier},
    settings::{
        get_db_file_size,
        get_local_runtime_info,
        get_public_branding,
        get_setting,
        get_settings,
        update_settings,
        vacuum_database,
        is_first_launch,
        complete_setup,
        seed_sample_data,
    },
    customers::import_customers_csv,
    items::import_items_csv,
    suppliers::import_suppliers_csv,
};
use db::DbPool;
use errors::AppError;
use services::backup::BackupService;

#[derive(Debug, Serialize)]
struct DbInfo {
    journal_mode: String,
}

#[tauri::command]
async fn get_db_info(
    pool: State<'_, DbPool>,
    sessions: State<'_, SessionStore>,
    token: Option<String>,
) -> Result<DbInfo, AppError> {
    commands::guard::require_role(&sessions, &pool, token, commands::guard::ANY_ROLE).await?;

    let row: (String,) = sqlx::query_as("PRAGMA journal_mode;")
        .fetch_one(&*pool)
        .await?;

    Ok(DbInfo {
        journal_mode: row.0,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let pool = tauri::async_runtime::block_on(db::get_pool());
            let backup_service = BackupService::new();
            let configured_backup_dir = tauri::async_runtime::block_on(async {
                sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key='backup_directory'")
                    .fetch_optional(&pool).await.unwrap_or(None)
            });
            if let Some(path) = configured_backup_dir {
                let path = std::path::PathBuf::from(path);
                if backup_service.set_backup_directory(path.clone()).is_err() {
                    // Keep the selected path even while a removable drive is offline.
                    // Backup attempts must report the unavailable destination instead
                    // of silently writing into the default folder.
                    let _ = backup_service.remember_backup_directory(path);
                }
            }
            let worker_pool = pool.clone();
            app.manage(pool);
            app.manage(backup_service.clone());
            app.manage(SessionStore::default());
            let backup_worker = backup_service.clone();

            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(4 * 60 * 60)).await;

                    if let Err(error) = backup_worker
                        .create_backup_with_checkpoint(&worker_pool)
                        .await
                    {
                        eprintln!("Automatic periodic backup failed: {error:?}");
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_db_info,
            get_local_runtime_info,
            login,
            list_login_users,
            get_local_license_device_info,
            get_local_license_status,
            activate_local_license,
            logout,
            list_branches,
            create_branch,
            update_branch,
            set_branch_active,
            list_warehouses,
            create_warehouse,
            list_warehouse_stock,
            transfer_stock,
            list_stock_transfers,
            create_stock_count,
            list_stock_counts,
            get_stock_count_lines,
            set_stock_count_quantity,
            post_stock_count,
            list_chart_accounts,
            create_chart_account,
            list_fiscal_periods,
            create_fiscal_period,
            create_journal_entry,
            post_journal_entry,
            list_journal_entries,
            get_trial_balance,
            get_current_user,
            change_own_password,
            list_users,
            create_user,
            update_user,
            deactivate_user,
            ping,
            force_error,
            list_items,
            search_items,
            get_item_by_barcode,
            create_item,
            update_item,
            delete_item,
            get_item_movements,
            adjust_stock,
            list_categories,
            create_category,
            delete_category,
            list_customers,
            get_customer,
            create_customer,
            update_customer,
            delete_customer,
            import_customers_csv,
            get_active_session,
            open_session,
            close_session,
            get_session_sales_total_millieme,
            trigger_backup,
            list_backups,
            restore_backup,
            get_backup_directory,
            set_backup_directory,
            import_json_backup,
            import_sqlite_backup,
            list_notifications,
            get_unread_notification_count,
            mark_notification_read,
            mark_all_notifications_read,
            delete_notification,
            get_notification_preferences,
            update_notification_preferences,
            create_sale_invoice,
            create_return,
            list_invoices,
            get_invoice_detail,
            get_invoice_stats,
            list_purchases,
            get_purchase_detail,
            create_purchase_invoice,
            update_purchase_invoice,
            get_purchase_stats,
            get_item_purchase_history,
            generate_invoice_pdf,
            get_invoice_print_data,
            get_purchase_print_data,
            get_return_print_data,
            get_barcode_print_data,
            open_whatsapp_with_invoice,
            list_printers,
            get_label_printer_list,
            create_expense,
            list_expenses,
            list_expense_categories,
            get_cash_summary,
            list_payments,
            record_customer_payment,
            record_supplier_payment,
            get_customer_ledger,
            get_all_deferred_invoices,
            record_invoice_payment,
            list_suppliers,
            get_supplier,
            create_supplier,
            update_supplier,
            delete_supplier,
            import_items_csv,
            import_suppliers_csv,
            get_settings,
            get_public_branding,
            update_settings,
            get_setting,
            vacuum_database,
            get_db_file_size,
            is_first_launch,
            complete_setup,
            seed_sample_data,
            report_daily_sales,
            report_sales_by_period,
            report_top_items,
            report_low_stock,
            report_profit_analysis,
            report_financial_overview,
            report_payment_methods,
            report_customer_balances,
            report_supplier_balances,
            report_customer_profits,
            report_item_profits,
            report_stock_valuation
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
