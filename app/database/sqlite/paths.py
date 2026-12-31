"""Resolve stable, user-writable paths for Wizan's local SQLite data."""
from __future__ import annotations
import os
from pathlib import Path

APP_DIRECTORY_NAME = "WizanERP"

def data_directory(app_name: str = APP_DIRECTORY_NAME) -> Path:
    """Return the per-user application data directory without creating it."""
    override = os.environ.get("WIZAN_DATA_DIR")
    if override:
        return Path(override).expanduser().resolve()
    if os.name == "nt":
        root = os.environ.get("LOCALAPPDATA") or os.environ.get("APPDATA")
        if root:
            return (Path(root) / app_name).resolve()
    xdg_root = os.environ.get("XDG_DATA_HOME")
    if xdg_root:
        return (Path(xdg_root) / app_name.lower()).expanduser().resolve()
    return (Path.home() / ".local" / "share" / app_name.lower()).resolve()

def database_file(app_name: str = APP_DIRECTORY_NAME) -> Path:
    """Return the canonical local database path."""
    return data_directory(app_name) / "data" / "wizan.sqlite3"

def ensure_data_directories(app_name: str = APP_DIRECTORY_NAME) -> tuple[Path, Path]:
    """Create data and backup directories and return (data_dir, backup_dir)."""
    root = data_directory(app_name)
    data_dir, backup_dir = root / "data", root / "backups"
    data_dir.mkdir(parents=True, exist_ok=True)
    backup_dir.mkdir(parents=True, exist_ok=True)
    return data_dir, backup_dir
