# Project Status

## Current Snapshot
- Last Updated: 2026-06-06 00:00
- Phase: Implementation slice complete
- Superpowers Phase: executing-plans + TDD + verification
- Branch: codex/xhyx-manager
- Goal: WubiLex enhanced Flypy table manager integration
- Current Focus: Added a main lexicon context-menu copy action so users can edit a duplicate without touching the original table.
- Superpowers Spec: none
- Superpowers Plan: user-provided plan in chat
- Current Task: Visible Aardio UI workflow still needs manual verification because no reliable headless runner was found.

## Resume Here
- Start with: run WubiLex in aardio IDE and smoke the visible `词库 -> 小鹤` workflow.
- Next verification: import `I:\AI\Vibe Coding\flypy-table-manager\local-data\active`, preview `ymy/hhh`, then generate and parse a temp `.lex`.
- Watch out for: `aardio.exe <script>` does not reliably execute scripts in this environment; do not treat that as runtime verification.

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

## Verification
- Last command: `python -m unittest discover -s tests`
- Result: pass, 20 tests total with 1 skipped.
- Evidence / notes: Also ran `git diff --check` successfully. Static regression now checks order controls, user import wiring, user merge helpers, and the main lexicon `复制码表` wiring. Ran read-only Python contract checks against `I:\AI\Vibe Coding\flypy-table-manager\local-data\active\imported`: generated preview still contains `ymy 有没有` and `hhh 哈哈哈` anchors; separate merge of `用户.txt` reported `{'added': 4, 'updated': 0, 'deleted': 0, 'fixed': 2}` against the already-deleted active base.

## Blockers And Risks
- Full visible workflow in Aardio IDE still needs manual smoke. The prior headless Aardio smoke was found unreliable and is now skipped unless a real runner is supplied.
- System install flow was not triggered; only generation/import contracts and UI load were checked.

## History
- Ledger initialized at 2026-06-04 00:35.
