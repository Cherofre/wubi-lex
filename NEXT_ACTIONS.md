# Next Actions

## Now
- [ ] Open/run `default.aproj` in aardio and smoke the visible `词库 -> 小鹤` tab.
- [ ] In the 小鹤 tab, right-click a table and choose `编辑码表`; confirm the editor focuses without callback errors.
- [ ] Import `I:\AI\Vibe Coding\flypy-table-manager\local-data\active`, preview `ymy` and `hhh`, and generate a temp `.lex`.
- [ ] Parse the generated temp `.lex` with `python tools\lex_probe.py <temp.lex> --prefix ymy --prefix hhh`.
- [ ] Only after manual confirmation, test “安装到系统码表” through the existing WubiLex install flow.
- [ ] Continue next migration slice: richer editing controls, duplicate details, table order drag/drop, backup/restore.

## Handoff Notes
- Start here: `I:\AI\Vibe Coding\wubi-lex-xhyx` on branch `codex/xhyx-manager`.
- Do not redo: `.lex` probe, 小鹤 project module, 小鹤 tab wiring, and Python contract tests are already implemented.
- Verify next: visible Aardio IDE workflow, then generated `.lex` parse with `tools\lex_probe.py`.
- Do not claim: system install has been tested; it has not been triggered in this session.
- Watch out for: generated Python `__pycache__` folders are intentionally removed before status checks; do not rely on `aardio.exe <script>` as a headless test.

## Later
- [ ] Compact this file if `Now` grows beyond 7 items.

## History
- [x] Ledger files initialized.
