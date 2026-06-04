# Project Status

## Current Snapshot
- Last Updated: 2026-06-04 12:30
- Phase: Implementation slice complete
- Superpowers Phase: executing-plans + TDD + verification
- Branch: codex/xhyx-manager
- Goal: WubiLex enhanced Flypy table manager integration
- Current Focus: Fixed user-reported `string.builder.append` callback error and added right-click edit entry for Flypy tables.
- Superpowers Spec: none
- Superpowers Plan: user-provided plan in chat
- Current Task: Commit fix; visible Aardio UI workflow still needs manual verification because no reliable headless runner was found.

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

## Verification
- Last command: `python -m unittest discover -s tests`
- Result: pass, 9 tests total with 1 skipped.
- Evidence / notes: Also ran `git diff --check` successfully. Static regression now rejects multi-argument `builder.append` in `xhyxProject.aardio` and checks the Flypy list right-click `编辑码表` menu. Ran `tools\lex_probe.py` against `C:\Users\mumengfei\AppData\Local\aardio\std\wubi\lex\小鹤音形( 小词库 ).lex`, confirming `ymy 有没有` and `hhh 哈哈哈` anchors. Ran a read-only import of `I:\AI\Vibe Coding\flypy-table-manager\local-data\active`: 12 tables, 158256 entries, generated preview contains `ymy 有没有` and `hhh 哈哈哈`.

## Blockers And Risks
- Full visible workflow in Aardio IDE still needs manual smoke. The prior headless Aardio smoke was found unreliable and is now skipped unless a real runner is supplied.
- System install flow was not triggered; only generation/import contracts and UI load were checked.

## History
- Ledger initialized at 2026-06-04 00:35.
