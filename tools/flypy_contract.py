from __future__ import annotations

import json
import re
from dataclasses import dataclass, field
from pathlib import Path


FIXED_SUFFIX = "#固"
DELETED_SUFFIX = "#删"
UNRANKED_ORDER = 2_147_483_647


@dataclass
class Entry:
    word: str
    code: str
    fixed: bool = False
    deleted: bool = False
    source_line: int = 0
    order: int = 0


@dataclass
class FlypyTable:
    alias: str
    category: str
    relative_path: str
    order: int = 0
    entries: list[Entry] = field(default_factory=list)


@dataclass
class Project:
    version: int = 1
    tables: list[FlypyTable] = field(default_factory=list)


def split_code(raw_code: str) -> tuple[str, bool, bool]:
    fixed = FIXED_SUFFIX in raw_code
    deleted = DELETED_SUFFIX in raw_code
    code = raw_code.replace(FIXED_SUFFIX, "").replace(DELETED_SUFFIX, "").strip()
    return code, fixed, deleted


def entry_code(entry: Entry) -> str:
    code = entry.code
    if entry.deleted:
        code += DELETED_SUFFIX
    if entry.fixed:
        code += FIXED_SUFFIX
    return code


def parse_table_text(text: str, relative_path: str = "") -> FlypyTable:
    text = text.removeprefix("\ufeff")
    lines = text.splitlines()
    if len(lines) < 2:
        raise ValueError(f"码表缺少两行 config 头：{relative_path}")

    category_match = re.match(r"^---config@码表分类=(.*)$", lines[0])
    alias_match = re.match(r"^---config@码表别名=(.*)$", lines[1])
    if not category_match or not alias_match:
        raise ValueError(f"码表 config 头格式不正确：{relative_path}")

    table = FlypyTable(
        alias=alias_match.group(1),
        category=category_match.group(1),
        relative_path=relative_path,
    )
    for line_no, line in enumerate(lines[2:], start=3):
        if not line.strip() or line.startswith("//") or "\t" not in line:
            continue
        word, raw_code = line.split("\t", 1)
        code, fixed, deleted = split_code(raw_code)
        if not code:
            continue
        table.entries.append(
            Entry(
                word=word,
                code=code,
                fixed=fixed,
                deleted=deleted,
                source_line=line_no,
                order=len(table.entries) + 1,
            )
        )
    return table


def parse_table_file(path: Path, root: Path) -> FlypyTable:
    relative_path = path.relative_to(root).as_posix()
    return parse_table_text(path.read_text(encoding="utf-8-sig"), relative_path)


def _load_table_order(root: Path) -> dict[str, int]:
    state_path = root / ".flypy-manager.json"
    if not state_path.exists():
        return {}
    data = json.loads(state_path.read_text(encoding="utf-8-sig"))
    return {name: index for index, name in enumerate(data.get("tableOrder", []), start=1)}


def import_directory(root: Path) -> Project:
    project = Project()
    rank = _load_table_order(root)
    for path in sorted(root.rglob("*.txt")):
        if ".flypy-backups" in path.parts:
            continue
        table = parse_table_file(path, root)
        table.order = rank.get(table.relative_path, UNRANKED_ORDER)
        project.tables.append(table)
    project.tables.sort(key=lambda table: (table.order, table.relative_path))
    for index, table in enumerate(project.tables, start=1):
        table.order = index
    return project


def serialize_table(table: FlypyTable) -> str:
    lines = [
        f"---config@码表分类={table.category}",
        f"---config@码表别名={table.alias}",
    ]
    lines.extend(f"{entry.word}\t{entry_code(entry)}" for entry in table.entries)
    return "\r\n".join(lines) + "\r\n"


def export_tables(project: Project, output_dir: Path) -> list[Path]:
    output_dir.mkdir(parents=True, exist_ok=True)
    paths: list[Path] = []
    for table in project.tables:
        safe_name = re.sub(r'[<>:"/\\|?*]', "_", table.alias).strip() or "码表"
        path = output_dir / f"{safe_name}.txt"
        path.write_text(serialize_table(table), encoding="utf-8-sig")
        paths.append(path)
    return paths


def _table_priority(table: FlypyTable) -> int:
    alias = table.alias
    if alias == "用户" or "用户" in alias:
        return 0
    if "首选字词" in alias:
        return 10
    if "次选字词" in alias:
        return 30
    if "二重简码" in alias:
        return 40
    return 100


def _export_records(project: Project) -> list[tuple[FlypyTable, Entry, int, int]]:
    records: list[tuple[FlypyTable, Entry, int, int]] = []
    for table_index, table in enumerate(project.tables, start=1):
        priority = _table_priority(table)
        for entry_index, entry in enumerate(table.entries, start=1):
            if entry.deleted:
                continue
            records.append((table, entry, priority, table_index * 1_000_000 + entry_index))
    records.sort(key=lambda item: (item[2], item[3]))
    return records


def to_wubi_text(project: Project) -> str:
    records = _export_records(project)
    exact_codes = {entry.code for _, entry, _, _ in records}
    prefix_groups: dict[str, list[tuple[FlypyTable, Entry, int, int]]] = {}
    for record in records:
        entry = record[1]
        if len(entry.code) == 4:
            prefix_groups.setdefault(entry.code[:3], []).append(record)

    rows: list[str] = []
    emitted_anchor: set[str] = set()
    seen: set[tuple[str, str]] = set()
    for record in records:
        _, entry, priority, seq = record
        code = entry.code
        if len(code) == 4:
            prefix = code[:3]
            group = prefix_groups[prefix]
            if (
                len(group) > 1
                and prefix not in exact_codes
                and prefix not in emitted_anchor
                and group[0][3] == seq
                and priority <= 10
            ):
                rows.append(f"{prefix}\t{entry.word}")
                emitted_anchor.add(prefix)

        key = (code, entry.word)
        if key in seen:
            continue
        seen.add(key)

        weight = None
        if len(code) == 4:
            prefix = code[:3]
            group = prefix_groups[prefix]
            if len(group) > 1 and priority <= 10:
                for index, grouped in enumerate(group):
                    if grouped[3] == seq:
                        weight = index
                        break
        if weight is None:
            rows.append(f"{code}\t{entry.word}")
        else:
            rows.append(f"{code}\t{entry.word}\t{weight}")
    return "\r\n".join(rows) + ("\r\n" if rows else "")
