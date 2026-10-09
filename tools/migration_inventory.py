"""Read-only source/resource audit. Never enumerate or package personal lexicons."""
from __future__ import annotations

import hashlib
import io
import json
import lzma
import re
import subprocess
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def build() -> dict:
    tracked = subprocess.check_output(['git', 'ls-files', '-z'], cwd=ROOT).decode().split('\0')
    resources = []
    for name in tracked:
        if not name or not (name.startswith(('sepllingData/', 'screenshots/', 'res/')) or name in ('LICENSE', 'app.ico')):
            continue
        path = ROOT / name
        if path.suffix == '.aardio':
            continue
        data = path.read_bytes()
        item = dict(name=name, source='current tracked repository', path=name,
                    format=''.join(path.suffixes), size=len(data), sha256=hashlib.sha256(data).hexdigest(),
                    availability='present', license='repository MIT; underlying data provenance requires review',
                    kind='reference-image' if name.startswith('screenshots/') else 'resource')
        if name == 'sepllingData/spelling.tar.lzma':
            try:
                unpacked = lzma.decompress(data)
                with tarfile.open(fileobj=io.BytesIO(unpacked)) as archive:
                    members = []
                    for member in archive:
                        if member.isfile():
                            body = archive.extractfile(member).read()
                            safe_name = member.name.encode('utf-8', errors='backslashreplace').decode('utf-8')
                            members.append(dict(path=safe_name, size=len(body), sha256=hashlib.sha256(body).hexdigest()))
                    item['archive_members'] = members
                    item['kind'] = 'packed-spelling-resource'
            except (lzma.LZMAError, tarfile.TarError) as exc:
                item['archive_error'] = str(exc)
        resources.append(item)
    catalog_source = (ROOT / 'lib/app/lexNetContents.aardio').read_text(encoding='utf-8-sig')
    catalog = [dict(name=name, url=url, availability='network-entry-only', bundled=False,
                    sha256=None, license='not established; preserve upstream attribution')
               for name, url in re.findall(r'name\s*=\s*"([^"]+)";\s*url\s*=\s*"([^"]+)"', catalog_source)]
    source_refs = []
    imports = set()
    for name in tracked:
        if not name.endswith('.aardio'):
            continue
        text = (ROOT / name).read_text(encoding='utf-8-sig')
        imports.update(re.findall(r'^\s*import\s+([\w.]+)', text, re.M))
        for line_no, line in enumerate(text.splitlines(), 1):
            if 'http://' in line or 'https://' in line or re.search(r'["\']\\res\\', line):
                source_refs.append(dict(path=name, line=line_no, text=line.strip()))
    return dict(schema=1, baseline_commit=subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT).decode().strip(),
                git_status=subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT).decode(),
                resources=resources, catalog=catalog, source_refs=source_refs,
                aardio_imports=sorted(imports),
                exclusions=['personal AppData lexicons/settings', 'flypy-table-manager/local-data', 'keys', 'untracked files'],
                missing=['res directory declared in default.aproj', 'bundled Microsoft Wubi .lex files',
                         'root fonts downloaded on demand', 'full key-root images downloaded on demand'])


if __name__ == '__main__':
    out = ROOT / 'docs/migration'
    out.mkdir(parents=True, exist_ok=True)
    result = build()
    (out / 'resources.json').write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(dict(resources=len(result['resources']), network_entries=len(result['catalog']),
                         archives=[dict(path=r['path'], members=len(r.get('archive_members', [])),
                                        error=r.get('archive_error')) for r in result['resources'] if r['format'].endswith('.lzma')]), ensure_ascii=False))
