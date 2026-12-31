"""Local SQLite engine configuration for Wizan ERP.

SQLite is a per-installation local file. PostgreSQL RLS and database roles are
not available here; tenant isolation is enforced by the application layer.
"""
from __future__ import annotations

from pathlib import Path
from typing import Any

from sqlalchemy import event
from sqlalchemy.ext.asyncio import AsyncEngine, AsyncSession, async_sessionmaker, create_async_engine


def build_sqlite_url(database_path: str | Path) -> str:
    """Return an absolute SQLAlchemy aiosqlite URL for a local database file."""
    path = Path(database_path).expanduser().resolve()
    path.parent.mkdir(parents=True, exist_ok=True)
    return f"sqlite+aiosqlite:///{path.as_posix()}"


def create_local_engine(
    database_path: str | Path,
    *,
    busy_timeout_ms: int = 30_000,
    echo: bool = False,
) -> AsyncEngine:
    """Create an async SQLite engine with WAL and safe per-connection pragmas."""
    if busy_timeout_ms < 1:
        raise ValueError("busy_timeout_ms must be positive")

    engine = create_async_engine(
        build_sqlite_url(database_path),
        echo=echo,
        connect_args={"timeout": busy_timeout_ms / 1000},
    )

    @event.listens_for(engine.sync_engine, "connect")
    def _configure_sqlite(dbapi_connection: Any, _connection_record: Any) -> None:
        cursor = dbapi_connection.cursor()
        try:
            cursor.execute("PRAGMA journal_mode=WAL")
            cursor.execute("PRAGMA foreign_keys=ON")
            cursor.execute(f"PRAGMA busy_timeout={int(busy_timeout_ms)}")
            cursor.execute("PRAGMA synchronous=FULL")
        finally:
            cursor.close()

    @event.listens_for(engine.sync_engine, "checkout")
    def _ensure_foreign_keys(dbapi_connection: Any, _connection_record: Any, _proxy: Any) -> None:
        cursor = dbapi_connection.cursor()
        try:
            cursor.execute("PRAGMA foreign_keys=ON")
        finally:
            cursor.close()

    return engine


def create_session_factory(engine: AsyncEngine) -> async_sessionmaker[AsyncSession]:
    """Create sessions that leave transaction ownership to the UnitOfWork."""
    return async_sessionmaker(engine, expire_on_commit=False, autoflush=False)
