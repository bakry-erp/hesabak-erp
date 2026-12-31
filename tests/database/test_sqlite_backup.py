from __future__ import annotations

import sqlite3

import pytest

from app.database.sqlite.backup import (
    SQLiteIntegrityError,
    create_backup,
    restore_backup,
    verify_database,
)


def _database(path, value: str) -> None:
    with sqlite3.connect(path) as connection:
        connection.execute("PRAGMA foreign_keys=ON")
        connection.execute("CREATE TABLE IF NOT EXISTS parent (id INTEGER PRIMARY KEY, name TEXT)")
        connection.execute(
            "CREATE TABLE IF NOT EXISTS child "
            "(id INTEGER PRIMARY KEY, parent_id INTEGER NOT NULL REFERENCES parent(id))"
        )
        connection.execute("DELETE FROM child")
        connection.execute("DELETE FROM parent")
        connection.execute("INSERT INTO parent(id, name) VALUES (1, ?)", (value,))
        connection.execute("INSERT INTO child(id, parent_id) VALUES (1, 1)")


def _value(path) -> str:
    with sqlite3.connect(path) as connection:
        return connection.execute("SELECT name FROM parent WHERE id=1").fetchone()[0]


def test_backup_is_consistent_and_restorable(tmp_path):
    active = tmp_path / "wizan.sqlite3"
    backup = tmp_path / "backups" / "wizan.bak"
    _database(active, "before")
    create_backup(active, backup)

    _database(active, "after")
    emergency = restore_backup(active, backup)

    assert emergency == active.with_name("wizan.sqlite3.emergency")
    assert emergency.is_file()
    assert _value(active) == "before"
    assert _value(emergency) == "after"
    verify_database(active)


def test_restore_rejects_corrupt_candidate_without_touching_active(tmp_path):
    active = tmp_path / "wizan.sqlite3"
    corrupt = tmp_path / "corrupt.sqlite3"
    _database(active, "safe")
    corrupt.write_bytes(b"not a sqlite database")

    with pytest.raises(sqlite3.DatabaseError):
        restore_backup(active, corrupt)

    assert _value(active) == "safe"


def test_backup_rejects_same_source_and_destination(tmp_path):
    active = tmp_path / "wizan.sqlite3"
    _database(active, "safe")
    with pytest.raises(ValueError):
        create_backup(active, active)


def test_integrity_check_detects_missing_file(tmp_path):
    with pytest.raises(FileNotFoundError):
        verify_database(tmp_path / "missing.sqlite3")
