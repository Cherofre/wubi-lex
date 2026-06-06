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


@dataclass(frozen=True)
class RecordRef:
    table: FlypyTable
    entry: Entry
    table_index: int
    entry_index: int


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


def project_from_wubi_text(lex_name: str, lex_path: str, text: str) -> Project:
    project = Project()
    table = FlypyTable(
        alias=lex_name or "导入码表",
        category="微软五笔导入",
        relative_path=lex_path,
        order=1,
    )
    for line_no, line in enumerate(text.splitlines(), start=1):
        if not line.strip() or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) < 2:
            continue
        code = parts[0].strip()
        word = parts[1]
        if not code or not word:
            continue
        table.entries.append(
            Entry(
                word=word,
                code=code,
                source_line=line_no,
                order=len(table.entries) + 1,
            )
        )
    project.tables.append(table)
    return project


def _project_records(project: Project) -> list[RecordRef]:
    records: list[RecordRef] = []
    for table_index, table in enumerate(project.tables, start=1):
        for entry_index, entry in enumerate(table.entries, start=1):
            records.append(RecordRef(table, entry, table_index, entry_index))
    return records


def _text_match(value: str, needle: str, fuzzy: bool) -> bool:
    if not needle:
        return True
    if fuzzy:
        return needle in value
    return value.startswith(needle)


def _duplicate_code_sets(project: Project) -> tuple[set[str], set[str]]:
    counts: dict[str, int] = {}
    for record in _project_records(project):
        if record.entry.deleted:
            continue
        code = record.entry.code.lower()
        counts[code] = counts.get(code, 0) + 1

    exact = {code for code, count in counts.items() if count > 1}
    three_codes = {code for code in counts if len(code) == 3}
    four_codes = {code for code in counts if len(code) == 4}
    shared_prefixes = three_codes & {code[:3] for code in four_codes}
    prefix_3_4 = {
        code
        for code in counts
        if (len(code) == 3 and code in shared_prefixes)
        or (len(code) == 4 and code[:3] in shared_prefixes)
    }
    return exact, prefix_3_4


def query_records(
    project: Project,
    code: str = "",
    word: str = "",
    category: str = "全部",
    fuzzy: bool = False,
    fixed_only: bool = False,
    deleted_only: bool = False,
    duplicate_mode: str = "",
    limit: int = 10_000,
) -> list[RecordRef]:
    code = code.strip().lower()
    word = word.strip().lower()
    category = category.strip()
    duplicate_mode = duplicate_mode.strip()
    exact_duplicates, prefix_duplicates = _duplicate_code_sets(project)
    matches: list[RecordRef] = []

    for record in _project_records(project):
        if fixed_only and not record.entry.fixed:
            continue
        if deleted_only and not record.entry.deleted:
            continue
        if category and category != "全部" and category not in (record.table.alias, record.table.category):
            continue
        if code and not _text_match(record.entry.code.lower(), code, fuzzy):
            continue
        if word and not _text_match(record.entry.word.lower(), word, fuzzy):
            continue

        record_code = record.entry.code.lower()
        if duplicate_mode:
            if record.entry.deleted:
                continue
            if duplicate_mode == "exact" and record_code not in exact_duplicates:
                continue
            if duplicate_mode == "prefix_3_4" and record_code not in prefix_duplicates:
                continue
            if duplicate_mode == "all" and record_code not in exact_duplicates and record_code not in prefix_duplicates:
                continue

        matches.append(record)
        if len(matches) >= limit:
            break

    return matches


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


def candidate_key(code: str) -> str:
    code = code.strip().lower()
    if len(code) >= 4:
        return code[:3]
    return code


def renumber_entries(table: FlypyTable) -> None:
    for index, entry in enumerate(table.entries, start=1):
        entry.order = index


def move_entry(table: FlypyTable, from_index: int, to_index: int) -> int:
    if not table.entries:
        return 0
    from_index = max(1, min(from_index, len(table.entries)))
    to_index = max(1, min(to_index, len(table.entries)))
    if from_index == to_index:
        renumber_entries(table)
        return from_index
    entry = table.entries.pop(from_index - 1)
    table.entries.insert(to_index - 1, entry)
    renumber_entries(table)
    return to_index


def move_entry_to_candidate_front(table: FlypyTable, entry_index: int, fallback_to_top: bool = False) -> int:
    if not (1 <= entry_index <= len(table.entries)):
        return 0
    entry = table.entries[entry_index - 1]
    key = candidate_key(entry.code)
    target_index = 1 if fallback_to_top else entry_index
    for index, other in enumerate(table.entries, start=1):
        if index == entry_index:
            continue
        if candidate_key(other.code) == key:
            target_index = index
            break
    if target_index > entry_index:
        return entry_index
    return move_entry(table, entry_index, target_index)


def make_entry_preferred(project: Project, table_index: int, entry_index: int) -> int:
    table = project.tables[table_index - 1]
    return move_entry_to_candidate_front(table, entry_index, fallback_to_top=True)


def _is_user_table(table: FlypyTable) -> bool:
    return table.alias == "用户" or "用户" in table.alias


def _ensure_user_table(project: Project, user_table: FlypyTable) -> FlypyTable:
    for table in project.tables:
        if _is_user_table(table):
            return table
    table = FlypyTable(
        alias=user_table.alias or "用户",
        category=user_table.category or "主码-用户码表",
        relative_path=user_table.relative_path or "用户.txt",
        order=len(project.tables) + 1,
    )
    project.tables.append(table)
    return table


def _find_entry_index(table: FlypyTable, word: str, code: str) -> int:
    for index, entry in enumerate(table.entries, start=1):
        if entry.word == word and entry.code == code:
            return index
    return 0


def _mark_deleted(project: Project, word: str, code: str) -> int:
    count = 0
    for table in project.tables:
        for entry in table.entries:
            if entry.word == word and entry.code == code and not entry.deleted:
                entry.deleted = True
                count += 1
    return count


def merge_user_table(project: Project, user_table: FlypyTable) -> dict[str, int]:
    stats = {"added": 0, "updated": 0, "deleted": 0, "fixed": 0}
    target: FlypyTable | None = None

    for incoming in user_table.entries:
        if incoming.deleted:
            deleted = _mark_deleted(project, incoming.word, incoming.code)
            stats["deleted"] += deleted
            if not deleted:
                target = target or _ensure_user_table(project, user_table)
                index = _find_entry_index(target, incoming.word, incoming.code)
                if index:
                    entry = target.entries[index - 1]
                    entry.deleted = True
                    entry.fixed = entry.fixed or incoming.fixed
                    stats["updated"] += 1
                else:
                    target.entries.append(
                        Entry(
                            word=incoming.word,
                            code=incoming.code,
                            fixed=incoming.fixed,
                            deleted=True,
                            source_line=incoming.source_line,
                            order=len(target.entries) + 1,
                        )
                    )
            continue

        target = target or _ensure_user_table(project, user_table)
        index = _find_entry_index(target, incoming.word, incoming.code)
        if index:
            entry = target.entries[index - 1]
            entry.fixed = entry.fixed or incoming.fixed
            entry.deleted = False
            entry.source_line = incoming.source_line or entry.source_line
            stats["updated"] += 1
        else:
            target.entries.append(
                Entry(
                    word=incoming.word,
                    code=incoming.code,
                    fixed=incoming.fixed,
                    deleted=False,
                    source_line=incoming.source_line,
                    order=len(target.entries) + 1,
                )
            )
            index = len(target.entries)
            stats["added"] += 1
        if incoming.fixed:
            move_entry_to_candidate_front(target, index)
            stats["fixed"] += 1

    for table in project.tables:
        renumber_entries(table)
    return stats


def _table_priority(table: FlypyTable) -> int:
    alias = table.alias
    if table.category == "微软五笔导入":
        return 10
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
