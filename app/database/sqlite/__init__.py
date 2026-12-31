"""SQLite persistence primitives for the local Wizan desktop runtime."""

from .backup import SQLiteIntegrityError, create_backup, restore_backup, verify_database
from .engine import build_sqlite_url, create_local_engine, create_session_factory
from .maintenance import checkpoint_wal, prune_backups
from .paths import data_directory, database_file, ensure_data_directories
from .recovery import (
    DatabaseRecoveryError,
    IntegrityReport,
    PreservationReport,
    inspect_database,
    preserve_failed_database,
)
from .tenant_scope import TenantScopeError, bind_tenant, install_tenant_scope

__all__ = [
    "DatabaseRecoveryError",
    "IntegrityReport",
    "PreservationReport",
    "SQLiteIntegrityError",
    "TenantScopeError",
    "bind_tenant",
    "build_sqlite_url",
    "checkpoint_wal",
    "create_backup",
    "create_local_engine",
    "create_session_factory",
    "data_directory",
    "database_file",
    "ensure_data_directories",
    "inspect_database",
    "install_tenant_scope",
    "preserve_failed_database",
    "prune_backups",
    "restore_backup",
    "verify_database",
]
