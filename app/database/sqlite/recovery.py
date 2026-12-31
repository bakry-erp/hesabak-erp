"""Non-destructive SQLite startup checks and damaged-file preservation."""
from __future__ import annotations
import os
import sqlite3
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

class DatabaseRecoveryError(RuntimeError):
    """Raised when a database cannot be verified or safely preserved."""

@dataclass(frozen=True)
class IntegrityReport:
    database_path: Path
    ok: bool
    details: tuple[str, ...]

@dataclass(frozen=True)
class PreservationReport:
    original_path: Path
    preserved_files: tuple[Path, ...]
    failed_files: tuple[tuple[Path, str], ...]

def inspect_database(path: str | Path) -> IntegrityReport:
    """Run SQLite integrity and foreign-key checks in read-only mode."""
    database = Path(path).expanduser().resolve()
    if not database.is_file():
        return IntegrityReport(database, False, ("database file does not exist",))
    try:
        with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True, timeout=5) as connection:
            integrity_rows = connection.execute("PRAGMA integrity_check").fetchall()
            integrity = tuple(str(row[0]) for row in integrity_rows)
            fk_rows = connection.execute("PRAGMA foreign_key_check").fetchmany(50)
            foreign_keys = tuple(
                f"foreign key violation: table={row[0]} rowid={row[1]} parent={row[2]} fk={row[3]}"
                for row in fk_rows
            )
    except sqlite3.Error as exc:
        return IntegrityReport(database, False, (f"SQLite open/check failed: {exc}",))
    details = integrity + foreign_keys
    return IntegrityReport(database, integrity == ("ok",) and not foreign_keys, details)

def preserve_failed_database(
    path: str | Path, *, recovery_directory: str | Path | None = None,
    timestamp: str | None = None,
) -> PreservationReport:
    """Move database and sidecars aside; never delete or overwrite existing recovery data.

    Close every database connection before calling. The caller must not create a
    replacement database unless all existing files were safely preserved.
    """
    database = Path(path).expanduser().resolve()
    recovery_root = (
        Path(recovery_directory).expanduser().resolve()
        if recovery_directory is not None else database.parent / "recovery"
    )
    recovery_root.mkdir(parents=True, exist_ok=True)
    stamp = timestamp or datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    candidates = (database, Path(f"{database}-wal"), Path(f"{database}-shm"), Path(f"{database}-journal"))
    preserved: list[Path] = []
    failures: list[tuple[Path, str]] = []
    for source in candidates:
        if not source.exists():
            continue
        suffix = source.name[len(database.name):]
        destination = recovery_root / f"{database.name}.{stamp}{suffix}"
        if destination.exists():
            failures.append((source, f"recovery destination already exists: {destination}"))
            continue
        try:
            os.replace(source, destination)
            preserved.append(destination)
        except OSError as exc:
            failures.append((source, str(exc)))
    if failures:
        raise DatabaseRecoveryError(
            "Some database files could not be preserved: "
            + "; ".join(f"{source}: {reason}" for source, reason in failures)
        )
    if database.exists():
        raise DatabaseRecoveryError("The original database still exists after preservation.")
    return PreservationReport(database, tuple(preserved), tuple(failures))
