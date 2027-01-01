-- Hesabak ERP enterprise modules. All monetary values are integer millièmes (EGP * 1000).
PRAGMA foreign_keys = ON;

-- Branches: every operational document may optionally reference a branch.
CREATE TABLE IF NOT EXISTS branches (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  code TEXT NOT NULL UNIQUE,
  name_ar TEXT NOT NULL,
  address TEXT,
  phone TEXT,
  is_main INTEGER NOT NULL DEFAULT 0 CHECK(is_main IN (0,1)),
  is_active INTEGER NOT NULL DEFAULT 1 CHECK(is_active IN (0,1)),
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_one_main_branch ON branches(is_main) WHERE is_main = 1;

-- Employee directory and attendance.
CREATE TABLE IF NOT EXISTS employees (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  employee_no TEXT NOT NULL UNIQUE,
  name_ar TEXT NOT NULL,
  national_id TEXT,
  phone TEXT,
  job_title TEXT,
  department TEXT,
  hire_date TEXT NOT NULL,
  base_salary_millieme INTEGER NOT NULL DEFAULT 0 CHECK(base_salary_millieme >= 0),
  branch_id INTEGER REFERENCES branches(id),
  status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active','suspended','terminated')),
  notes TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_employees_branch_status ON employees(branch_id,status);
CREATE TABLE IF NOT EXISTS attendance_records (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  employee_id INTEGER NOT NULL REFERENCES employees(id),
  work_date TEXT NOT NULL,
  check_in TEXT,
  check_out TEXT,
  status TEXT NOT NULL DEFAULT 'present' CHECK(status IN ('present','absent','leave','holiday')),
  notes TEXT,
  UNIQUE(employee_id,work_date)
);

-- Payroll runs and employee-level payslips. Posting to the general ledger is explicit.
CREATE TABLE IF NOT EXISTS payroll_runs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  run_no TEXT NOT NULL UNIQUE,
  period_start TEXT NOT NULL,
  period_end TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','approved','paid','cancelled')),
  total_net_millieme INTEGER NOT NULL DEFAULT 0 CHECK(total_net_millieme >= 0),
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  CHECK(period_start <= period_end)
);
CREATE TABLE IF NOT EXISTS payroll_slips (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  payroll_run_id INTEGER NOT NULL REFERENCES payroll_runs(id) ON DELETE CASCADE,
  employee_id INTEGER NOT NULL REFERENCES employees(id),
  basic_millieme INTEGER NOT NULL DEFAULT 0 CHECK(basic_millieme >= 0),
  allowances_millieme INTEGER NOT NULL DEFAULT 0 CHECK(allowances_millieme >= 0),
  deductions_millieme INTEGER NOT NULL DEFAULT 0 CHECK(deductions_millieme >= 0),
  net_millieme INTEGER NOT NULL CHECK(net_millieme >= 0),
  paid_at TEXT,
  UNIQUE(payroll_run_id,employee_id)
);

-- Fixed assets and depreciation schedule.
CREATE TABLE IF NOT EXISTS fixed_assets (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  asset_code TEXT NOT NULL UNIQUE,
  name_ar TEXT NOT NULL,
  category TEXT,
  purchase_date TEXT NOT NULL,
  purchase_cost_millieme INTEGER NOT NULL CHECK(purchase_cost_millieme >= 0),
  residual_value_millieme INTEGER NOT NULL DEFAULT 0 CHECK(residual_value_millieme >= 0),
  useful_life_months INTEGER NOT NULL CHECK(useful_life_months > 0),
  depreciation_method TEXT NOT NULL DEFAULT 'straight_line' CHECK(depreciation_method IN ('straight_line')),
  branch_id INTEGER REFERENCES branches(id),
  status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active','disposed')),
  notes TEXT,
  CHECK(residual_value_millieme <= purchase_cost_millieme)
);
CREATE TABLE IF NOT EXISTS asset_depreciations (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  asset_id INTEGER NOT NULL REFERENCES fixed_assets(id),
  period TEXT NOT NULL,
  amount_millieme INTEGER NOT NULL CHECK(amount_millieme >= 0),
  journal_entry_id INTEGER REFERENCES journal_entries(id),
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  UNIQUE(asset_id,period)
);

-- Tax codes and tax summaries. Tax rates are basis points (10000 = 100%).
CREATE TABLE IF NOT EXISTS tax_codes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  code TEXT NOT NULL UNIQUE,
  name_ar TEXT NOT NULL,
  rate_basis_points INTEGER NOT NULL CHECK(rate_basis_points BETWEEN 0 AND 100000),
  is_inclusive INTEGER NOT NULL DEFAULT 0 CHECK(is_inclusive IN (0,1)),
  is_active INTEGER NOT NULL DEFAULT 1 CHECK(is_active IN (0,1))
);
CREATE TABLE IF NOT EXISTS tax_periods (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  period_start TEXT NOT NULL,
  period_end TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'open' CHECK(status IN ('open','reviewed','filed')),
  output_tax_millieme INTEGER NOT NULL DEFAULT 0,
  input_tax_millieme INTEGER NOT NULL DEFAULT 0,
  UNIQUE(period_start,period_end), CHECK(period_start <= period_end)
);

-- Append-only audit trail. before/after are JSON snapshots, never executable content.
CREATE TABLE IF NOT EXISTS audit_logs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  occurred_at TEXT NOT NULL DEFAULT (datetime('now')),
  user_id INTEGER REFERENCES users(id),
  action TEXT NOT NULL,
  entity_type TEXT NOT NULL,
  entity_id TEXT,
  before_json TEXT CHECK(before_json IS NULL OR json_valid(before_json)),
  after_json TEXT CHECK(after_json IS NULL OR json_valid(after_json)),
  workstation TEXT
);
CREATE INDEX IF NOT EXISTS idx_audit_time ON audit_logs(occurred_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_entity ON audit_logs(entity_type,entity_id);
CREATE TRIGGER IF NOT EXISTS trg_audit_no_update BEFORE UPDATE ON audit_logs
BEGIN SELECT RAISE(ABORT,'audit records are append-only'); END;
CREATE TRIGGER IF NOT EXISTS trg_audit_no_delete BEFORE DELETE ON audit_logs
BEGIN SELECT RAISE(ABORT,'audit records are append-only'); END;

-- Local notification inbox; no cloud push dependency.
CREATE TABLE IF NOT EXISTS notifications (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  notification_type TEXT NOT NULL,
  title TEXT NOT NULL,
  body TEXT NOT NULL,
  entity_type TEXT,
  entity_id TEXT,
  severity TEXT NOT NULL DEFAULT 'info' CHECK(severity IN ('info','warning','critical')),
  is_read INTEGER NOT NULL DEFAULT 0 CHECK(is_read IN (0,1)),
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  read_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_notifications_unread ON notifications(is_read,created_at DESC);

-- Add branch reference to existing document tables only when absent (SQLite migration is static).
ALTER TABLE invoices ADD COLUMN branch_id INTEGER REFERENCES branches(id);
ALTER TABLE purchase_invoices ADD COLUMN branch_id INTEGER REFERENCES branches(id);
ALTER TABLE expenses ADD COLUMN branch_id INTEGER REFERENCES branches(id);
CREATE INDEX IF NOT EXISTS idx_invoices_branch ON invoices(branch_id);
CREATE INDEX IF NOT EXISTS idx_purchase_invoices_branch ON purchase_invoices(branch_id);
CREATE INDEX IF NOT EXISTS idx_expenses_branch ON expenses(branch_id);

INSERT OR IGNORE INTO branches(code,name_ar,is_main,is_active) VALUES('MAIN','الفرع الرئيسي',1,1);

-- A journal cannot be posted unless it has at least two balanced lines.
CREATE TRIGGER IF NOT EXISTS trg_journal_must_balance_before_post
BEFORE UPDATE OF status ON journal_entries
WHEN NEW.status = 'posted' AND OLD.status <> 'posted'
BEGIN
  SELECT CASE
    WHEN (SELECT COUNT(*) FROM journal_lines WHERE journal_entry_id = NEW.id) < 2
      THEN RAISE(ABORT,'journal entry requires at least two lines')
    WHEN (SELECT COALESCE(SUM(debit_millieme),0) FROM journal_lines WHERE journal_entry_id = NEW.id)
       <> (SELECT COALESCE(SUM(credit_millieme),0) FROM journal_lines WHERE journal_entry_id = NEW.id)
      THEN RAISE(ABORT,'journal entry is not balanced')
    WHEN NEW.period_id IS NOT NULL AND (SELECT status FROM fiscal_periods WHERE id=NEW.period_id) <> 'open'
      THEN RAISE(ABORT,'fiscal period is not open')
  END;
END;
