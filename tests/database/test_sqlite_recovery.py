from __future__ import annotations
import sqlite3
from pathlib import Path
import pytest
from app.database.sqlite.recovery import DatabaseRecoveryError, inspect_database, preserve_failed_database

def test_inspect_database_accepts_valid_sqlite_file(tmp_path):
    path = tmp_path / "valid.sqlite3"
    with sqlite3.connect(path) as connection:
        connection.execute("CREATE TABLE sample (id INTEGER PRIMARY KEY)")
        connection.execute("INSERT INTO sample DEFAULT VALUES")
    report = inspect_database(path)
    assert report.ok is True
    assert report.details == ("ok",)

def test_inspect_database_reports_missing_file(tmp_path):
    report = inspect_database(tmp_path / "missing.sqlite3")
    assert report.ok is False
    assert "does not exist" in report.details[0]

def test_preserve_failed_database_moves_database_and_sidecars(tmp_path):
    path = tmp_path / "wizan.sqlite3"
    path.write_bytes(b"damaged database")
    Path(f"{path}-wal").write_bytes(b"wal-data")
    Path(f"{path}-shm").write_bytes(b"shm-data")
    report = preserve_failed_database(path, timestamp="test-stamp")
    assert not path.exists()
    assert len(report.preserved_files) == 3
    assert {item.read_bytes() for item in report.preserved_files} == {
        b"damaged database", b"wal-data", b"shm-data"
    }

def test_preserve_failed_database_refuses_to_overwrite_recovery_file(tmp_path):
    path = tmp_path / "wizan.sqlite3"
    path.write_bytes(b"damaged")
    recovery = tmp_path / "recovery"
    recovery.mkdir()
    (recovery / "wizan.sqlite3.test-stamp").write_bytes(b"previous recovery")
    with pytest.raises(DatabaseRecoveryError):
        preserve_failed_database(path, recovery_directory=recovery, timestamp="test-stamp")
    assert path.exists()
