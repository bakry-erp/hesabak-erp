"""Verified SQLite backup and restore helpers.

Use SQLite's backup API rather than copying a live database file: WAL contents
are included in a consistent snapshot. Restore validates a temporary candidate,
preserves an emergency copy, removes stale sidecars, then replaces the database.
"""
from __future__ import annotations

import os
import sqlite3
import tempfile
from pathlib import Path


class SQLiteIntegrityError(RuntimeError):
    """Raised when a backup or restore candidate fails integrity checks."""


def _integrity_check(connection: sqlite3.Connection) -> None:
    result = connection.execute("PRAGMA integrity_check").fetchone()
    if not result or result[0] != "ok":
        raise SQLiteIntegrityError(f"SQLite integrity_check failed: {result!r}")
    violations = connection.execute("PRAGMA foreign_key_check").fetchmany(20)
    if violations:
        raise SQLiteIntegrityError(f"SQLite foreign_key_check failed: {violations!r}")


def _snapshot(source: Path, destination: Path) -> None:
    destination.parent.mkdir(parents=True, exist_ok=True)
    with sqlite3.connect(f"file:{source.as_posix()}?mode=ro", uri=True) as src:
        with sqlite3.connect(destination) as dst:
            src.backup(dst)
            _integrity_check(dst)


def verify_database(database_path: str | Path) -> None:
    """Raise SQLiteIntegrityError unless the database is structurally sound."""
    path = Path(database_path)
    if not path.is_file():
        raise FileNotFoundError(path)
    with sqlite3.connect(f"file:{path.resolve().as_posix()}?mode=ro", uri=True) as connection:
        _integrity_check(connection)


def create_backup(database_path: str | Path, backup_path: str | Path) -> Path:
    """Create a consistent, verified backup and atomically publish it."""
    source = Path(database_path).resolve()
    target = Path(backup_path).resolve()
    if source == target:
        raise ValueError("backup path must differ from the active database")
    if not source.is_file():
        raise FileNotFoundError(source)

    target.parent.mkdir(parents=True, exist_ok=True)
    fd, temporary_name = tempfile.mkstemp(
        prefix=f".{target.name}.", suffix=".tmp", dir=target.parent
    )
    os.close(fd)
    temporary = Path(temporary_name)
    try:
        _snapshot(source, temporary)
        os.replace(temporary, target)
        return target
    finally:
        temporary.unlink(missing_ok=True)


def restore_backup(
    database_path: str | Path,
    backup_path: str | Path,
    *,
    emergency_backup_path: str | Path | None = None,
) -> Path | None:
    """Restore a verified backup; return the emergency copy when one was made.

    All application connections to the active database must be closed before
    calling this function. The candidate is verified before the active file is
    replaced. The emergency snapshot is retained if replacement fails.
    """
    target = Path(database_path).resolve()
    source = Path(backup_path).resolve()
    if target == source:
        raise ValueError("backup path must differ from the active database")
    if not source.is_file():
        raise FileNotFoundError(source)

    target.parent.mkdir(parents=True, exist_ok=True)
    fd, candidate_name = tempfile.mkstemp(
        prefix=f".{target.name}.restore.", suffix=".tmp", dir=target.parent
    )
    os.close(fd)
    candidate = Path(candidate_name)
    emergency: Path | None = None
    try:
        _snapshot(source, candidate)

        if target.exists():
            emergency = (
                Path(emergency_backup_path).resolve()
                if emergency_backup_path is not None
                else target.with_name(f"{target.name}.emergency")
            )
            if emergency in {target, source, candidate}:
                raise ValueError("emergency backup path must be a separate file")
            create_backup(target, emergency)

        # Connections must be closed by the caller. Remove stale WAL/SHM files
        # from the old database so they cannot be replayed over the restored DB.
        os.replace(candidate, target)
        for suffix in ("-wal", "-shm"):
            Path(f"{target}{suffix}").unlink(missing_ok=True)
        verify_database(target)
        return emergency
    finally:
        candidate.unlink(missing_ok=True)
