-- Keep customer/supplier subledger balances aligned with the general ledger.
CREATE TABLE IF NOT EXISTS opening_balance_adjustments (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  entity_type TEXT NOT NULL CHECK(entity_type IN ('customer','supplier')),
  entity_id INTEGER NOT NULL,
  old_balance_millieme INTEGER NOT NULL,
  new_balance_millieme INTEGER NOT NULL,
  created_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  CHECK(old_balance_millieme <> new_balance_millieme)
);

CREATE INDEX IF NOT EXISTS idx_opening_balance_adjustments_entity
ON opening_balance_adjustments(entity_type, entity_id, created_at);

INSERT OR IGNORE INTO chart_of_accounts(code,name_ar,account_type,is_control)
VALUES('3200','أرصدة افتتاحية وتسويات أرصدة سابقة','equity',1);

UPDATE chart_of_accounts
SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='3000')
WHERE code='3200' AND parent_id IS NULL;

