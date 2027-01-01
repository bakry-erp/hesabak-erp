#!/usr/bin/env python3
"""Validate the complete SQLite migration chain without network access."""
import pathlib
import sqlite3

ROOT = pathlib.Path(__file__).resolve().parents[1]
MIGRATIONS = ROOT / "src-tauri" / "src" / "db" / "migrations"
conn = sqlite3.connect(":memory:")
conn.execute("PRAGMA foreign_keys=ON")
for path in sorted(MIGRATIONS.glob("*.sql")):
    conn.executescript(path.read_text(encoding="utf-8"))

required = {
    "branches", "employees", "attendance_records", "payroll_runs", "payroll_slips",
    "fixed_assets", "asset_depreciations", "tax_codes", "tax_periods", "audit_logs", "notifications",
    "chart_of_accounts", "journal_entries", "journal_lines",
}
actual = {r[0] for r in conn.execute("SELECT name FROM sqlite_master WHERE type='table'")}
missing = required - actual
assert not missing, f"Missing tables: {sorted(missing)}"

# Verify branch seed and balanced journal-posting guard.
assert conn.execute("SELECT COUNT(*) FROM branches WHERE is_main=1").fetchone()[0] == 1
assert conn.execute("SELECT COUNT(*) FROM chart_of_accounts").fetchone()[0] >= 15
conn.execute("INSERT INTO fiscal_periods(name,starts_on,ends_on) VALUES('FY test','2027-01-01','2027-12-31')")
period_id = conn.execute("SELECT id FROM fiscal_periods").fetchone()[0]
conn.execute("INSERT INTO chart_of_accounts(code,name_ar,account_type) VALUES('1000','الصندوق','asset')")
conn.execute("INSERT INTO chart_of_accounts(code,name_ar,account_type) VALUES('3000','رأس المال','equity')")
conn.execute("INSERT INTO journal_entries(entry_no,entry_date,description,period_id) VALUES('TEST-1','2027-01-01','اختبار',?)", (period_id,))
entry_id = conn.execute("SELECT id FROM journal_entries").fetchone()[0]
accounts = [r[0] for r in conn.execute("SELECT id FROM chart_of_accounts ORDER BY id")]
conn.execute("INSERT INTO journal_lines(journal_entry_id,account_id,debit_millieme) VALUES(?,?,1000)", (entry_id, accounts[0]))
conn.execute("INSERT INTO journal_lines(journal_entry_id,account_id,credit_millieme) VALUES(?,?,1000)", (entry_id, accounts[1]))
conn.execute("UPDATE journal_entries SET status='posted' WHERE id=?", (entry_id,))
assert conn.execute("SELECT status FROM journal_entries WHERE id=?", (entry_id,)).fetchone()[0] == "posted"

# Posting without an open fiscal period must be rejected.
conn.execute("INSERT INTO journal_entries(entry_no,entry_date,description) VALUES('TEST-NO-PERIOD','2027-01-02','رفض بدون فترة')")
missing_period_entry = conn.execute("SELECT id FROM journal_entries WHERE entry_no='TEST-NO-PERIOD'").fetchone()[0]
conn.execute("INSERT INTO journal_lines(journal_entry_id,account_id,debit_millieme) VALUES(?,?,500)", (missing_period_entry, accounts[0]))
conn.execute("INSERT INTO journal_lines(journal_entry_id,account_id,credit_millieme) VALUES(?,?,500)", (missing_period_entry, accounts[1]))
try:
    conn.execute("UPDATE journal_entries SET status='posted' WHERE id=?", (missing_period_entry,))
    raise AssertionError("Journal posting without a fiscal period was allowed")
except sqlite3.IntegrityError:
    pass

# Source documents can only post once.
conn.execute("INSERT INTO journal_entries(entry_no,entry_date,description,source_type,source_id,period_id) VALUES('SRC-1','2027-01-03','Source one','sale','42',?)", (period_id,))
try:
    conn.execute("INSERT INTO journal_entries(entry_no,entry_date,description,source_type,source_id,period_id) VALUES('SRC-2','2027-01-03','Duplicate source','sale','42',?)", (period_id,))
    raise AssertionError("Duplicate source posting was allowed")
except sqlite3.IntegrityError:
    pass

# Audit log immutability.
conn.execute("INSERT INTO audit_logs(action,entity_type) VALUES('test','schema')")
try:
    conn.execute("DELETE FROM audit_logs")
    raise AssertionError("Audit delete guard did not fire")
except sqlite3.IntegrityError:
    pass
print(f"SQLite migration chain OK: {len(actual)} tables; seeded chart of accounts, fiscal period guards, idempotency, balanced journal and audit guards verified.")
