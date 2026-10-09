"""Fetch only the public lexicon URLs present in the baseline source audit."""
from __future__ import annotations
import concurrent.futures
import hashlib
import json
import lzma
import subprocess
from pathlib import Path
from urllib.parse import urlsplit
from tools.lex_probe import parse_lex

ROOT = Path(__file__).resolve().parents[1]


def fetch(item: dict) -> dict:
    url = item['url'].replace('http://', 'https://', 1)
    parsed = urlsplit(url)
    if parsed.hostname != 'wubi.aardio.com' or not parsed.path.endswith('.lex.lzma'):
        raise ValueError(f'Unexpected baseline URL: {url}')
    relative = parsed.path.removeprefix('/download/lex/')
    dest = ROOT / 'rust/resource-cache/lex' / relative
    dest.parent.mkdir(parents=True, exist_ok=True)
    if not dest.exists():
        temporary = dest.with_suffix(dest.suffix + '.part')
        subprocess.run(['curl.exe', '--fail', '--silent', '--show-error', '--max-time', '60', '--retry', '1', url, '-o', str(temporary)], check=True)
        packed = temporary.read_bytes()
        raw = lzma.decompress(packed)
        if raw[:8] != b'imscwubi':
            raise ValueError('Download is not an imscwubi lexicon')
        temporary.replace(dest)
    packed = dest.read_bytes()
    raw = lzma.decompress(packed)
    probe = dest.with_suffix('')
    # Kept as a baseline resource, never edited. The Rust reader is verified against these next.
    if not probe.exists():
        probe.write_bytes(raw)
    elif probe.read_bytes() != raw:
        raise ValueError(f'Baseline differs from its archive: {relative}')
    records = parse_lex(probe)
    if not records:
        raise ValueError('Refuse an empty lexicon')
    return dict(name=item['name'], source_url=item['url'], fetched_url=url, relative_path='lex/' + relative,
                availability='downloaded-public-upstream', bundled=False, records=len(records),
                sha256=hashlib.sha256(packed).hexdigest(), decoded_sha256=hashlib.sha256(raw).hexdigest(),
                license='Repository MIT retained; independent dictionary provenance not stated by server')


if __name__ == '__main__':
    data = json.loads((ROOT / 'docs/migration/resources.json').read_text(encoding='utf-8'))
    results = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        pending = {pool.submit(fetch, item): item for item in data['catalog']}
        for future in concurrent.futures.as_completed(pending):
            item = pending[future]
            try:
                result = future.result()
                print(json.dumps(dict(name=result['name'], records=result['records']), ensure_ascii=True), flush=True)
            except Exception as exc:
                result = dict(name=item['name'], source_url=item['url'], availability='download-failed', error=str(exc), bundled=False, sha256=None)
            results.append(result)
    results.sort(key=lambda r: next(i for i, item in enumerate(data['catalog']) if item['name'] == r['name']))
    out = ROOT / 'rust/resource-cache/manifest.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(results, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print(f"present={sum(r['availability']=='downloaded-public-upstream' for r in results)}/{len(results)}")
