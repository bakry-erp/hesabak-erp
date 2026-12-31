"""Pure profit-and-loss arithmetic shared by API, dashboard and tests.

All inputs are integer minor currency units. Collections and supplier payments
are cash-flow figures, not revenue or expense; inventory purchases are capitalized
as stock until the related item is sold and COGS is posted.
"""
from __future__ import annotations

from dataclasses import dataclass


COGS_SOURCE_TYPES = frozenset(
    {
        "sales_invoice_cogs",
        "sales_credit_note",
        "purchase_debit_note",
    }
)


@dataclass(frozen=True)
class ProfitTotals:
    revenue_minor: int
    cost_of_sales_minor: int
    operating_expenses_minor: int
    gross_profit_minor: int
    net_profit_minor: int


def calculate_profit_totals(
    *, revenue_minor: int, total_expense_minor: int, cost_of_sales_minor: int
) -> ProfitTotals:
    """Split total ledger expenses into COGS and operating expense without drift."""
    operating_expenses = total_expense_minor - cost_of_sales_minor
    gross_profit = revenue_minor - cost_of_sales_minor
    net_profit = gross_profit - operating_expenses
    if net_profit != revenue_minor - total_expense_minor:
        raise ArithmeticError("Profit and loss subtotals do not reconcile to the ledger total.")
    return ProfitTotals(
        revenue_minor=revenue_minor,
        cost_of_sales_minor=cost_of_sales_minor,
        operating_expenses_minor=operating_expenses,
        gross_profit_minor=gross_profit,
        net_profit_minor=net_profit,
    )
