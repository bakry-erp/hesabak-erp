# Local SQLite data safety

This increment extends the SQLite foundation with operational guardrails adapted
to the existing Python/FastAPI/SQLAlchemy stack. It follows two useful design
patterns observed in the reference ERP projects: user-data storage outside the
installation folder, and preserving a failed database instead of silently
replacing it.

## Added modules

- `paths.py`: stable per-user data and backup locations. On Windows it prefers
  LOCALAPPDATA, and WIZAN_DATA_DIR provides a deterministic override for tests.
- `recovery.py`: read-only integrity and foreign-key checks; explicit,
  non-destructive preservation of the database and SQLite sidecars.
- `maintenance.py`: WAL checkpointing and bounded retention for Wizan backup
  files.
- `tests/database/`: focused tests for recovery and maintenance behavior.

## Safety rules

1. Never silently delete or recreate a database that fails to open.
2. Close all SQLite connections before moving database files or restoring a backup.
3. Preserve the main database and WAL/SHM/journal sidecars together.
4. Never overwrite an existing recovery file.
5. Only prune files matching the configured Wizan backup prefix and .db suffix.
6. Do not call this foundation fully integrated until startup, backup scheduling,
   restore UX, and accounting workflows invoke these helpers and pass integration
   tests.

The helpers are intentionally independent of the HTTP API and can be wired into
the existing application lifecycle without importing desktop UI code.
