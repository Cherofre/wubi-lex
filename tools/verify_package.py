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


def verify(folder: Path, screenshot: Path, public: bool = False, check_download: bool = False) -> dict:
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
    pins = json.loads((ROOT / 'rust/presets.json').read_text(encoding='utf-8'))
    assert {r['relative_path']: r['sha256'] for r in resources} == pins
    if public:
        assert not (folder / 'resources/lex').exists()
        assert all(not name.lower().endswith(('.lex', '.lex.lzma', '.duodb', '.lnk')) for name in files)
    total = 0
    with tempfile.TemporaryDirectory(prefix='wubilex-package-') as temporary:
        work = Path(temporary)
        for i, item in enumerate(resources):
            assets = ROOT / 'rust/resource-cache' if public else folder / 'resources'
            compressed = (assets / item['relative_path']).read_bytes()
            assert sha(compressed) == item['sha256'] and item['bundled'] == (not public)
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
        (source / 'second.txt').write_text('---config@码表分类=辅码\r\n---config@码表别名=首选字词\r\n长码\tabcdef#固\r\n删除词\tzzzz#删\r\n',encoding='utf-8-sig',newline='')
        exe = folder / 'WubiLex-Rust.exe'
        root = work / 'workspace'
        def run(args: list[str]) -> str:
            result = subprocess.run([str(exe), *args], capture_output=True, encoding='utf-8', timeout=60)
            assert result.returncode == 0, result.stderr
            return result.stdout
        if check_download:
            assert public
            rel = 'lex/xhyx.lex.lzma'
            home = work / 'preset-smoke'
            run(['preset-fetch', str(home), rel])
            preset = home / 'presets' / rel
            assert sha(preset.read_bytes()) == pins[rel]
            stamp = preset.stat().st_mtime_ns
            run(['preset-fetch', str(home), rel])
            assert preset.stat().st_mtime_ns == stamp
            run(['scheme-import', str(home), '小鹤预设', str(preset)])
            count = next(r['records'] for r in resources if r['relative_path'] == rel)
            assert f'tables=1 entries={count}' in run(['project-check', str(home/'schemes/小鹤预设')])
            demo = work / 'shortcodes'
            demo.mkdir()
            (demo/'first.txt').write_text('---config@码表分类=主码\n---config@码表别名=首选字词\n自命不凡\tzmbf\n怎么办\tzmbj\n差不多了\tibdl\n差不多\tibdo\n实践\tuijm\n', encoding='utf-8-sig')
            (demo/'second.txt').write_text('---config@码表分类=主码\n---config@码表别名=全码词\n时间\tuijm#固\n', encoding='utf-8-sig')
            app = work / 'audit'
            run(['flypy-export', str(demo), str(app)])
            assert 'changes=2' in run(['shortcode-copy', str(app), '校正', str(preset)])
            adjusted = app / 'schemes/校正'
            run(['deliver', str(adjusted), 'lex', 'verified.lex'])
            rows = parse_lex(adjusted / 'exports/verified.lex')
            for code, expected in [('zmb', '怎么办'), ('ibd', '差不多'), ('uijm', '时间')]:
                assert next(e.word for e in rows if e.code == code) == expected
        run(['flypy-export', str(source), str(root)])
        assert 'tables=2 entries=6' in run(['project-check', str(root)])
        output = parse_lex(root / 'exports/xhyx.lex')
        assert any(r.code == 'ymy' and r.word == '有没有' for r in output)
        assert any(r.code == 'hhh' and r.word == '哈哈哈' for r in output)
        run(['deliver',str(root),'flypy-all','全部小鹤'])
        exported=sorted((root/'exports/全部小鹤').glob('*.txt'))
        assert len(exported)==2 and exported[0].name.lower()!=exported[1].name.lower()
        assert sorted(p.read_bytes() for p in exported)==sorted(p.read_bytes() for p in source.glob('*.txt'))
        state=json.loads((root/'project.json').read_text(encoding='utf-8'))
        table=next(t for t in state['tables'] if any(e['word']=='有没有啊' for e in t['entries']))
        entry=next(e for e in table['entries'] if e['word']=='有没有啊')
        before_source={p.name:p.read_bytes() for p in source.glob('*.txt')}
        run(['priority',str(root),table['relativePath'],str(entry['id']),'1'])
        run(['deliver',str(root),'lex','ranked.lex','--skip'])
        ranked=parse_lex(root/'exports/ranked.lex')
        assert any(r.code=='ymy' and r.word=='有没有啊' for r in ranked)
        assert [(r.code,r.word,r.weight) for r in ranked if r.code.startswith('hhh')]==[(r.code,r.word,r.weight) for r in output if r.code.startswith('hhh')]
        assert before_source=={p.name:p.read_bytes() for p in source.glob('*.txt')}
        mock=work/'read-only-system.lex';mock.write_bytes((root/'exports/xhyx.lex').read_bytes());original=mock.read_bytes()
        plan=run(['install-preview',str(root),'--skip','--source',str(mock)]).strip()
        blocked=subprocess.run([str(exe),'install-system',str(root),plan],capture_output=True,encoding='utf-8',timeout=15)
        assert blocked.returncode != 0, 'System installation ran without explicit confirmation'
        assert not list((root/plan).parent.glob('system-helper-*.ps1')), 'Unconfirmed installation prepared an elevated helper'
        assert mock.read_bytes()==original
        report=run(['install-rehearse',str(root),plan]).strip()
        result=json.loads((root/report).read_text(encoding='utf-8'))
        assert result['rollback_verified'] and result['real_targets_unchanged'] and not result['real_installation']
        assert mock.read_bytes()==original
        # Existing projects reject a second bootstrap. Reuse the snapshot made by priority.
        saved = (root / 'project.json').read_bytes()
        repeated = subprocess.run([str(exe), 'flypy-export', str(source), str(root)],
                                  capture_output=True, encoding='utf-8', timeout=60)
        assert repeated.returncode != 0 and '新工作目录' in repeated.stderr
        assert (root / 'project.json').read_bytes() == saved
        transfer = root / run(['scheme-export', str(root)]).strip()
        other = work / 'another-pc'
        run(['scheme-import', str(other), '新电脑', str(transfer)])
        target = other / 'schemes' / '新电脑'
        assert 'tables=2 entries=6' in run(['project-check', str(target)])
        personal = root / run(['personal-export', str(root)]).strip()
        preview = json.loads(run(['personal-preview', str(target), str(personal)]))
        assert not preview['changes'] and not preview['conflicts']
        for directory, flags in [('irime', []), ('irime-full', ['--full'])]:
            stats = json.loads(run(['irime-export', str(target), *flags]))
            for key in ['top', 'user']:
                phone = target / 'exports' / directory / f'flypy_{key}.txt'
                rows = [line for line in phone.read_text(encoding='utf-8').splitlines()
                        if line and not line.startswith('#')]
                assert len(rows) == stats[key] and all(len(line.split('\t')) == 3 for line in rows)
        snapshots=sorted((root/'backups').glob('*/project.json'),key=lambda p:p.stat().st_mtime_ns);assert snapshots
        corrupt=b'{broken project';(root/'project.json').write_bytes(corrupt)
        run(['recover',str(root),snapshots[-1].relative_to(root).as_posix()])
        assert 'tables=2 entries=6' in run(['project-check',str(root)])
        assert any(p.read_bytes()==corrupt for p in (root/'backups').glob('*/project.json'))
        ordinary=work/'ordinary';lex_source=work/'ordinary-source.csv'
        lex_source.write_text('aa,甲,乙\nab,无关甲,无关乙\n',encoding='utf-8')
        run(['convert',str(lex_source),str(ordinary),'source.lex','lex'])
        original_lex=(ordinary/'exports/source.lex').read_bytes()
        lex_file=ordinary/'work/ordinary.lex';lex_file.parent.mkdir();lex_file.write_bytes(original_lex)
        baseline=parse_lex(lex_file)
        rows=[dict(id=i+1,word=r.word,code=r.code,fixed=False,deleted=False,sourceLine=0,weight=r.weight) for i,r in enumerate(baseline)]
        state=dict(version=1,root=str(ordinary),source_root='',tables=[dict(alias='合成五笔',category='',relativePath='work/ordinary.lex',sourcePath=str(lex_source),format='lex',entries=rows)])
        (ordinary/'project.json').write_text(json.dumps(state,ensure_ascii=False),encoding='utf-8')
        run(['priority',str(ordinary),'work/ordinary.lex','2','1'])
        changed=parse_lex(lex_file)
        assert [(r.word,r.weight) for r in changed if r.code=='aa']==[('乙',0),('甲',1)]
        assert [(r.code,r.word,r.weight) for r in changed if r.code!='aa']==[(r.code,r.word,r.weight) for r in baseline if r.code!='aa']
        assert (ordinary/'exports/source.lex').read_bytes()==original_lex
        assert 'tables=1 entries=4' in run(['project-check',str(ordinary)])
        screenshot = screenshot.resolve()
        screenshot.parent.mkdir(parents=True, exist_ok=True)
        run(['--root', str(root), '--resources', str(folder / 'resources'), '--capture', str(screenshot), '--capture-select',str(entry['id'])])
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
                bundled_presets=not public, preset_fetch_import_and_shortcuts=check_download,
                hashes_verified=True, archive_matches_folder=True, allowlist_only=True, workspace_empty=True,
                synthetic_cli_roundtrip=True, existing_project_protected=True, scheme_transfer=True, personal_merge_preview=True, irime_exports=True, scoped_priority_and_unrelated_candidates=True, batch_flypy_export=True, corrupt_snapshot_recovery=True, sandbox_installation_rollback=True, real_system_unchanged=True, native_render_capture=True, screenshot_size=[width, height],
                system_installation_explicit_confirmation_guard=True, real_interaction_acceptance=False)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--folder', type=Path)
    parser.add_argument('--public', action='store_true')
    parser.add_argument('--check-download', action='store_true')
    parser.add_argument('--screenshot', type=Path, default=Path('rust/target/package-ui.png'))
    parser.add_argument('--out', type=Path, default=Path('docs/migration/package-validation.json'))
    args = parser.parse_args()
    folder = args.folder or Path((ROOT / 'rust/target/latest-package.txt').read_text(encoding='utf-8').strip())
    result = verify(folder, args.screenshot, args.public, args.check_download)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, ensure_ascii=True))
