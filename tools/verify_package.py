"""Verify actual portable bytes and launch its executable using disposable synthetic data."""
from __future__ import annotations
import argparse
import hashlib
import json
import lzma
import struct
import subprocess
import tempfile
import zipfile
from pathlib import Path
from tools.lex_probe import parse_lex

ROOT = Path(__file__).resolve().parents[1]


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def verify(folder: Path, screenshot: Path) -> dict:
    folder = folder.resolve()
    recorded = json.loads((folder / 'SHA256.json').read_text(encoding='utf-8'))
    files = {p.relative_to(folder).as_posix(): p for p in folder.rglob('*') if p.is_file()}
    assert set(files) == set(recorded) | {'SHA256.json'}, 'Unrecorded/missing package files'
    assert all(sha(files[name].read_bytes()) == digest for name, digest in recorded.items()), 'Package SHA mismatch'
    allowed = {'WubiLex-Rust.exe', 'LICENSE', 'app.ico', 'README.md', '启动Rust预览.cmd', 'docs', 'resources', 'licenses', 'workspace', 'SHA256.json'}
    assert all(p.name in allowed for p in folder.iterdir()), 'Unexpected package root'
    assert not any((folder / 'workspace').iterdir()), 'Personal workspace was packaged'
    assert (folder / 'WubiLex-Rust.exe').read_bytes() == (ROOT / 'rust/target/release/WubiLex-Rust.exe').read_bytes(), 'Stale executable'
    baseline = json.loads((ROOT / 'docs/migration/resources.json').read_text(encoding='utf-8'))
    resources = json.loads((folder / 'resources/manifest.json').read_text(encoding='utf-8'))
    assert len(resources) == len(baseline['catalog']) == 36
    assert [(x['name'], x['source_url']) for x in resources] == [(x['name'], x['url']) for x in baseline['catalog']]
    total = 0
    with tempfile.TemporaryDirectory(prefix='wubilex-package-') as temporary:
        work = Path(temporary)
        for i, item in enumerate(resources):
            compressed = (folder / 'resources' / item['relative_path']).read_bytes()
            assert sha(compressed) == item['sha256'] and item['bundled'] is True
            decoded = lzma.decompress(compressed)
            assert sha(decoded) == item['decoded_sha256']
            lex = work / f'{i}.lex'
            lex.write_bytes(decoded)
            count = len(parse_lex(lex))
            assert count == item['records'] and count > 0
            total += count
        for item in baseline['resources']:
            name = item['path']
            if name.startswith('sepllingData/') or name in ('LICENSE', 'app.ico'):
                actual = folder / ('resources/' + name if name.startswith('sepllingData/') else name)
                assert sha(actual.read_bytes()) == item['sha256']
        source = work / 'source'
        source.mkdir()
        (source / 'synthetic.txt').write_text('---config@码表分类=主码\r\n---config@码表别名=首选字词\r\n有没有\tymyy\r\n有没有啊\tymyu\r\n哈哈哈\thhhx\r\n呵呵呵\thhhe\r\n', encoding='utf-8-sig', newline='')
        exe = folder / 'WubiLex-Rust.exe'
        root = work / 'workspace'
        def run(args: list[str]) -> str:
            result = subprocess.run([str(exe), *args], capture_output=True, encoding='utf-8', timeout=60)
            assert result.returncode == 0, result.stderr
            return result.stdout
        run(['flypy-export', str(source), str(root)])
        assert 'tables=1 entries=4' in run(['project-check', str(root)])
        output = parse_lex(root / 'exports/xhyx.lex')
        assert any(r.code == 'ymy' and r.word == '有没有' for r in output)
        assert any(r.code == 'hhh' and r.word == '哈哈哈' for r in output)
        screenshot = screenshot.resolve()
        screenshot.parent.mkdir(parents=True, exist_ok=True)
        run(['--root', str(root), '--resources', str(folder / 'resources'), '--capture', str(screenshot)])
        pixels = screenshot.read_bytes()
        assert pixels.startswith(b'\x89PNG\r\n\x1a\n')
        width, height = struct.unpack('>II', pixels[16:24])
        assert width >= 1080 and height >= 680
    archive = Path(str(folder) + '.zip')
    with zipfile.ZipFile(archive) as z:
        zipped = {name[len(folder.name) + 1:]: name for name in z.namelist() if not name.endswith('/')}
        assert set(zipped) == set(files), 'Archive files differ from portable folder'
        assert all(sha(z.read(zipped[name])) == sha(path.read_bytes()) for name, path in files.items())
    assert not any((folder / 'workspace').iterdir()), 'Verification modified packaged workspace'
    return dict(folder=folder.name, archive=archive.name, archive_sha256=sha(archive.read_bytes()),
                bytes=archive.stat().st_size, files=len(files), lexicons=len(resources), records=total,
                hashes_verified=True, archive_matches_folder=True, allowlist_only=True, workspace_empty=True,
                synthetic_cli_roundtrip=True, native_render_capture=True, screenshot_size=[width, height],
                real_interaction_acceptance=False)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--folder', type=Path)
    parser.add_argument('--screenshot', type=Path, default=Path('rust/target/package-ui.png'))
    parser.add_argument('--out', type=Path, default=Path('docs/migration/package-validation.json'))
    args = parser.parse_args()
    folder = args.folder or Path((ROOT / 'rust/target/latest-package.txt').read_text(encoding='utf-8').strip())
    result = verify(folder, args.screenshot)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, ensure_ascii=True))
