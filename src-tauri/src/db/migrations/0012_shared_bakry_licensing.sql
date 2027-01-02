-- Shared Bakry signed offline license schema for Hesabak ERP.
CREATE TABLE IF NOT EXISTS local_licenses (
  license_id TEXT PRIMARY KEY NOT NULL,
  token TEXT NOT NULL,
  token_fingerprint TEXT NOT NULL UNIQUE,
  installation_id TEXT NOT NULL,
  device_fingerprint TEXT NOT NULL,
  customer_name TEXT NOT NULL DEFAULT '',
  plan TEXT NOT NULL,
  plan_label TEXT NOT NULL,
  issued_at TEXT NOT NULL,
  expires_at TEXT,
  activated_at TEXT NOT NULL DEFAULT (datetime('now')),
  issuer_key_id TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','replaced','revoked'))
);
CREATE INDEX IF NOT EXISTS idx_local_licenses_status ON local_licenses(status, activated_at DESC);
CREATE INDEX IF NOT EXISTS idx_local_licenses_installation ON local_licenses(installation_id);

CREATE TABLE IF NOT EXISTS local_license_history (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  license_id TEXT NOT NULL,
  token_fingerprint TEXT NOT NULL,
  installation_id TEXT NOT NULL,
  customer_name TEXT NOT NULL DEFAULT '',
  plan TEXT NOT NULL,
  issued_at TEXT NOT NULL,
  expires_at TEXT,
  activated_at TEXT NOT NULL,
  event TEXT NOT NULL CHECK (event IN ('activated','replaced','revoked')),
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_local_license_history_installation ON local_license_history(installation_id, created_at DESC);

CREATE TABLE IF NOT EXISTS local_license_runtime_state (
  id INTEGER PRIMARY KEY CHECK (id=1),
  installation_id TEXT NOT NULL,
  last_seen_utc TEXT NOT NULL,
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
