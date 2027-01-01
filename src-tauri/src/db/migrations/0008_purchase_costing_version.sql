-- Flag purchase invoices whose inventory cost has been calculated using
-- the net-of-header-discount weighted-average method.
ALTER TABLE purchase_invoices
ADD COLUMN stock_cost_version INTEGER NOT NULL DEFAULT 0
CHECK(stock_cost_version IN (0,1));
