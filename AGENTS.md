# Agent Instructions

## Project Ledger Loop

Before starting task work in this repository:
1. Read `AGENTS.md`.
2. Read `PROJECT_STATUS.md`.
3. Read `NEXT_ACTIONS.md`.
4. Read `DECISIONS.md`.
5. Inspect `git status --short --branch`.

Keep `PROJECT_STATUS.md`, `NEXT_ACTIONS.md`, and `DECISIONS.md` updated when phase, scope, verification, blockers, or key decisions change.

Keep current state at the top:
- `PROJECT_STATUS.md` starts with `Current Snapshot`.
- `NEXT_ACTIONS.md` starts with `Now` and keeps only 3-7 active items.
- Superseded decisions in `DECISIONS.md` must be marked `Status: superseded`.

Use Superpowers as the main build workflow for complex feature, fix, package, or ship work. Use these ledger files as the durable handoff layer for Superpowers and non-Superpowers sessions.

When resuming work, run `scripts/check_ledger.py <repo-path>` if the Project Ledger Loop skill is available.

Do not push to remote unless the user explicitly asks or project instructions require it.

## Rust Migration (2026-10-09)

- 默认中文沟通；在 Windows 以 UTF-8 读写中文文本，保留原始导入字节。
- Rust 实现在 `rust/`，旧 Aardio 入口及源码是行为基准；验收完成前不移除旧版、不切换默认入口。
- 功能与资源对照见 `docs/migration/features.md`、`resources.json`；分别记录实现、自动验证、真实 UI 验收，禁止将编译成功等同验收通过。
- 小鹤 txt 保留 UTF-8 BOM、两行 config、Tab 正文及 #固/#删；长码/快符不能悄悄丢弃。
- 输入源只读；编辑写入启动指定根目录中的独立 work 文件；禁止直接写 `.duodb`。
- 发布只使用 `tools/package_rust.py` 的允许清单，不携带个人词库、配置、密钥。公共下载缓存与 dist 是忽略目录。
- 开发阶段只实现、编译与验证，不自动生成便携包或 ZIP。只有用户明确要求打包/发布时才运行打包流程；不得将每轮功能或 UI 修改都当作发布节点。
- 开发验证不得替换本机系统词库；先实现安装预览、临时副本备份与回滚验证。
