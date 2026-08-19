# Next Actions

## Now
- [x] Open/run `default.aproj` in aardio and smoke the visible `词库 -> 小鹤` tab, including virtual-list scrolling/selection with a large imported table.
  - [x] First launch check: the 小鹤 tab opens without a member/API error (vlistview is a custom-drawn control; `setColumns`/`count`/`selIndex`/`onGetDispItem` must all resolve at startup).
  - [x] Entry grid actually shows rows (序号/编码/词条/分类/原行/固顶/删除/来源文件), scrolls smoothly, and right-click/double-click on entries still work (`onRightClick`/`onDoubleClick`/`onSelChanged` event names must fire on vlistview).
  - [ ] Select a row, type a filter, confirm the same row is re-selected after the debounced refresh (selection-key recovery).
  - [ ] `预览 Wubi 文本` shows preview rows in the same grid and switching back to filters restores the normal table.
- [ ] In the main 码表 list, right-click a local table and choose `复制码表`; confirm the duplicate appears and points to a separate `.lex` file.
- [ ] In the 小鹤 tab, right-click a table and choose `编辑码表`; confirm the editor focuses without callback errors.
- [ ] In the 小鹤 tab, select `ymy/ymyy` style entries and smoke `设为首选`、`上移`、`下移`、`移到顶部`.
- [ ] Use `导入用户词库` on `I:\AI\Vibe Coding\flypy-table-manager\local-data\active\imported\用户.txt`; confirm merge stats and preview `ymy/hhh`.
- [ ] Import `I:\AI\Vibe Coding\flypy-table-manager\local-data\active`, generate a temp `.lex`, then parse it with `python tools\lex_probe.py <temp.lex> --prefix ymy --prefix hhh`.
- [ ] Only after manual confirmation, test “安装到系统码表” through the existing WubiLex install flow.

## Handoff Notes
- Start here: `I:\AI\Vibe Coding\wubi-lex-xhyx` on branch `codex/xhyx-manager`.
- Do not redo: `.lex` probe, 小鹤 project module, 小鹤 tab wiring, order controls, user import merge, main `复制码表`, and Python contract tests are already implemented.
- Verify next: visible Aardio IDE workflow including virtual list and unsaved-change prompts, then generated `.lex` parse with `tools\lex_probe.py`.
- Do not claim: system install has been tested; it has not been triggered in this session.
- Watch out for: generated Python `__pycache__` folders are intentionally removed before status checks; do not rely on `aardio.exe <script>` as a headless test.
- Watch out for: the optimization slice is now committed as the takeover baseline (2026-08-19); do not rewrite that commit. Unpushed until the user asks.

## Later
- [ ] Compact this file if `Now` grows beyond 7 items.

## History
- [x] Ledger files initialized.
