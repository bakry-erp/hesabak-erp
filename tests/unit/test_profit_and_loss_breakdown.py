from app.modules.reports.profit import COGS_SOURCE_TYPES, calculate_profit_totals


def test_profit_and_loss_separates_cost_of_sales_from_operating_expenses() -> None:
    totals = calculate_profit_totals(
        revenue_minor=125_000,
        total_expense_minor=87_500,
        cost_of_sales_minor=62_500,
    )
    assert totals.gross_profit_minor == 62_500
    assert totals.operating_expenses_minor == 25_000
    assert totals.net_profit_minor == 37_500
    assert totals.net_profit_minor == totals.revenue_minor - 87_500


def test_sales_returns_can_reduce_cost_of_sales_without_breaking_reconciliation() -> None:
    totals = calculate_profit_totals(
        revenue_minor=90_000,
        total_expense_minor=35_000,
        cost_of_sales_minor=20_000,
    )
    assert totals.gross_profit_minor == 70_000
    assert totals.operating_expenses_minor == 15_000
    assert totals.net_profit_minor == 55_000


def test_cost_of_sales_is_derived_from_posting_source_types() -> None:
    assert COGS_SOURCE_TYPES == {
        "sales_invoice_cogs",
        "sales_credit_note",
        "purchase_debit_note",
    }
