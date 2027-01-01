-- Multiple warehouses with backward-compatible single-stock ledger.
CREATE TABLE IF NOT EXISTS warehouses (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  code TEXT NOT NULL UNIQUE,
  name_ar TEXT NOT NULL,
  address TEXT,
  phone TEXT,
  is_main INTEGER NOT NULL DEFAULT 0 CHECK(is_main IN (0,1)),
  is_active INTEGER NOT NULL DEFAULT 1 CHECK(is_active IN (0,1)),
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_warehouses_single_main
ON warehouses(is_main) WHERE is_main=1;

INSERT OR IGNORE INTO warehouses(code,name_ar,is_main,is_active)
VALUES('MAIN','المخزن الرئيسي',1,1);

ALTER TABLE stock_movements
ADD COLUMN warehouse_id INTEGER REFERENCES warehouses(id);

CREATE TABLE IF NOT EXISTS warehouse_stock (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  warehouse_id INTEGER NOT NULL REFERENCES warehouses(id),
  item_id INTEGER NOT NULL REFERENCES items(id),
  quantity INTEGER NOT NULL DEFAULT 0,
  updated_at TEXT NOT NULL DEFAULT (datetime('now')),
  UNIQUE(warehouse_id,item_id)
);
CREATE INDEX IF NOT EXISTS idx_warehouse_stock_item ON warehouse_stock(item_id);
CREATE INDEX IF NOT EXISTS idx_warehouse_stock_warehouse ON warehouse_stock(warehouse_id);

-- Preserve the existing aggregate quantity as opening stock in the main warehouse.
INSERT OR IGNORE INTO warehouse_stock(warehouse_id,item_id,quantity)
SELECT (SELECT id FROM warehouses WHERE is_main=1 LIMIT 1), id, current_stock
FROM items;

-- Legacy sales/purchases/returns/adjustments without warehouse_id are assigned
-- to the main warehouse. This only records future movements; existing item totals
-- are seeded above to avoid replaying historic movement rows twice.
CREATE TRIGGER IF NOT EXISTS trg_stock_movement_to_warehouse
AFTER INSERT ON stock_movements
BEGIN
  INSERT INTO warehouse_stock(warehouse_id,item_id,quantity,updated_at)
  SELECT COALESCE(NEW.warehouse_id,(SELECT id FROM warehouses WHERE is_main=1 LIMIT 1)),
         NEW.item_id, NEW.delta, datetime('now')
  WHERE COALESCE(NEW.warehouse_id,(SELECT id FROM warehouses WHERE is_main=1 LIMIT 1)) IS NOT NULL
  ON CONFLICT(warehouse_id,item_id)
  DO UPDATE SET quantity=warehouse_stock.quantity+excluded.quantity,
                updated_at=datetime('now');
END;

CREATE TABLE IF NOT EXISTS stock_transfers (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  transfer_no TEXT NOT NULL UNIQUE,
  from_warehouse_id INTEGER NOT NULL REFERENCES warehouses(id),
  to_warehouse_id INTEGER NOT NULL REFERENCES warehouses(id),
  status TEXT NOT NULL DEFAULT 'posted' CHECK(status IN ('draft','posted','cancelled')),
  notes TEXT,
  created_by INTEGER REFERENCES users(id),
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  CHECK(from_warehouse_id <> to_warehouse_id)
);
CREATE TABLE IF NOT EXISTS stock_transfer_items (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  transfer_id INTEGER NOT NULL REFERENCES stock_transfers(id) ON DELETE CASCADE,
  item_id INTEGER NOT NULL REFERENCES items(id),
  quantity INTEGER NOT NULL CHECK(quantity > 0),
  UNIQUE(transfer_id,item_id)
);
CREATE INDEX IF NOT EXISTS idx_stock_transfer_date ON stock_transfers(created_at DESC);

CREATE TABLE IF NOT EXISTS stock_count_sessions (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  count_no TEXT NOT NULL UNIQUE,
  warehouse_id INTEGER NOT NULL REFERENCES warehouses(id),
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','counted','posted','cancelled')),
  notes TEXT,
  created_by INTEGER REFERENCES users(id),
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  posted_at TEXT
);
CREATE TABLE IF NOT EXISTS stock_count_lines (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  count_id INTEGER NOT NULL REFERENCES stock_count_sessions(id) ON DELETE CASCADE,
  item_id INTEGER NOT NULL REFERENCES items(id),
  expected_quantity INTEGER NOT NULL,
  counted_quantity INTEGER,
  difference INTEGER,
  UNIQUE(count_id,item_id)
);
CREATE INDEX IF NOT EXISTS idx_stock_count_warehouse_status
ON stock_count_sessions(warehouse_id,status);
