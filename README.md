# Wizan ERP — Offline SQLite foundation

The target Windows edition is a local desktop application with a local API and
one SQLite database file. The runtime must not require Docker, PostgreSQL,
cloud services, internet access, or remote assets.

## Current repository contents

- `app/database/sqlite/`: initial SQLite engine and verified backup/restore primitives.
- `desktop/`: Windows desktop host and installer foundation.
- `web/`: React UI source.
- `migrations/`: existing migration history requiring dialect conversion.
- `tests/`: unit, integration, security and accounting tests.
- `scripts/check_sqlite_compat.py`: scanner for PostgreSQL-specific constructs.

## Important migration boundary

The source archive currently uses PostgreSQL + asyncpg and PostgreSQL row-level
security. The SQLite adapter is a foundation, not a completed migration.
Alembic revisions, JSONB columns, RLS dependencies, tenant scoping, startup
lifecycle, desktop packaging and integration tests must all be converted before
the app can be called fully offline.

See:
- `docs/ARCHITECTURE_OFFLINE_SQLITE_AR.md`
- `docs/REPOSITORY_REVIEW_AR.md`
- `docs/IMPLEMENTATION_CHECKLIST_AR.md`
- `docs/PROJECT_STRUCTURE_AR.md`
- `docs/decisions/0001-local-sqlite-runtime.md`
