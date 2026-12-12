"""Differential checks using the original Flypy contract and lex_probe.

All writes are in TemporaryDirectory; personal source files remain read-only.
"""
from __future__ import annotations
import argparse
import hashlib
import json
import subprocess
import tempfile
from collections import defaultdict
from dataclasses import asdict
from pathlib import Path
from tools import flypy_contract as contract
from tools.lex_probe import parse_lex


def run(exe: Path, args: list[str]) -> None:
    p = subprocess.run([str(exe), *args], capture_output=True)
    if p.returncode:
        raise AssertionError(p.stderr.decode('utf-8', errors='replace'))


def source_hashes(root: Path) -> dict[str, str]:
    return {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest() for p in root.rglob('*.txt') if '.flypy-backups' not in p.parts}


def check_project(exe: Path, source: Path, work: Path, user: Path | None = None) -> dict:
    before = source_hashes(source)
    reference = contract.import_directory(source)
    expected_stats = None
    if user:
        incoming = contract.parse_table_text(user.read_text(encoding='utf-8-sig'), '用户.txt')
        expected_stats = contract.merge_user_table(reference, incoming)
    expected = contract.to_wubi_text(reference)
    run(exe, ['flypy-export', str(source), str(work), *([str(user)] if user else [])])
    actual = (work / 'exports/preview.txt').read_bytes().decode('utf-8')
    if actual != expected:
        mismatch = next((i for i, (a, b) in enumerate(zip(actual.splitlines(), expected.splitlines())) if a != b), min(len(actual.splitlines()), len(expected.splitlines())))
        raise AssertionError(f'Flypy contract text differs at row {mismatch + 1}')
    rust_project = json.loads((work / 'project.json').read_text(encoding='utf-8'))
    if len(rust_project['tables']) != len(reference.tables):
        raise AssertionError('Table count changed')
    for original, translated in zip(reference.tables, rust_project['tables']):
        if (original.alias, original.category) != (translated['alias'], translated['category']):
            raise AssertionError('Table metadata changed')
        expected_rows = [(e.word, e.code, e.fixed, e.deleted, e.source_line) for e in original.entries]
        actual_rows = [(e['word'], e['code'], e['fixed'], e['deleted'], e['sourceLine']) for e in translated['entries']]
        if expected_rows != actual_rows:
            raise AssertionError('Merge data or candidate order differs from original contract')
    records = parse_lex(work / 'exports/xhyx.lex')
    actual_groups = defaultdict(list)
    expected_groups = defaultdict(list)
    for r in records:
        actual_groups[r.code].append((r.word, r.weight))
    # Microsoft output excludes macros and invalid codes before anchor generation.
    for table in reference.tables:
        for row in table.entries:
            if row.word.lstrip().lower().startswith('$ddcmd') or not (
                1 <= len(row.code) <= 4 and all('a' <= c <= 'z' for c in row.code)
            ):
                row.deleted = True
    for line in contract.to_wubi_text(reference).splitlines():
        parts = line.split('\t')
        # Aardio lexFile.addText accepts only 1-4 lowercase letters for Microsoft Wubi.
        # Rust preserves unsupported Flypy codes in project/text and emits a separate report.
        if not (1 <= len(parts[0]) <= 4 and all('a' <= c <= 'z' for c in parts[0])):
            continue
        group = expected_groups[parts[0]]
        weight = int(parts[2]) if len(parts) > 2 else (group[-1][1] + 1 if group else 1)
        group.append((parts[1], weight))
    if dict(actual_groups) != dict(expected_groups):
        raise AssertionError('lex_probe record/weight groups differ')
    run(exe, ['project-check', str(work)])
    if before != source_hashes(source):
        raise AssertionError('Source files changed')
    excluded = json.loads((work / 'exports/incompatible.json').read_text(encoding='utf-8'))
    return dict(tables=len(reference.tables), entries=sum(len(t.entries) for t in reference.tables), excluded_from_lex=len(excluded),
                exported_records=len(records), source_unchanged=True, merge_stats=expected_stats,
                anchors={c: [r.word for r in records if r.code == c] for c in ('ymy', 'hhh')})


def corpus(exe: Path, source: Path, work: Path) -> dict:
    items = json.loads((source / 'manifest.json').read_text(encoding='utf-8'))
    count = 0
    for i, item in enumerate(items):
        if item['availability'] != 'downloaded-public-upstream':
            raise AssertionError(f"Missing original lexicon: {item['name']}")
        original = source / item['relative_path'].removesuffix('.lzma')
        reference = [(r.code, r.word, r.weight) for r in parse_lex(original)]
        run(exe, ['convert', str(original), str(work), f'{i}.lex', 'lex'])
        round_trip = [(r.code, r.word, r.weight) for r in parse_lex(work / f'exports/{i}.lex')]
        if reference != round_trip:
            raise AssertionError(f"Original records/order/weights changed: {item['name']}")
        count += len(reference)
    return dict(lexicons=len(items), records=count, record_order_weight_roundtrip=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--exe', type=Path, default=Path('rust/target/debug/WubiLex-Rust.exe'))
    parser.add_argument('--flypy-source', type=Path)
    parser.add_argument('--corpus', type=Path)
    parser.add_argument('--out', type=Path, default=Path('docs/migration/verification.json'))
    args = parser.parse_args()
    exe = args.exe.resolve()
    result = {}
    with tempfile.TemporaryDirectory(prefix='wubilex-contract-') as temporary:
        root = Path(temporary)
        source = root / 'source'
        source.mkdir()
        (source / 'first.txt').write_text('---config@码表分类=主码\r\n---config@码表别名=首选字词\r\n有没有\tymyy\r\n有没有啊\tymyu\r\n哈哈哈\thhhx\r\n呵呵呵\thhhe\r\n', encoding='utf-8-sig', newline='')
        (source / 'second.txt').write_text('---config@码表分类=辅码\r\n---config@码表别名=次选字词\r\n次选\tymyy\r\n删除词\tzzzz#删#固\r\n', encoding='utf-8-sig', newline='')
        user = root / 'user.txt'
        user.write_text('---config@码表分类=主码-用户码表\r\n---config@码表别名=用户\r\n次选\tymyy#删\r\n新词\tymyb#固\r\n', encoding='utf-8-sig', newline='')
        result['synthetic'] = check_project(exe, source, root / 'synthetic')
        result['user_merge'] = check_project(exe, source, root / 'merged', user)
        if args.flypy_source:
            # Report only counts and anchor contracts, never publish the user's entries.
            result['real_flypy'] = check_project(exe, args.flypy_source.resolve(), root / 'real')
        if args.corpus:
            result['public_corpus'] = corpus(exe, args.corpus.resolve(), root / 'corpus')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, ensure_ascii=True))
