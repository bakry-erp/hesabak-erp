-- Hesabak ERP: double-entry accounting foundation. Amounts are integer millièmes (1 EGP = 1000).
-- Posted entries are immutable; corrections use reversal entries.
CREATE TABLE IF NOT EXISTS fiscal_periods (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL,
  starts_on TEXT NOT NULL,
  ends_on TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'open' CHECK(status IN ('open','closed')),
  CHECK(starts_on <= ends_on), UNIQUE(starts_on, ends_on)
);
CREATE TABLE IF NOT EXISTS chart_of_accounts (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  code TEXT NOT NULL UNIQUE,
  name_ar TEXT NOT NULL,
  name_en TEXT,
  account_type TEXT NOT NULL CHECK(account_type IN ('asset','liability','equity','revenue','expense')),
  parent_id INTEGER REFERENCES chart_of_accounts(id),
  is_control INTEGER NOT NULL DEFAULT 0 CHECK(is_control IN (0,1)),
  is_active INTEGER NOT NULL DEFAULT 1 CHECK(is_active IN (0,1)),
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_accounts_parent ON chart_of_accounts(parent_id);
CREATE TABLE IF NOT EXISTS journal_entries (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  entry_no TEXT NOT NULL UNIQUE,
  entry_date TEXT NOT NULL,
  description TEXT NOT NULL,
  source_type TEXT NOT NULL DEFAULT 'manual',
  source_id INTEGER,
  period_id INTEGER REFERENCES fiscal_periods(id),
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','posted','reversed')),
  reversal_of INTEGER REFERENCES journal_entries(id),
  created_by INTEGER REFERENCES users(id),
  posted_at TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_journal_date ON journal_entries(entry_date);
CREATE INDEX IF NOT EXISTS idx_journal_status ON journal_entries(status);
CREATE TABLE IF NOT EXISTS journal_lines (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  journal_entry_id INTEGER NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
  account_id INTEGER NOT NULL REFERENCES chart_of_accounts(id),
  description TEXT,
  debit_millieme INTEGER NOT NULL DEFAULT 0 CHECK(debit_millieme >= 0),
  credit_millieme INTEGER NOT NULL DEFAULT 0 CHECK(credit_millieme >= 0),
  CHECK((debit_millieme > 0 AND credit_millieme = 0) OR (credit_millieme > 0 AND debit_millieme = 0))
);
CREATE INDEX IF NOT EXISTS idx_journal_lines_entry ON journal_lines(journal_entry_id);
CREATE INDEX IF NOT EXISTS idx_journal_lines_account ON journal_lines(account_id);
CREATE TABLE IF NOT EXISTS cost_centers (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  code TEXT NOT NULL UNIQUE,
  name_ar TEXT NOT NULL,
  is_active INTEGER NOT NULL DEFAULT 1 CHECK(is_active IN (0,1))
);
CREATE TABLE IF NOT EXISTS journal_line_cost_centers (
  journal_line_id INTEGER NOT NULL REFERENCES journal_lines(id) ON DELETE CASCADE,
  cost_center_id INTEGER NOT NULL REFERENCES cost_centers(id),
  amount_millieme INTEGER NOT NULL CHECK(amount_millieme > 0),
  PRIMARY KEY(journal_line_id, cost_center_id)
);
-- Prevent editing/deleting a posted journal or its lines.
CREATE TRIGGER IF NOT EXISTS trg_posted_journal_no_update
BEFORE UPDATE ON journal_entries WHEN OLD.status = 'posted'
BEGIN SELECT RAISE(ABORT, 'posted journal entries are immutable'); END;
CREATE TRIGGER IF NOT EXISTS trg_posted_journal_no_delete
BEFORE DELETE ON journal_entries WHEN OLD.status = 'posted'
BEGIN SELECT RAISE(ABORT, 'posted journal entries cannot be deleted'); END;
CREATE TRIGGER IF NOT EXISTS trg_posted_line_no_insert
BEFORE INSERT ON journal_lines WHEN (SELECT status FROM journal_entries WHERE id=NEW.journal_entry_id) = 'posted'
BEGIN SELECT RAISE(ABORT, 'posted journal lines are immutable'); END;
CREATE TRIGGER IF NOT EXISTS trg_posted_line_no_update
BEFORE UPDATE ON journal_lines WHEN (SELECT status FROM journal_entries WHERE id=OLD.journal_entry_id) = 'posted'
BEGIN SELECT RAISE(ABORT, 'posted journal lines are immutable'); END;
CREATE TRIGGER IF NOT EXISTS trg_posted_line_no_delete
BEFORE DELETE ON journal_lines WHEN (SELECT status FROM journal_entries WHERE id=OLD.journal_entry_id) = 'posted'
BEGIN SELECT RAISE(ABORT, 'posted journal lines are immutable'); END;
