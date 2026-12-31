from __future__ import annotations
import os
import sqlite3
import pytest
from app.database.sqlite.maintenance import checkpoint_wal, prune_backups

def test_checkpoint_wal_returns_sqlite_status(tmp_path):
    path = tmp_path / "db.sqlite3"
    with sqlite3.connect(path) as connection:
        connection.execute("PRAGMA journal_mode=WAL")
        connection.execute("CREATE TABLE sample (value INTEGER)")
        connection.execute("INSERT INTO sample VALUES (1)")
    result = checkpoint_wal(path)
    assert len(result) == 3
    assert result[0] == 0

def test_prune_backups_keeps_newest_matching_files(tmp_path):
    paths = []
    for index in range(5):
        path = tmp_path / f"wizan_{index}.db"
        path.write_bytes(str(index).encode())
        paths.append(path)
    for index, path in enumerate(paths):
        os.utime(path, ns=(index + 1, index + 1))
    removed = prune_backups(tmp_path, keep=2)
    assert len(removed) == 3
    assert (tmp_path / "wizan_4.db").exists()
    assert (tmp_path / "wizan_3.db").exists()

def test_prune_backups_rejects_zero_retention(tmp_path):
    with pytest.raises(ValueError):
        prune_backups(tmp_path, keep=0)
