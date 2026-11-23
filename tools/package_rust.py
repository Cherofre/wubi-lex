"""Allowlist-only portable package. Creates a fresh folder; never copies workspaces/AppData."""
from __future__ import annotations
import argparse
import hashlib
import json
import shutil
import subprocess
import uuid
import zipfile
import tomllib
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def package(skip_build: bool = False) -> Path:
    if not skip_build:
        subprocess.run(['cargo', 'build', '--locked', '--release', '--manifest-path', str(ROOT / 'rust/Cargo.toml')], cwd=ROOT, check=True)
    exe = ROOT / 'rust/target/release/WubiLex-Rust.exe'
    if not exe.is_file():
        raise ValueError('Release executable is missing; never substitute an empty placeholder')
    baseline = json.loads((ROOT / 'docs/migration/resources.json').read_text(encoding='utf-8'))
    downloaded = json.loads((ROOT / 'rust/resource-cache/manifest.json').read_text(encoding='utf-8'))
    if len(downloaded) != len(baseline['catalog']) or any(item['availability'] != 'downloaded-public-upstream' for item in downloaded):
        raise ValueError('Original public lexicons are incomplete')
    public_sources = {item['url'] for item in baseline['catalog']}
    for item in downloaded:
        path = ROOT / 'rust/resource-cache' / item['relative_path']
        if not path.resolve().is_relative_to((ROOT / 'rust/resource-cache').resolve()) or item['source_url'] not in public_sources or digest(path) != item['sha256']:
            raise ValueError(f"Resource source/hash mismatch: {item['name']}")
    version = tomllib.loads((ROOT / 'rust/Cargo.toml').read_text(encoding='utf-8'))['package']['version']
    name = f'WubiLex-Rust-{version}-preview-' + datetime.now().strftime('%Y%m%d-%H%M%S') + '-' + uuid.uuid4().hex[:8]
    out = ROOT / 'dist' / name
    out.mkdir(parents=True, exist_ok=False)
    shutil.copy2(exe, out / exe.name)
    (out / 'workspace').mkdir()
    (out / 'resources').mkdir()
    published = []
    for item in downloaded:
        path = Path(item['relative_path'])
        dest = out / 'resources' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / 'rust/resource-cache' / path, dest)
        published.append(dict(item, bundled=True, format='lzma-compressed imscwubi lex'))
    (out / 'resources/manifest.json').write_text(json.dumps(published, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    for item in baseline['resources']:
        name = item['path']
        if not name.startswith('sepllingData/') and name not in ('LICENSE', 'app.ico'):
            continue
        original = ROOT / name
        if digest(original) != item['sha256']:
            raise ValueError(f'Tracked baseline changed: {name}')
        dest = out / ('resources/' + name if name.startswith('sepllingData/') else name)
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(original, dest)
    (out / 'docs').mkdir()
    for name in ('architecture.md', 'features.md', 'verification.md', 'verification.json', 'corpus-validation.json', 'resources.json', 'editor-audit.md', 'system-installation.md'):
        original = ROOT / 'docs/migration' / name
        if original.exists():
            shutil.copy2(original, out / 'docs' / name)
    shutil.copy2(ROOT / 'rust/README.md', out / 'README.md')
    (out / '启动Rust预览.cmd').write_bytes(b'@echo off\r\ncd /d "%~dp0"\r\nstart "" "%~dp0WubiLex-Rust.exe" --root "%~dp0workspace"\r\n')
    # Include notices/license files only from dependencies present in Cargo.lock.
    lock = (ROOT / 'rust/Cargo.lock').read_text(encoding='utf-8')
    import re
    dependencies = set(re.findall(r'\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"', lock))
    registry = Path.home() / '.cargo/registry/src'
    for index in registry.iterdir():
        for name, version in sorted(dependencies):
            source = index / f'{name}-{version}'
            if not source.is_dir():
                continue
            notices = [
                p for p in source.iterdir()
                if p.is_file() and p.name.upper().startswith(
                    ('LICENSE', 'COPYING', 'NOTICE', 'UNLICENSE', 'THIRD_PARTY_NOTICES')
                )
            ]
            if name == 'opencc-fmmseg':
                notices.append(source / 'dicts/LICENSE')
            for original in notices:
                dest = out / 'licenses' / f'{name}-{version}' / original.relative_to(source)
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(original, dest)
            if (name, version) == ('opencc-fmmseg', '0.13.0'):
                # Crates.io 0.13.0 omits the embedded decoder's upstream notices.
                decoder_notices = out / 'licenses' / f'{name}-{version}' / 'src/zstd'
                decoder_notices.mkdir(parents=True, exist_ok=True)
                for filename in ('LICENSE-RUZSTD', 'NOTICE.md'):
                    shutil.copy2(ROOT / 'rust/licenses' / f'{name}-{version}' / filename, decoder_notices)
    if any((out / 'workspace').iterdir()):
        raise ValueError('Refuse a package containing user workspace files')
    manifest = {p.relative_to(out).as_posix(): digest(p) for p in sorted(out.rglob('*')) if p.is_file()}
    (out / 'SHA256.json').write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    archive = Path(str(out) + '.zip')
    # Cargo source license files may have epoch mtimes; clamp ZIP metadata only,
    # leaving source bytes/metadata untouched.
    with zipfile.ZipFile(archive, 'x', compression=zipfile.ZIP_DEFLATED, strict_timestamps=False) as z:
        for file in sorted(out.rglob('*')):
            z.write(file, (Path(out.name) / file.relative_to(out)).as_posix())
    (ROOT / 'rust/target/latest-package.txt').write_text(str(out), encoding='utf-8')
    print(json.dumps(dict(folder=str(out), archive=str(archive), files=len(manifest), lexicons=len(published), workspace_empty=True), ensure_ascii=True))
    return out


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--skip-build', action='store_true')
    args = parser.parse_args()
    package(args.skip_build)
