"""SQLite persistence primitives for the local Wizan desktop runtime."""

from .backup import SQLiteIntegrityError, create_backup, restore_backup, verify_database
from .engine import build_sqlite_url, create_local_engine, create_session_factory
from .tenant_scope import TenantScopeError, bind_tenant

__all__ = [
    "SQLiteIntegrityError",
    "TenantScopeError",
    "bind_tenant",
    "build_sqlite_url",
    "create_backup",
    "create_local_engine",
    "create_session_factory",
    "restore_backup",
    "verify_database",
]
