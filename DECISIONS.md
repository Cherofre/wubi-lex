# Decisions

## Active Decisions
- Status: active
- Decision: WubiLex is the main implementation target; the Python `flypy-table-manager` remains a prototype/data source.
- Reason: User explicitly chose the better-maintained route that preserves WubiLex 五笔设置、反查、托盘、系统码表安装、短语 and `.lex` capabilities.
- Alternatives considered: Continue expanding the Python tool; rejected because it would duplicate high-risk WubiLex functionality.
- Consequences / follow-up: Keep new work in `I:\AI\Vibe Coding\wubi-lex-xhyx`; import Python tool data from `local-data/active` when needed.

- Status: active
- Decision: Microsoft Wubi delivery is `.lex` first, with 3-code short-code anchors generated from 小鹤 entries.
- Reason: The known-good sample `.lex` has `ymy 有没有` and `hhh 哈哈哈` anchors while retaining full-code rows, which fixes the observed first-candidate issue.
- Alternatives considered: Continue using `mb.txt` as the primary delivery; rejected because Microsoft Wubi ordering behavior is governed by `.lex` records/weights.
- Consequences / follow-up: Keep `tools/lex_probe.py` and tests as regression guards for `ymy/hhh`.

- Status: active
- Decision: Use Superpowers-style execution with TDD contracts and Project Ledger updates, but do not create another worktree.
- Reason: The fork branch `codex/xhyx-manager` already isolates this work; adding a nested worktree would add state without benefit.
- Alternatives considered: Create a new worktree under `.worktrees`; skipped because the existing fork branch is clean enough for this task.
- Consequences / follow-up: Commit on `codex/xhyx-manager`; do not push unless explicitly requested.

## Decision Log

## YYYY-MM-DD - Example Decision Format
- Status: superseded
- Decision: Replace this example with the first real decision.
- Reason: Shows the required decision fields.
- Alternatives considered: None.
- Consequences / follow-up: Keep active decisions indexed at the top.
- Superseded by: First real decision.
