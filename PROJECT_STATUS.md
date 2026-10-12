# Project Status

## Current Snapshot
- Last Updated: 2026-10-12
- Phase: Post-0.3.0 compact search/filter/selection UI implemented and native rendering verified; development only, no new packaging
- Superpowers Phase: executing + contract/fault verification + portable packaging
- Branch: codex/xhyx-manager
- Goal: Preserve all original WubiLex capabilities/resources and enhanced Flypy management in a Rust Windows desktop program
- Current Focus: User says highlighted search/filter/batch toolbar is cluttered and occupies too much space. Consolidate into compact search row, filter menu and contextual operations; persist user's no-automatic-packaging rule.
- Superpowers Spec: user migration scope; docs/migration/architecture.md
- Superpowers Plan: docs/migration/features.md and NEXT_ACTIONS.md
- Current Task: Compact central toolbar complete: one default search row, filter/selection menus, active filter summary/reset, contextual batch actions and header hover guidance. 57 Rust tests / Clippy pass; debug executable built; native capture inspected at rust/target/compact-toolbar-smoke/compact-toolbar.png. No package/ZIP generation and no live user-session restart. Existing computer-use os error 3 remains a real-interaction limitation.
- Latest Review: 2026-10-12: 56 regular Rust tests pass, Clippy clean, old Python 25 pass/1 skip; public 36 libraries/4,645,654 records and real Flypy 12 tables/158,256 records differential passes with unchanged inputs. Final package integrity, explicit installation confirmation guard, roundtrip/recovery and native 1400x850 capture pass. Real UAC/TrustedInstaller/input/mouse acceptance remains false. Remaining original tools and transaction cleanup stay in NEXT_ACTIONS.md.

## Resume Here
- Latest source-only UI: `rust/src/gui.rs:query_tools`, `selection_menu`, `filter_summary`, `reset_query_filters`. Native view replaces four default rows with one; filter reset preserves pending draft, selected identity/table, marks, display sorting and project bytes. Development exe: `rust/target/debug/WubiLex-Rust.exe`; reuse the user's saved workspace with --root. Current dist 0.3.0 is historical and does not contain this UI change. User explicitly forbids automatic development packaging; see AGENTS.md.
- 0.3.0: new table, cross-table transfer with source provenance, display-only sorting, deleted duplicate exclusion, whole-table editor validation; Windows explicit administrator install/restore with checked embedded helper, target allowlist, original/ACL backups and independent rollback. 56 regular tests / Clippy / old 25 pass + 1 skip; temporary two-target/fault/denied-ACL/conflict/candidate-loss/corrupt-project rollback tested. No real host system lexicons written, UAC and actual input not accepted. See docs/migration/editor-audit.md and system-installation.md.
- 0.2.1: candidate priority buttons, ordinal placement and local group preview; raw weights advanced. Scoped slot rotation keeps other rows untouched; lex exact full code only, Flypy local three-code group, existing cross-table/anchor rules retained. Stable selection, undo and saving regression covered. That slice had 45 regular Rust tests; performance evidence remains the previous explicitly run measurement.
- Main repository is `wubi-lex-xhyx`; initial chat cwd `flypy-table-manager` remains prototype/read-only personal data source. Its existing untracked files are preserved. Old Aardio/default.aproj/main.aardio unchanged; no remote push.
- 0.2.0 implements ordinary lex full-code reorder without unrelated weight changes or boundary side effects; valid new-record modal and automatic/explicit weights; categories/duplicate/source/table properties; batch marker actions, bounded patch undo/redo; selection stays bound to file/entry.
- Background import/copy/merge/save/export/preview/recovery/rehearsal with progress and safe-stage cancellation. Queries still use UI delayed refresh: 160,000 synthetic rows measured in release: prefix 7.971ms, duplicates 58.506ms. These are one machine measurement, not real scrolling acceptance.
- Complete Flypy txt directory export keeps BOM/dual headers/full codes/markers/order with collision-free filenames. Actual binary candidate preview, incompatible list and explicit exclusion report; all input baselines remain untouched.
- OS file locks serialize workspace writes and hold startup recovery/read together; active-writer and lock-release regression passed. Runtime minimum Rust 1.89; no dependency added.
- Cross-file project/export transaction stages validated bytes and unique old backups before immutable journal; checksum marker commits. Restart rolls back unfinished journal only if target hashes match old/new. Faults after each of 3 replacements and external-conflict preservation tested. Logs/stages remain for diagnosis; no automated space cleanup yet.
- Backup catalog shows age/reason/target plus background content preview and SHA-256 for new backups. Complete snapshot recovery works even if project.json is corrupt, preserves corrupt current bytes in a new backup; checksum corruption refuses recovery.
- Installation preparation reads Windows targets and writes only root/installation-sandbox. 0.3.0 adds explicitly confirmed UAC installation/restoration with original/ACL backup and temporary-target verification; real host was not written. Phrase conversion remains pending; default refusal or explicit exclusion/report, and user sign-out/login for reload.
- Rust 56 regular tests pass, 1 performance measurement ignored this round; previous explicitly invoked release measurement retained as history. Old tests 25 pass / 1 Aardio-runner skipped. Clippy clean. Corpus/package evidence is in docs/migration/verification.json and package-validation.json.
- Resource corpus: 36 real public lexicons / 4,645,654 records; actual Flypy 12 tables / 158,256 records. 163,268 Wubi rows are text preview, binary 75,310 because 87,958 unsupported long/special rows remain in project/text/report. Anchors ymy/hhh kept.
- Native UI rendering is captured; real click/close/scroll/file-dialog acceptance still blocked by computer-use app-server launch os error 3. State tests/screenshots cannot imply full acceptance.
- Previous verified ZIP (before compact toolbar): dist/WubiLex-Rust-0.3.0-preview-20261012-161620-f5891483.zip (56819261 bytes; 380 files; archive SHA-256 b887d1f695e331f175820b271eae2949bdc1aa5294d66dad2964aa1b11ea47d0). Package exe exact lex group weights/Flypy anchors/unrelated weights/source bytes/save/reopen/batch export/recovery/sandbox rollback/public hashes and unconfirmed installer refusal passed; final native capture in rust/target/package-ui-0.3.0-final.png visually checked. Package workspace empty. Real interaction/system input acceptance remains false.
- Dirty State: This slice's review/implementation/docs/verification are included in the local delivery commit; no unrelated data changes. Prototype personal files preserved. No remote push or default-entry switch.
- Portable packaging only public originals/resources/licenses plus empty workspace. New folders never overwrite prior releases. Find current path in rust/target/latest-package.txt. Reuse your whole prior workspace with --root; never replace it with the new empty directory.
- Remaining old capabilities: actual Windows installation/input acceptance and TSF/IME/double-pinyin, full phrases/arrays, tray/global hotkeys/settings, diagrams/animations/keyboard/help, network updates, cleanup/frequency/statistics, full legacy format variants and real UI acceptance. Retained in features.md.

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
