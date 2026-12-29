# Next Actions

## Now
- [ ] 两台 Windows 电脑使用同一测试私有仓库验收授权、上传、拉取和冲突选择。开发分支保留显式确认，不使用正式词库做写入测试。
- [ ] 在用户屏幕验收统一编辑器的分表展开、滚动、窄窗与显示缩放，以及 Direct3D 12 下长时间使用的闪白情况。本次便携预览包已生成，后续新增打包仍需用户明确要求。
- [ ] 用户下次主动安装时核对结果框、zmb 和 ibd 的三码首选及 uijm、vidc、mwvz 的四码固顶，对照表内词序、完整编码名次与 Windows 实际候选，继续核对短语位置和日期变量。真实安装和候选验收另行授权，开发测试继续使用临时目标。
- [ ] 验收「移出」确认与完整快照恢复，继续核对多次安装时的短语来源。用户选择纯码表，保留直通原文，暂停扩展启动功能。
- [ ] 在两台电脑核对个人文件往返、冲突选择和升级底表。在旧手机词表有备份的前提下验收 iRime 部署、重码及删除边界。
- [ ] 继续原版资源版本核对、旧格式、工具、统计和事务清理，范围见功能矩阵与下方历史。

## Handoff Notes
- Start here: 在 codex/private-scheme-sync 查看 rust/src/github.rs 和 rust/src/gui/cloud.rs。使用 rust/README.md 的私有同步流程。不要把本机绑定、临时快照或数据仓库加入软件提交。
- Prior release: 在 master 查看 v0.3.1-preview.1 发布记录。公开包用 python -B -m tools.package_rust --public 生成，通过 python -B -m tools.verify_package --public --check-download 验证。只在用户指定的发布节点打包。保留 rust/target/debug/workspace、真实安装记录及旧版入口。
- Prior build: rust/target/debug/WubiLex-固顶修正版.exe。固定词合并、旧短语追溯见 ranking.rs 与 installation.rs。详见 rust/README.md「系统安装与还原」。
- Prior build: 三码校正见 rust/src/shortcuts.rs、rust/src/gui/candidates.rs 与 rust/README.md。开发版为 rust/target/debug/WubiLex-简码校正版.exe，先前便携包没有校正按钮。原方案和安装记录需保留。
- Prior release: 从 codex/xhyx-manager 的 rust/README.md「备份与同步」「系统安装与还原」开始。最新便携包位置见 rust/target/latest-package.txt。本机快捷方式在 dist 目录，保留原工作目录和安装备份。不要清理 target。
- Do not redo: 已完成多方案隔离、整套联合安装适配、四目标演练、个人文件合并、iRime 双表迁移及直通快捷键。Aardio 默认入口不变。
- Verify next: 核对真实安装完成后的提示、用户屏幕表现、另一台电脑的词库安装与 iRime 部署。发布验证只使用临时安装目标。
- Do not claim: 用户已有真实成功报告。本次开发未重新安装或还原，未验收用户屏幕持续表现及手机候选。无自动云同步。

## Historical queue (2026-11-23)
- 用当前开发版和用户实际码表核对新结果表、窄窗、列宽、大表滚动与导入/导出。合成工作区已经通过单击、方向键、F2、Ctrl+Enter 和 Ctrl+S 保存。只有用户明确要求时才打包。
- 用开发版和独立测试目录走查单表右键简繁转换，核对预览、取消、确认后撤销、保存重开；自动测试已覆盖转换及保存链路。
- Accept real import/copy/edit/category/duplicate/batch/undo/order/export/save/reopen/close/chooser workflows when computer-use service is available; measure large-library scrolling separately. Query worker/index caching remains optional performance follow-up, not currently implemented.
- Accept real UAC/TrustedInstaller installation and Windows input candidates using a user-selected plan; 0.3.0 installer/restore is implemented and temporary-target/ACL verified. Complete phrase conversion separately; development tests must keep host system lexicons intact.
- Complete online browse/download/update, GB2312/词长精简与去重、显式调频、统计和旧格式变体。简繁转换已接入；旧功能及来源见功能矩阵。
- Implement original phrase binary/special arrays, diagrams/animations/keyboard/help, TSF/input layouts/double-pinyin, tray/hotkeys/settings; use old version for corresponding functions until accepted.
- Design safe committed-stage/log retention cleanup without deleting backup history or any incomplete journal; current transactions retain staging bytes for audit.

## Completed UI/UX Slice (2026-11-15)
- [x] 走查并记录 24 项 UI/UX 问题与后续建议：`docs/migration/ui-ux-audit.md`。
- [x] 工具栏 4 行 → 3 行（约省 40px）：导入/更多菜单分组，根目录截断 + 复制，未保存标记与主色保存按钮。
- [x] 查询区：范围、占位提示、匹配数、统一清除入口；`Ctrl+F` 聚焦搜索、输入框内 Enter 立即查询。
- [x] 主结果表：最小宽 930→850（默认 1400 窗口不再横向滚动）、固定宽表头 + 绘制排序三角、补「标记」表头、数字右对齐、整行选中高亮。
- [x] 左侧码表搜索与右键菜单；右侧编辑 Grid 对齐、未应用徽标、主色应用按钮；状态栏错误徽标与已选计数；导出对话框中文化。
- [x] 无头 UI 渲染测试覆盖 1400×850 / 1080×680；58 项 Rust 测试 / Clippy 通过；新截图 `rust/target/ux-audit/after.png`。

## Completed Install/Editor Slice (2026-10-12)
- [x] Executed `docs/migration/2026-10-12-install-editor-plan.md`: Windows confirmed UAC install/restore, hashed embedded helper, fixed target boundary, original/ACL backups, temporary-target fault/ACL/conflict and independent rollback; new table/transfer/provenance/display sorting/deleted duplicates/whole-table editor validation.
- [x] 56 regular Rust tests/Clippy/old Python 25 pass + 1 skip; public corpus/real Flypy differentials pass; final archive `WubiLex-Rust-0.3.0-preview-20261012-161620-f5891483.zip`, 380 files/56819261 bytes, verified empty workspace/allowlist/hash/CLI guard/roundtrip/native capture. Real UAC/host input/mouse acceptance remains pending.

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

## Historical notes (2026-11-23)
- Start here: `I:\AI\Vibe Coding\wubi-lex-xhyx` on branch `codex/xhyx-manager`.
- Start here (current Rust): `docs/migration/editor-audit.md`, `system-installation.md`; implementation in `rust/src/gui.rs`, `editor.rs`, `installation.rs`, `system_install.rs` / `system_install.ps1`. Current package path in `rust/target/latest-package.txt`.
- 2026-11-23：从 `DECISIONS.md` 的 GitHub 调研条目接续可复用组件核查。避免重复实现简繁映射，微软拼音短语工具只作协议对照，五笔短语兼容性仍需验证。
- Do not redo (current Rust): 0.3.0 implementation, temporary installer/ACL/fault/conflict/recovery tests, public/real Flypy differentials, portable packaging and final native capture already pass. Keep original Aardio/default entry and all user source bytes.
- Do not redo: `.lex` probe, 小鹤 project module, 小鹤 tab wiring, order controls, user import merge, main `复制码表`, and Python contract tests are already implemented.
- Verify next: real Rust editor click/chooser/close/scroll workflow when computer-use is available, then user-selected plan's real UAC/TrustedInstaller/input acceptance. Do not replace this host's lexicons as a development test.
- Do not claim: real host installation or Windows input passed; only the same helper's temporary targets/ACLs and native rendering passed. Import/whole-table copy/user merge still reset edit-history boundaries; full advanced editing tools remain pending.
- Watch out for: generated Python `__pycache__` folders are intentionally removed before status checks; do not rely on `aardio.exe <script>` as a headless test.
- Watch out for: the optimization slice is now committed as the takeover baseline (2026-08-19); do not rewrite that commit. Unpushed until the user asks.

## Later
- [ ] Compact this file if `Now` grows beyond 7 items.

## History
- [x] Ledger files initialized.
