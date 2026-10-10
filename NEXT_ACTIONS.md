# Next Actions

## Now
- [ ] Accept real import/copy/edit/category/duplicate/batch/undo/order/export/save/reopen/close/chooser workflows when computer-use service is available; measure large-library scrolling separately. Query worker/index caching remains optional performance follow-up, not currently implemented.
- [ ] Implement actual Windows installer with privilege boundary, short-phrase/keyboard-name compatibility and rollback; current UI supports only read-only preview and workspace-copy rehearsal. Development tests must keep host system lexicons intact.
- [ ] Complete online browse/download/update, old cleanup/conversion/frequency/statistics and legacy format variants; explicit GBK import is now available. Keep every original feature and source in the matrix.
- [ ] Implement original phrase binary/special arrays, diagrams/animations/keyboard/help, TSF/input layouts/double-pinyin, tray/hotkeys/settings; use old version for corresponding functions until accepted.
- [ ] Design safe committed-stage/log retention cleanup without deleting backup history or any incomplete journal; current transactions retain staging bytes for audit.

## Completed Feedback Slice (2026-10-10)
- [x] Delivered scoped priority controls as 0.2.1: first/higher/lower/ordinal, local candidate preview, raw weights advanced; lex full-code weights generated only for moved group, Flypy prefix/table contract kept.
- [x] 45 regular Rust tests and clippy pass. Packaged exe tested exact lex group assignment/unrelated weights, Flypy ymy change with hhh unchanged, original preservation, save/reopen, and selected-record native UI capture. Latest archive WubiLex-Rust-0.2.1-preview-20261010-095716-efb51a54.zip; actual mouse and live system input acceptance remain pending.

## Completed Slice (2026-10-09)
- [x] User-approved management/export/recovery/installation-preview slice implemented and delivered as 0.2.0; 40 regular Rust tests plus explicit performance test, old 25 pass/1 skip, current corpus differential and packaged exe verification pass.
- [x] Final archive WubiLex-Rust-0.2.0-preview-20261009-184944-8ffca060.zip verified; current path in rust/target/latest-package.txt. Originals/default entry/personal data preserved; no system lex replacement or remote push.

## Resume Context
- Working repository `I:\AI\Vibe Coding\wubi-lex-xhyx`, branch `codex/xhyx-manager`; old source unchanged and no default switch.
- Completed Rust core/native preview/resources/format basics/Flypy protection/public corpus verification; see `docs/migration/features.md` for exact statuses and alternatives.
- Build/test/run/package commands are in `rust/README.md`. Original test skip and untracked user data/caches are preserved. No system install or remote push performed.
- Rust strict ordinary lex and mixed-project export must retain duplicate words and explicit weights; Flypy-only export applies its existing anchor/dedup contract.
- Public source hashes and original archive files are retained. Never package Python local-data, workspaces or AppData.

## Archived Tasks (2026-08-19)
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
