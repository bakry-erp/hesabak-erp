# ADR 0001 — Local SQLite runtime

**Status:** Accepted for the Windows desktop edition

## Decision

Use one local SQLite database per installation. SQLAlchemy remains the persistence abstraction, with the async SQLite driver. The Windows host owns the API lifecycle and the database path. No database server or Docker daemon is required at runtime.

## Adaptations

- PostgreSQL row-level security is replaced by mandatory company-scoped service/repository queries and authorization checks.
- PostgreSQL roles and transaction-local settings are removed from the SQLite request path.
- PostgreSQL JSONB columns become SQLAlchemy JSON columns with JSON serialization tests.
- Partial unique indexes must declare both `sqlite_where` and any retained PostgreSQL predicate while the migration compatibility window exists.
- All Alembic revisions must be reviewed for dialect-specific DDL before SQLite migration is enabled.
- Database writes remain short and transactional because SQLite serializes writers.

## Acceptance conditions

This decision is not considered implemented until all migrations run on a fresh SQLite database, company isolation tests pass, financial invariants pass, and the packaged Windows application runs with network access blocked.
