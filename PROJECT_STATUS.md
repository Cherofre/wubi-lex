# Project Status

## Current Snapshot
- Last Updated: 2026-12-29
- Phase: Rust GitHub 私有方案同步开发版
- Superpowers Phase: verification
- Branch: codex/private-scheme-sync
- Goal: 保留 Aardio 入口，通过独立 Rust 工作副本维护小鹤音形码表与微软五笔词库。
- Current Focus: 「备份与同步」内按工作目录绑定 GitHub 私有仓库，手动比较、上传、拉取和恢复历史。程序源码与个人数据分开。
- Superpowers Spec: docs/migration/architecture.md
- Superpowers Plan: docs/migration/features.md and NEXT_ACTIONS.md
- Current Task: 开发版已编译验证，尚未生成新 Release。未改动系统输入法。使用方式见 rust/README.md。
- Latest Review: 117 项 Rust 测试通过，含临时 Git 双设备冲突、过期推送、备份、历史恢复与同步页回归。Clippy 全目标通过，Python 25 项通过、1 项跳过。原生界面已截图检查，GitHub 私有仓库只读比较和公开仓库拒绝检查通过。真实双机写入验收待做。
- Prior release: 公开预览版通过本地验证，发布记录见 GitHub Releases 的 v0.3.1-preview.1 和 docs/migration/public-release-validation.json。未替换用户系统词库。
- Earlier Review: Rust 115 项通过（含默认忽略的性能测试），Clippy 全目标 -D warnings 通过。Python 25 项通过，旧 Aardio IDE 冒烟测试跳过。36 个预设共 4,645,654 条记录逐条往返保持顺序与权重。公开包下载小鹤预设、缓存、导入、三码校正、四码固顶、临时安装回滚及原生窗口截图均已检查。真实系统输入、管理员授权后的交互、跨设备与 iRime 仍需实机验收。
- Earlier Review: 2026-12-23 Rust 共 114 项通过，Clippy 全目标 -D warnings 通过。Python unittest 24 项通过、2 项跳过。核对当前方案所有可安装词条，普通预览无增删，对照多次安装前原件检查可选排除项。两种安装预览均通过四目标副本演练。Windows 实际键入和授权仍待用户验收。
- Earlier Review: 2026-12-23 Rust 111 项测试通过，Clippy 全目标 -D warnings 通过。Python unittest 24 项通过、2 项跳过。已核对预览弹窗、独立方案入口、主词库和用户短语分库结果、对照文本、旧备份及四目标副本演练。表内行序变更需传整套方案。
- Earlier Review: 2026-12-14 02:04 +08:00。cargo fmt --check、cargo test --locked -- --include-ignored --test-threads=1（109 项通过）、Clippy 全目标 -D warnings、开发和发布构建通过，Python unittest 24 项通过、2 项跳过。tools.package_rust 与 tools.verify_package 通过，验证记录在 rust/target/portable-validation.json。dist/WubiLex-Rust-0.3.0-preview-20261214-020219-689adbfb.zip 的 SHA256 为 017ad3fa2cfe8a7bef6ade0f6b35cd5b98f273bf2b7ca07512573705cdc40d69，36 个公共词库，空工作目录。已用包内程序在临时目录核对整套导入、个人重复合并、两套手机输出回读和原项目与系统文件哈希。真实系统授权后的提示和 iRime 真机候选未验收。

## Resume Here
- 方案入口在 rust/src/gui/schemes.rs 与 schemes.rs。v2 安装计划见 installation.rs、system_install.rs 和 system_install.ps1。必须保留当前工作目录、安装原件与日志。请勿对存有开发版工作副本的 target 目录运行 cargo clean。
- 个人改动在 rust/src/personal.rs、storage.rs 和 gui/sync.rs。旧 iRime 迁入及单向导出见 rust/src/irime.rs 和 rust/README.md。换底表先用新目录导入，再合并个人 JSON。不要将同步文件、真实项目、用户目录或设备信息放进仓库。
- 直通相关代码在 rust/src/direct.rs、rust/src/gui/hotkey.rs 和 rust/src/gui/candidates.rs。默认关闭，仅本次运行注册。用户需在直通小窗输入编码并确认。未监听普通输入，未改动其他线程的输入法。
- 微软分库从 rust/src/phrase.rs、delivery.rs、gui/split.rs、rust/tests/phrases.rs 和 tools/verify_rust.py 继续。输入为明确选择的旧短语副本或短语文本，输出为工作目录内五个文件。未读取或替换用户系统短语库，现有安装限制保留。
- 2026-12-13：从 rust/src/gui/candidates.rs、ranking.rs、direct.rs、delivery.rs 与 rust/tests/ranking.rs 继续。合并导出按完整编码保存人为顺序和独立固顶。安装和真实输入仍需单独验收。旧版状态仅作历史记录。

## History

### 2026-12-13 前序验证
- Earlier Review: 2026-12-13 14:48 +08:00，wubi-lex 根目录执行 cargo fmt --manifest-path rust/Cargo.toml --check、cargo test --locked --manifest-path rust/Cargo.toml -- --include-ignored --test-threads=1（94 项通过）、Clippy 全目标 -D warnings、开发构建及 Python unittest（24 项通过，2 项跳过）。rust/target/debug/WubiLex-Rust.exe SHA256 0E6C9644E55C50B750CB280BCC379029D0FB5CC7057979B1B4C373F3C7139034。tools.verify_rust 合成导出与用户表合并通过。egui 1080×680 检查同步页、预览、应用及保存重开。另以 12 张表 158272 条和旧 iRime 双表的临时副本模拟两个工作目录，个人文件往返、手机双表逐行一致、原件哈希未变。
- Earlier Review: 2026-12-13 13:11 +08:00，在 wubi-lex 根目录执行 cargo fmt --check、cargo test --locked --manifest-path rust/Cargo.toml -- --include-ignored --test-threads=1（86 项通过）、Clippy 全目标 -D warnings 和开发构建。rust/target/debug/WubiLex-Rust.exe SHA256 0007CCB1C7037FBAECF01627AEC6BC778691BBA71514E470F708FD61FEA516D2。Python unittest 24 项通过，2 项跳过。Windows 注册冲突及释放测试使用临时测试组合。隔离桌面实际创建和绘制原生小窗，先验证无前台时取消，再在测试中用线程活动窗口校验输入、确认、重复键、失焦和超时消息，以测试回调代替启动。
- Earlier Review: 2026-12-13 12:47 +08:00，在 wubi-lex 根目录对本次分库开发版执行 cargo fmt --check、cargo test --locked --manifest-path rust/Cargo.toml -- --include-ignored --test-threads=1（80 项通过）、Clippy 全目标 -D warnings 和开发构建。rust/target/debug/WubiLex-Rust.exe SHA256 423D04BF2D587F5B1EEC30FA741EA3A848192B0E379887D60FB167E17DA15420。Python unittest 24 项通过、2 项跳过。tools.verify_rust 在合成目录与实际 12 表的临时副本执行。主库 65530 条、短语 8631 条，独立 Python 解析证实编码组互斥，候选及名次守恒，源哈希不变。egui 1080×680 模拟点击已验证排除确认、筛选和导出。
- Earlier Review: Rust 73 项通过（含性能测量），cargo fmt 检查和 Clippy 通过。Python 24 项通过、2 项环境相关跳过。合成项目与用户表合并契约通过。12 张只读源表的临时副本共 158272 条，导出 74161 条，报告 89113 条（含 1169 条宏）。独立 lex_probe 对照 69631 组，调整一个完整编码后仅该组变化，输入源哈希不变。egui 模拟鼠标跨表拖动后保存重开通过。

## Historical snapshots through 2026-11-23
- 界面入口在 `rust/src/gui.rs` 的 `tables_ui`、`result_grid`、`entry_editor`。新旧原生截图和验证记录见 `docs/migration/ui-ux-audit.md`。
- 2026-11-23：转换入口在 `rust/src/gui.rs` 码表右键菜单，后台作业在 `jobs.rs`，转换和验证在 `editor.rs`。依赖和内置字典/解压代码的许可已接入原发布清单。
- UI/UX 第一批：`rust/src/gui.rs` 的 `toolbar`（导入/更多菜单、根目录行、未保存标记）、`query_tools`（范围、占位提示、匹配数、统一清除）、`tables_ui`（固定宽表头、整行高亮、右对齐数字、码表搜索与右键菜单）、右侧编辑栏（Grid 对齐、未应用徽标、主色应用按钮）；辅助函数 `primary_button` / `weak_note` / `warn_note` / `header_cell` / `right_cell`。整改清单与后续建议见 `docs/migration/ui-ux-audit.md`。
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
