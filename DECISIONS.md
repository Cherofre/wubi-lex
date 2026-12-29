# Decisions

## Active Decisions
- Status: active
- Date: 2026-12-29
- Decision: GitHub 私有同步集成在 Rust「备份与同步」，通过 Git 和 GitHub CLI 访问一个私有仓库的 main 分支，所有上传均需确认。
- Reason: 同一工作副本需要复用现有导出、个人合并与恢复流程，避免两台设备互相覆盖。
- Consequences / follow-up: 每次操作使用临时裸仓库，不检出远端文件。绑定、安装记录和凭据不随词库提交。拉取时用本机新路径写入分表，项目和版本记录共享恢复事务。没有共同版本时先合并再上传。

- Status: active
- Date: 2026-12-29
- Decision: 公开 GitHub 预览版使用 --public 构建，去掉构建机路径和独立许可未注明的第三方预设词库文件。发布预设清单与校验值，用户主动获取后保存在指定工作目录。
- Reason: 用户需要可直接运行的软件，同时保留小鹤预设校正与本地离线导入能力。
- Consequences / follow-up: 首次获取预设需要网络与系统 curl。上游内容变化时校验失败，更新固定校验值前先核对来源。公开预览版保留 Aardio 入口。

- Status: active
- Date: 2026-12-23
- Decision: 微软候选合并时以完整编码分组，先稳定排列小鹤 #固 词，再应用手工候选规则。保留原表与短码生成顺序。
- Reason: 原来跨表合并丢失小鹤固顶标记，导致部分已固顶的词排到第二位。
- Consequences / follow-up: 普通安装保持原短语合并范围。跨方案清理须用户在预览中主动选择，仅追溯同工作目录、同目标、哈希连续且有安装日志的备份。保留排除明细供确认，禁止在开发验证中替换系统文件。

- Status: active
- Date: 2026-12-23
- Decision: 用内置小鹤小词库的明确三码首选校对自动生成的简码。用户预览后可选组应用。命令行另建副本，保留原方案。
- Reason: 小鹤首选字词表缺少部分三码，直接按全码字母行序补出首选会偏向末码靠前的词。
- Consequences / follow-up: 调整同前缀内的表内顺序，保留原有四码和词条集合。对用户设置、歧义和人工调整保守跳过。使用整套方案传递表内顺序，Windows 候选待安装验证。

- Status: active
- Date: 2026-12-14
- Decision: 真实安装和还原须核对返回状态与对应报告，再显示需手动确认的结果框。便携软件和私有码表分开传递，整套方案、个人改动和手机输出分开管理。
- Reason: 操作结果容易错过，换机需要所有分表和词序，而日常合并需保留各端独立改动。
- Consequences / follow-up: 便携包只含公共资源与空工作目录，个人文件手动传输。iRime 的个人输出和含底表输出分别保存。安装和手机部署在目标设备另行完成。

- Status: active
- Date: 2026-12-13
- Decision: 编辑表格分开显示表内词序、整套方案同码名次与合并权重。保留小鹤源表的自动权重设置，未修改原始词条。
- Reason: 前缀搜索可同时命中不同完整编码。小鹤前三码分组和微软完整编码合并顺序都需要可见。
- Consequences / follow-up: 筛选只改变显示行，排名按整个候选组计算。合并权重不等同于使用频率或 Windows 实际候选顺序。继续验收真实输入法。

- Status: active
- Date: 2026-12-13
- Decision: 用「码表编辑」作为首页，左侧纵向切换方案及分表，右侧直接查询和编辑。保留候选排序、反查与造词、备份与同步三个常用入口。原版公共预设和本机词库在「添加方案」导入为独立方案。
- Reason: 横排方案无法适应大量预设。选方案与查词需要连贯进行，导入新方案和追加分表需要明确区分。
- Consequences / follow-up: 创建方案时先在根目录内的临时目录验证并保存，成功后才显示。归档只设置隐藏标记，保留绝对路径与安装日志。默认和当前方案受保护。继续核对多屏缩放与长列表。

- Status: active
- Date: 2026-12-13
- Decision: 分表可从当前方案移出，工作文件留存，移出前备份整套项目。恢复复用未变的工作文件，遇到外部修改则拒绝覆盖。
- Reason: 迁移小鹤时用户可自行挑选分表，无需逐条删除。用户选择纯码表，保留直通源数据，不添加后台触发或 Quicker 配置。
- Consequences / follow-up: 整套安装预览仅在同一方案存在唯一已安装记录、计划校验与短语目标路径和内容均匹配时区分原有短语和上次新增项。原件备份校验失败则停止。保留旧程序的手动直通试用功能。

- Status: active
- Date: 2026-12-13
- Decision: 工作项目代表一套输入方案，所有分表共享排序与个人偏好。保留原工作根目录，其他命名方案在 schemes 子目录独立保存。整套安装始终读取全部分表，单表主词库入口保留为高级模式。
- Reason: 用户明确区分整套方案与组成它的分表，当前选中的分表不能隐式限定整套安装。
- Consequences / follow-up: v2 计划分别处理系统主词库及现存的当前用户短语 v1/v2，合并旧短语并核对删除、重复和冲突。旧库内容分歧、缺少必要目标、项目过期、候选变化或未通过同一计划演练时不写入。安装与还原均需确认和管理员授权。仅副本已验。

- Status: active
- Date: 2026-12-13
- Decision: Windows 默认采用 wgpu Direct3D 12 和 FIFO 呈现，保留 --opengl 兼容入口。开发版也采用窗口子系统。
- Reason: 用户报告整窗闪白，静态布局及滚动模拟未复现，改换呈现后端进行验证。
- Consequences / follow-up: 两种后端均可绘制并回读。用户屏幕长期表现仍需验收。新增依赖已锁定，下一次明确要求发布时须核对许可证清单。

- Status: active
- Date: 2026-12-13
- Decision: 在保存工作副本时，将词条和标记的变更、完整编码排序和清除排序的记录存入 project.personal。单独导出带 SHA-256 校验的 JSON，按键记录历史版本摘要，分支冲突须明确选择后再合并。用户自行传递文件。
- Reason: 导入 ID 和本机路径不能跨设备复用，电脑时钟也无法判断两边的编辑先后。保留删除记录可在新底表及旧短语中阻止恢复旧词。
- Consequences / follow-up: 文件内含明文个人词及删除记录。旧项目只能从现有状态开始识别。同步单位是同码同词与「候选排序」中的完整编码，表内行序和来源分表不传递。无后台上传。

- Status: active
- Date: 2026-12-13
- Decision: iRime 适配用户旧小鹤方案。可主动预览并迁入 flypy_top.txt 和 flypy_user.txt，日常向工作目录 exports/irime/ 单向生成 UTF-8 双表。按降序权重表达候选顺序。
- Reason: 手机方案已引用这两个文本词库。设备内置词库和学习数据库不在写入范围。
- Consequences / follow-up: 复制到手机前需备份，真机候选和重新部署待验。权重只表达相对顺序，不统计打字次数。

- Status: active
- Date: 2026-12-13
- Decision: 用户主动启用后，用 Windows RegisterHotKey 呼出独立小窗。小窗取得焦点后仅匹配 oju、ojs 两个内置动作，须按空格或回车确认。默认关闭，退出时释放，导入宏不能作为执行来源。
- Reason: 保留普通同码词的输入方式，避免采集其他应用的打字内容。独立线程只关闭本线程的 IME，取消或失焦后清空编码。
- Consequences / follow-up: 需先按快捷键。隔离桌面测试只验证本地窗口流程，真实前台切换、实际启动和输入法状态另行验收。对应 Windows API 见 docs/migration/features.md。

- Status: active
- Date: 2026-12-13
- Decision: 保留完整 lex 导出，另设微软分库预览和工作目录导出。复用安装检查中含 z 及特殊四连键的判定。手动分库导出仅合并用户主动选择的旧短语文件，同码归入短语库，项目候选在前，旧库按原名次接续，跳过项目重复和标删项。
- Reason: 旧版写入流程会覆盖用户系统短语。分库前先核对候选去向及来源，原有安装防护不变。
- Consequences / follow-up: 导出使用旧版 mschxudp 写入布局，短语名次从 1 开始，超过 255 或无法无损回读则中止。系统文件变体、日期变量展开及实际候选待验。

其余有效决策见下方「排序、直通与界面约定」和「开发与交付约定」。

## 排序、直通与界面约定
- Status: active
- Date: 2026-12-13
- Decision: 将跨表排序和单个固顶词按完整编码保存到项目 rankings。小鹤 #固 和表内调序仍按原规则管理。合并微软候选和 iRime 导出应用项目顺序，未调整组保留文件顺序与原权重。
- Reason: 同码候选可能来自不同表，原行号和导入 ID 均不能稳定标识跨表偏好。按词及重复出现次数匹配，可在重导项目后复用。
- Consequences / follow-up: 文件顺序和权重均可见。实际微软候选、历史打字次数及特殊短语另验。旧版本不认识 rankings，避免用旧版覆盖新项目。

- Status: active
- Date: 2026-12-13
- Decision: 在生成简码前将 $ddcmd 和不支持的编码分离并报告。导入宏保留原文，程序只在窗口内显式确认后启动两个内置系统应用。
- Reason: 小鹤宏写入普通词库会产生无效文本候选。项目数据不应决定可执行文件路径。
- Consequences / follow-up: 后续单独验证系统级触发，电脑之间同步编辑偏好，手机默认接收电脑生成的 iRime 码表。

- Status: active
- Date: 2026-11-23
- Decision: 借鉴 DBeaver 的数据表优先布局及键盘导航，采用 egui_extras 0.33.3 的 TableBuilder，复用虚拟行、列宽拖动、行高亮和滚动定位。词条面板由双击、F2 或编辑按钮打开，项目与系统操作分别进菜单。
- Reason: 单纯浏览时持续显示编辑面板，压缩了结果区。旧表格只有序号和词条按钮接收选中，自绘列宽也无法调整。可复用组件能够统一这些交互。[DBeaver 数据编辑器](https://dbeaver.com/docs/dbeaver/Data-Editor/) · [egui TableBuilder 源码](https://github.com/emilk/egui/blob/0.33.3/crates/egui_extras/src/table.rs)
- Consequences / follow-up: 表格显示仍提交既有查询和草稿保护流程，保存继续使用原预览与事务。列宽在当前进程的表格状态内保留。宽度不足时仍可横向滚动。

- Status: active
- Date: 2026-11-23
- Decision: 用 [opencc-fmmseg](https://github.com/laisuk/opencc-fmmseg) 的 OpenCC 词典实现单表简繁转换，复用后台作业、预览和批量撤销。只转换有效词条的文本，同码同词碰撞保留全部候选。
- Reason: [WubiLex](https://github.com/aardio/wubi-lex) 是现有 Rust 迁移的旧版基准；[清风输入法](https://github.com/huanfeng/WindInput) 可供码表输入引擎参考，[深蓝词库转换](https://github.com/studyzy/imewlconverter) 可供其他词库格式核对，[小鹤音形词典](https://github.com/davelet/xiaohe-yinxing-dict) 可供 Rust 查询与 Rime 管理参考。这些项目公开的工作流未覆盖当前小鹤标记、五笔候选顺序和工作副本事务的组合。简繁词组转换可以独立复用，无需维护自建映射词表。
- Consequences / follow-up: 输出采用 OpenCC 的通用 S2T/T2S 映射。发布时随依赖保留引擎、词典及内置解压代码的许可。微软短语可进一步比对 [PinyinLexTool](https://github.com/mchudie/PinyinLexTool) 的拼音样本，须独立验证五笔文件格式和兼容性。

其他仍生效的项目基线见下方“开发与交付约定”和 Aardio 基线。每条记录的状态单独标注。

## 早期界面决策记录
- Status: superseded
- Date: 2026-11-15
- Decision: Group the top toolbar by task instead of listing every command: keep `新建码表 / 导入 ▾ / 保存项目 / 导出码表 / 恢复备份 / 更多 ▾ / 撤销 / 重做` visible, move import encoding into the import menu and system-install/preview/reopen actions into the more menu. Keep the working root on its own truncated row with a copy action, and surface unsaved state in the title row with a primary-colored save button.
- Reason: The previous header had 14 controls across two mixed rows; file, edit and system actions were interleaved and wrapped at narrow widths, pushing the list down and hiding hierarchy.
- Alternatives considered: A menu bar with everything in menus (hides frequent actions), a collapsible advanced panel (still needs a second click for common work), keeping all buttons and only reducing padding (does not fix grouping); rejected.
- Consequences / follow-up: Menu items must stay reachable without new dependencies and preserve all existing actions and pending-draft guards. New UI is covered by a headless render test at 1400x850 and 1080x680; real mouse acceptance stays pending.

- Status: superseded
- Date: 2026-11-15
- Decision: Make the default 1400px window show the full result table without horizontal scrolling (table minimum width 850 so it fits the ~885px central area), use fixed-width clickable header labels with a painted sort triangle instead of text suffixes, right-align numeric columns, and highlight the whole selected row.
- Reason: A 930px table minimum forced horizontal scrolling out of the box, hiding the source column; text sort suffixes changed header widths and made columns jump when sorting; numeric columns left-aligned made scanning harder.
- Alternatives considered: Remembering per-column widths in project state (more state and migration work for little gain now), fitting columns dynamically to content (already rejected earlier because widths jump), dropping the source column (loses provenance); rejected.
- Consequences / follow-up: Narrow windows below the standard size still fall back to the horizontal scroll area. Column resize/memory and row hover/striping remain follow-ups in `docs/migration/ui-ux-audit.md`.

## 开发与交付约定
- Status: active
- Date: 2026-10-12
- Decision: Stop automatic portable-folder/ZIP generation during development. The user explicitly wants unfinished features developed and tested before release; package only when the user asks. For the highlighted editor toolbar, keep search always visible, move secondary filters and selection/actions into menus, and show active filter state without permanent disabled button rows.
- Reason: User says repeated packages are premature and the multi-row controls consume too much list space.
- Consequences / follow-up: Compile/run development binaries and temporary fixtures for verification; keep prior packages as history, do not overwrite a live package or restart a dirty user session. Compact layout must preserve all prior operations and pending draft identity.

- Status: active
- Date: 2026-10-12
- Decision: Implement the user-authorized actual Windows installation entry with a SHA-verified embedded Windows PowerShell 5.1 helper, fixed CHS lex target allowlist, explicit UI/CLI confirmation and UAC, original-byte/ACL backups, exclusive target writes, automatic best-effort failure rollback and explicit restore. Use the same helper in temporary-target tests; do not replace this host's system lexicons during development.
- Reason: User asked to proceed with the install/edit workflow. File and ACL restoration must be testable before host acceptance; an embedded helper preserves the existing dependency/runtime boundary. Windows reload uses user sign-out/login rather than automatic service/process changes.
- Alternatives considered: Unchecked elevated script files, silently overwriting system phrases, automatic IME process/service restart, installer testing against the host; rejected because they expand privileged effects or destroy user data.
- Consequences / follow-up: Full system phrase protocol remains unimplemented; incompatible phrase groups default to refusal or explicit exclusion with a complete report. Windows system installation and input behavior still require real acceptance. Normal edits/exports stay under workspace; actual system writes occur only through the explicit installation entry. New table/transfer/view-sort edits are reversible and preserve provenance; old advanced cleanup/frequency/statistics remain in scope.

- Status: active
- Decision: Use local candidate rank as the main editor affordance; isolate priority changes by full code for lex or existing three-code group for Flypy, exchange only group slots, retain raw weight editing and physical Flypy row moves in advanced sections.
- Reason: User asks to avoid difficult numeric weight editing without affecting other words. Same-group displaced candidates necessarily change rank; unrelated codes/deleted records/tables keep their data. This also preserves original anchor and table-priority contracts.
- Alternatives considered: Global weight normalization, hiding weights entirely, merging cross-table priorities; rejected as unnecessary changes to unrelated data or original rules.
- Consequences / follow-up: No-op and invalid rank leave weights unchanged; lex current rank follows ascending effective weight (ties retain physical order), as the old editor does, and generates group weights only on actual priority movement. Flypy weights derive on export, no fields added to txt. Undo and saved reload tested; no live Windows system lex replacement or complete mouse acceptance claimed.


- Status: active
- Decision: Execute the approved second-pass work in the existing branch; implement transactional project saves, reversible marker batches/patch history, independent multi-table exports and read-only installation plans with workspace-only rehearsal.
- Reason: User selected priorities 1 and 3 and approved “先做这些”; original requirements prohibit host system lex replacement during development and require failure recovery rather than compilation-only acceptance.
- Alternatives considered: Whole-project copies for every edit, rewriting all weights, installing into real Windows during tests; rejected because they risk performance, unrelated data changes or the host baseline.
- Consequences / follow-up: No new dependencies, no default-entry change or personal-resource packaging. Ordinary lex uses full code, Flypy keeps old prefix/anchors. Commit point is journal checksum marker; incomplete transactions restart rollback while external conflicts preserve the scene. Real installer/short phrases/full UI stay explicitly pending. Retain logs/stages until safe cleanup is designed. OS file locks serialize writes and keep startup recovery/read under the same lock; Rust minimum increases to 1.89 for the standard-library primitive, without adding dependencies.


- Status: active
- Decision: Prioritize both Flypy editing/export/system-use workflow and lexicon-management/editor interaction for the next migration slices; keep all other original features in scope.
- Reason: In the second-pass assessment the user explicitly selected options 1 and 3. Static review exposed ordinary lex reorder side effects, so candidate/weight correctness precedes additional UI features.
- Alternatives considered: Prioritize original reverse/phrase/input switching first; remains scheduled, but is not the user's next-round priority.
- Consequences / follow-up: Proposed details and acceptance are in docs/migration/features.md final section. User subsequently said “ok，先做这些吧”, authorizing reversible implementation. Priorities 1–4 now have core/UI wiring and scoped automatic verification; true system install/full UI and remaining old functions are still pending.

- Status: active
- Decision: Rust and original Aardio coexist until every retained feature and real UI acceptance passes; this delivery is a migration preview, not the complete daily-use replacement.
- Reason: The user requires all original capabilities plus Flypy semantics, not a reduced rewrite. Source-based status is recorded in docs/migration/features.md.
- Alternatives considered: Replace the entry after compilation; rejected because Windows/phrase/animation and interaction acceptance are still pending.
- Consequences / follow-up: Do not remove original source, alter default.aproj/main.aardio, or silently hide missing capabilities; keep reasons and alternatives visible in the ledger.

- Status: active
- Decision: Use egui/eframe with native Rust core and virtual visible rows; no WebView frontend or IPC boundary.
- Reason: Existing WubiLex UI is Aardio, with no reusable web frontend; format/ordering/Windows integration dominates retention cost. See docs/migration/architecture.md for Tauri comparison.
- Alternatives considered: Tauri; would add frontend tooling and duplicate large-project state synchronization. Animations remain planned regardless of framework choice.
- Consequences / follow-up: Cargo.lock pins dependencies; UI state and pure core are separately tested. Screenshot rendering does not establish complete interaction acceptance.

- Status: active
- Decision: Preserve raw baselines and write only independent workspace files, with validated bytes, unique backups, temporary writes and replacement; no development system lex replacement.
- Reason: Existing user data and public candidate order/weights must survive imports, copies, edits, unsupported-format conversion and failures.
- Alternatives considered: Editing source files/shared targets; rejected. CSV/JSON field loss and unsupported lex codes require refusal or explicit exclusion with a report.
- Consequences / follow-up: Pure and mixed ordinary lex retain duplicates/weights; Flypy-only records use old anchor/merge contract. Full-project crash recovery is now implemented and fault-tested; true system installer remains pending.

- Status: active
- Decision: Bundle actual public original lexicon files only after source/SHA/nonempty validation, using a packaging allowlist and an empty workspace.
- Reason: A catalog entry is not a bundled resource. All 36 public versions were actually downloaded and validated; personal Flypy data is used read-only for regression, never shipped.
- Alternatives considered: Network-only placeholders or copying AppData wholesale; rejected. Missing fonts/charts/frequency resources remain explicitly missing.
- Consequences / follow-up: Retain repository/third-party license files and unresolved independent resource-license status. See resources.json baseline versus packaged resources/manifest.json current availability.

## Earlier Active Decisions (apply to the retained Aardio baseline)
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

- Status: active
- Decision: `#固` remains a 小鹤 official marker; ordering is controlled by entry order, with explicit editor controls and user-import merge rules moving entries within candidate groups.
- Reason: The user needs stable Microsoft Wubi `.lex` ordering without overloading `#固` as a global priority switch in the editor.
- Alternatives considered: Treat every `#固` as global table-top priority; rejected because it would surprise normal user-table additions and distort unrelated candidates.
- Consequences / follow-up: `导入用户词库` applies `#固` by moving the imported user entry before same candidate-group rows; manual `设为首选` / move buttons handle editor-side ordering.

- Status: active
- Decision: Main `复制码表` creates a separate local `.lex` file and new config entry, not a second list alias pointing at the original file.
- Reason: The user explicitly wants to edit a copy without risking changes to the original table.
- Alternatives considered: Duplicate only the list entry; rejected because editing either entry would still modify the same underlying file.
- Consequences / follow-up: The copy action is offered only for downloaded/local tables; network tables still need download first.

- Status: active
- Decision: Use Aardio `vlistview` for the Flypy entry grid and keep a filtered row-reference cache in the UI.
- Reason: The previous implementation synchronously inserted every visible entry into a real list view, which caused lag for large imported tables. `vlistview` is an existing local standard-library control and preserves the current listview event API.
- Alternatives considered: Keep increasing the display limit or add only a redraw optimization; rejected because neither removes the per-row insertion cost.
- Consequences / follow-up: Real UI smoke must verify virtual row rendering, selection, right-click, double-click, and scrolling before claiming the performance issue fully resolved.

- Status: active
- Decision: Treat project root and project JSON as separate persisted state; opening a standalone `.lex` does not overwrite the Flypy import root.
- Reason: A `.lex` path is a file, not a source directory, and the editor must remain portable across machines.
- Alternatives considered: Reuse the opened file path as the root field; rejected because it produces an invalid directory default and can mislead later imports.
- Consequences / follow-up: Directory import updates `project.root`; standalone lex opening uses the appdata default until the user chooses a source directory.

## Decision Log

## YYYY-MM-DD - Example Decision Format
- Status: superseded
- Decision: Replace this example with the first real decision.
- Reason: Shows the required decision fields.
- Alternatives considered: None.
- Consequences / follow-up: Keep active decisions indexed at the top.
- Superseded by: First real decision.
