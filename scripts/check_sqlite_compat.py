#!/usr/bin/env python3
"""Report PostgreSQL-specific constructs that need review before SQLite migration.

This is a review aid, not an automatic converter. It intentionally reports
locations for human migration rather than rewriting SQL or weakening controls.
"""
from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

PATTERNS: tuple[tuple[str, re.Pattern[str]], ...] = (
    ("asyncpg dependency/driver", re.compile(r"asyncpg|postgresql\+")),
    ("PostgreSQL RLS", re.compile(r"ROW LEVEL SECURITY|CREATE POLICY|DROP POLICY", re.I)),
    ("PostgreSQL session role/config", re.compile(r"SET LOCAL ROLE|set_config\s*\(", re.I)),
    ("PostgreSQL JSONB", re.compile(r"\bJSONB\b")),
    ("PostgreSQL partial-index option", re.compile(r"postgresql_where\s*=")),
    ("PostgreSQL schema-qualified DDL", re.compile(r"ALTER TABLE\s+public\.", re.I)),
    ("PostgreSQL cast/operator", re.compile(r"::[a-z_][a-z0-9_]*(?:\[\])?|\bILIKE\b", re.I)),
    ("PostgreSQL backup tools", re.compile(r"pg_dump|pg_restore", re.I)),
)

SKIP_DIRS = {".git", ".venv", "node_modules", "dist", "build", "__pycache__"}


def scan(root: Path) -> list[dict[str, object]]:
    findings: list[dict[str, object]] = []
    for path in root.rglob("*"):
        if not path.is_file() or any(part in SKIP_DIRS for part in path.parts):
            continue
        if path.suffix.lower() not in {".py", ".sql", ".toml", ".ini", ".yml", ".yaml", ".ps1"}:
            continue
        try:
            lines = path.read_text(encoding="utf-8").splitlines()
        except (UnicodeDecodeError, OSError):
            continue
        for number, line in enumerate(lines, 1):
            for label, pattern in PATTERNS:
                if pattern.search(line):
                    findings.append({
                        "file": path.relative_to(root).as_posix(),
                        "line": number,
                        "category": label,
                        "text": line.strip()[:240],
                    })
    return findings


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("root", nargs="?", type=Path, default=Path("."))
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    findings = scan(args.root.resolve())
    if args.json:
        print(json.dumps(findings, ensure_ascii=False, indent=2))
    else:
        for item in findings:
            print(f"{item['file']}:{item['line']}: {item['category']}: {item['text']}")
        print(f"\nTotal findings: {len(findings)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
