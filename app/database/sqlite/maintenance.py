"""SQLite WAL maintenance and bounded backup retention helpers."""
from __future__ import annotations
import sqlite3
from pathlib import Path

def checkpoint_wal(database_path: str | Path, *, truncate: bool = False) -> tuple[int, int, int]:
    """Checkpoint the WAL and return SQLite's (busy, log, checkpointed) tuple."""
    path = Path(database_path).expanduser().resolve()
    if not path.is_file():
        raise FileNotFoundError(path)
    mode = "TRUNCATE" if truncate else "PASSIVE"
    with sqlite3.connect(path, timeout=10) as connection:
        row = connection.execute(f"PRAGMA wal_checkpoint({mode})").fetchone()
    if row is None or len(row) != 3:
        raise RuntimeError("SQLite returned an unexpected WAL checkpoint result.")
    result = tuple(int(value) for value in row)
    if result[0] != 0:
        raise RuntimeError(f"SQLite WAL checkpoint is busy: {result!r}")
    return result

def prune_backups(
    backup_directory: str | Path, *, prefix: str = "wizan_", keep: int = 7,
) -> tuple[Path, ...]:
    """Delete only matching .db backups, retaining the newest files."""
    if keep < 1:
        raise ValueError("keep must be at least 1")
    directory = Path(backup_directory).expanduser().resolve()
    if not directory.exists():
        return ()
    if not directory.is_dir():
        raise NotADirectoryError(directory)
    candidates = [
        path for path in directory.iterdir()
        if path.is_file() and path.suffix.lower() == ".db" and path.name.startswith(prefix)
    ]
    candidates.sort(key=lambda item: (item.stat().st_mtime_ns, item.name), reverse=True)
    removed: list[Path] = []
    for stale in candidates[keep:]:
        stale.unlink()
        removed.append(stale)
    return tuple(removed)
