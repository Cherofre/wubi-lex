# Project Status

## Current Snapshot
- Last Updated: 2026-10-09
- Phase: Rust migration foundation and portable preview; full daily-use replacement incomplete
- Superpowers Phase: implementation + contract verification
- Branch: codex/xhyx-manager
- Goal: Preserve all original WubiLex capabilities/resources and enhanced Flypy management in a Rust Windows desktop program
- Current Focus: egui native preview, safe independent work copies, exact public lexicon round trips, compatibility ledger and portable package
- Superpowers Spec: user migration scope; docs/migration/architecture.md
- Superpowers Plan: docs/migration/features.md and NEXT_ACTIONS.md
- Current Task: Complete missing original capabilities and real interaction acceptance before switching the default entry

## Resume Here
- Main repository is `wubi-lex-xhyx`; initial chat cwd `flypy-table-manager` is the read-only prototype/data source. Its existing untracked files were preserved.
- Start with `docs/migration/features.md`, `verification.md`, `rust/README.md`. Rust and old Aardio sources coexist; main.aardio/default.aproj were not changed.
- Rust 23 tests pass, clippy clean; old tests 25 pass / 1 skipped. Public 36 lexicons / 4,645,654 records round-trip with exact words/order/weights. Real Flypy 12 tables / 158,256 records compare to existing Python contracts; ymy/hhh anchors retained. Full project JSON export/import retains otherwise unrepresentable metadata.
- Important correction: old 163,268 Wubi rows are text preview, not binary lex count. 87,958 unsupported long/special codes stay in project/text and excluded-report; binary lex has 75,310 records.
- Native UI rendered and captured; click/close/scroll/file-dialog acceptance not complete because computer-use app-server cannot launch (os error 3). Do not infer UI acceptance from screenshots/state tests.
- Portable release bundles only original public compressed lexicons/resources/licenses and empty workspace. See `rust/target/latest-package.txt` after packaging; dist/resource-cache/target remain ignored.
- Packaged executable verified in disposable synthetic workspace: native 1400x850 render, lex/anchor export and project reopen passed. Final ZIP = WubiLex-Rust-0.1.0-preview-20261009-171857-ccfc155e.zip (56,386,959 bytes); 378 files match SHA manifest/archive, 36 real lexicons verified, packaged workspace remains empty. Evidence: docs/migration/package-validation.json. Full mouse interaction acceptance remains false.
- Remaining: system installer preview/backup/rollback, short-phrase binary/arrays, TSF/input layouts/double-pinyin, tray/global hotkeys/settings, diagrams/animations/virtual keyboard/help, online updates, full legacy format matrix and UI acceptance.
- Save validates all tables before writes and backs up unique files; per-file replacement is atomic, entire multi-file project crash transaction is still pending.

## Historical Snapshot (2026-08-19)
- Last Updated: 2026-08-19
- Phase: Stability and performance optimization slice complete; repository initialized as takeover baseline
- Superpowers Phase: executing-plans + TDD + verification
- Branch: codex/xhyx-manager
- Goal: WubiLex enhanced Flypy table manager integration
- Current Focus: Hardened the Flypy editor for portable use and large tables: project-root persistence, dirty-state prompts, stable selection recovery, and virtual-list rendering.
- Superpowers Spec: none
- Superpowers Plan: user-provided plan in chat
- Current Task: Visible Aardio UI workflow still needs manual verification because no reliable headless runner was found; local code and contract checks are green.
- Takeover Note: 2026-08-19 the pending optimization slice was verified (24 tests pass, 1 skipped; `git diff --check` clean) and committed as the takeover baseline on `codex/xhyx-manager`. Next agent work starts from NEXT_ACTIONS.md.

## Resume Here
- Start with: run WubiLex in aardio IDE and smoke the visible `词库 -> 小鹤` workflow.
- Next verification: open `default.aproj` in aardio, import a real Flypy directory, exercise virtual-list search/edit/reorder, then generate and parse a temp `.lex`.
- Watch out for: `aardio.exe <script>` does not reliably execute scripts in this environment; do not treat that as runtime verification.
- Aardio install found at `I:\AI\Vibe Coding\tools\aardio\` (stdlib readable there: `lib\win\ui\tabs.aardio`, `lib\win\ui\ctrl\metaProperty\_.aardio`). `tabs.loadForm` wraps child forms in a metaProperty proxy: `winform.clientWidth` becomes a numeric property and `winform.clientWidth()` raises "不支持此操作:call" inside resize dispatch — always read client size with top-level `..win.getClientRect(winform.hwnd)` instead.
- 2026-08-19 UI smoke (user-verified): WubiLex main window opens, `词库 -> 小鹤` tab loads without API errors, and the vlistview grid shows rows with working right-click/double-click. Remaining: selection-key recovery, Wubi preview, `复制码表`, `编辑码表`, order controls, user-import, `.lex` generation/probe, and system install.

## Progress Summary
- [x] Created/continued WubiLex fork branch `codex/xhyx-manager`.
- [x] Added `.lex` probe and reference tests for `ymy/hhh` short-code anchors.
- [x] Added 小鹤 project parser/writer/export module in `lib/wubi/xhyxProject.aardio`.
- [x] Added 小鹤 management UI in `dlg/dict/flypy.aardio`.
- [x] Wired 小鹤 tab into `dlg/dict/dict.aardio` and `default.aproj`.
- [x] Added Python contract tests for 小鹤 txt round-trip, table order, and Wubi short-code anchor output.
- [x] Added `tests/test_aardio_smoke.py` as an opt-in headless smoke placeholder; it is skipped by default because `aardio.exe <script>` was not a reliable runner here.
- [x] Replaced unsafe multi-argument `string.builder.append(...)` calls in `xhyxProject.aardio`.
- [x] Added right-click `编辑码表` menu on the Flypy table list; it selects the table and focuses the editor.
- [x] Marked the Aardio smoke test skipped unless a real headless runner is explicitly provided.
- [x] Added `设为首选`、`上移`、`下移`、`移到顶部` controls and right-click menu items; these reorder `table.entries`.
- [x] Added separate `导入用户词库` flow that parses one 小鹤 `.txt` user table and merges it into the current project.
- [x] Added user-table merge rules: `#删` marks matching original entries deleted, non-deleted rows are added/updated in the user table, and `#固` moves the user entry to the front of its candidate group.
- [x] Added `复制码表` to the main local lexicon right-click menu; it creates a new named `.lex` copy through `app.lexContents`.
- [x] Removed the hard-coded development-machine Flypy root; persist the selected import root in project JSON and provide a folder picker.
- [x] Added project JSON normalization and explicit corrupt-file errors instead of silently replacing a broken project with an empty one.
- [x] Added dirty-state tracking, pending editor-change detection, save/discard/cancel prompts, and close protection.
- [x] Preserved selected record identity across filtering, sorting, imports, and list refreshes.
- [x] Switched the middle entry grid to Aardio `vlistview` virtual rendering and batched redraws to reduce large-table lag.
- [x] Avoided alias filename collisions during Flypy export.

## Verification
- Last command: `python -m unittest discover -s tests`
- Result: pass, 24 tests total with 1 skipped.
- Evidence / notes: Also ran `git diff --check` successfully. Static regression now checks order controls, user import wiring, user merge helpers, and the main lexicon `复制码表` wiring. Ran read-only Python contract checks against `I:\AI\Vibe Coding\flypy-table-manager\local-data\active\imported`: generated preview still contains `ymy 有没有` and `hhh 哈哈哈` anchors; separate merge of `用户.txt` reported `{'added': 4, 'updated': 0, 'deleted': 0, 'fixed': 2}` against the already-deleted active base.
- 2026-08-19 takeover re-verification: real-data import of `local-data\active` = 12 tables / 158,256 records -> 163,268 Wubi rows with `ymy`/`hhh` anchors; user merge on current `用户.txt` = `{"added": 0, "updated": 6, "deleted": 0, "fixed": 2}`. Post-review commit `3f5d7ca` hardens the vlistview paint path (fill-and-return item, null guards, guarded `enableDoubleBuffering`) and replaces the full-project selection scan with an O(visible) post-pass. 24 tests still green after the change.

## Blockers And Risks
- Full visible workflow in Aardio IDE still needs manual smoke. The prior headless Aardio smoke was found unreliable and is now skipped unless a real runner is supplied.
- System install flow was not triggered; only generation/import contracts and UI load were checked.
- Virtual-list and close-dialog behavior still need visible Aardio verification; do not claim full UI smoke until that is performed.

## History
- Ledger initialized at 2026-06-04 00:35.
