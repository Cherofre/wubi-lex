# 功能迁移对照清单

状态规则：`旧版已实现/待验` 表示源码存在；`历史移除` 表示默认运行链不存在；`Rust 待实现`、`自动验证`、`UI 验证`独立记录。未运行的验收不能记为通过。

2026-12-13 「我的方案」可确认移出分表，支持从完整快照恢复。整套预览核对同一方案已安装记录、用户短语文件和原件备份，避免把上次新增、当前已移出的词重新合并。自动测试覆盖批量移出、冲突保护、重开恢复、原有短语保留和外部改动。真实桌面移出操作和安装后候选仍待验收。纯码表仅保留小鹤直通原文，不新增后台触发。

2026-12-13 「我的方案」按整套输入方案组织分表。原工作目录保留为默认方案，新建和复制方案独立保存。Windows 默认使用 wgpu 的 Direct3D 12 后端和 FIFO 呈现，保留 OpenGL 兼容参数。已检查两种模式的多帧读回，屏幕端长期闪白仍需用户验收。

2026-12-13 Rust 开发版增加「个人与同步」。个人文件按编码、词条及完整编码排序分别合并。iRime 适配已有小鹤方案的 UTF-8 双表，首次迁入只读，日常由电脑生成手机文件。操作和兼容限制见 [Rust 说明](../../rust/README.md#个人与同步)。

2026-12-13 直通支持用户主动启用的跨应用快捷键。由独立线程使用 [RegisterHotKey](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey) 接收组合键，小窗只处理自身输入。仅通过 [ImmDisableIME](https://learn.microsoft.com/en-us/windows/win32/api/imm/nf-imm-immdisableime) 关闭该线程的 IME。若 [SetForegroundWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow) 后未取得前台焦点则取消。用户桌面上的物理快捷键、焦点交接和实际启动待验。

2026-12-13 微软分库增加独立短语文件读写、旧短语同码合并及分库预览。验证覆盖旧版默认短语文本、独立 Python 二进制解析、模拟鼠标与工作目录导出，不包含原生 Windows 输入验收。详见 rust/README.md。

2026-12-13 开发版增加跨表完整编码排序、项目固顶、按词句清单勾选和管理器内直通试用。默认入口与安装状态不变。

2026-10-12 / 0.3.0：新增明确确认的 Windows 管理员安装与还原、独立新建码表、跨表批量复制/移动、来源保留、表头显示排序；修复删除记录进入重码及编辑整表写出校验。临时目标/逻辑验证通过，真实系统与鼠标验收待做。详细见 `editor-audit.md`、`system-installation.md`。

| 原功能 | 原源码位置 | 依赖资源 | Rust 位置/计划 | 验收方法 | 当前状态 |
|---|---|---|---|---|---|
| 小鹤跨表候选调整 | 新增 | 小鹤文本、项目 JSON、微软 lex | ranking.rs、gui/candidates.rs、delivery.rs、history.rs | 模拟鼠标跨表拖动，保存重开、撤销、单表隔离、lex 逐组回读 | 自动验证通过，Windows 实际候选待验 |
| 批量词句筛选和恢复 | 新增 | 工作副本与备份 | gui.rs、storage.rs | 清单精确匹配、撤销、同批项目与单表备份校验 | 自动验证通过，原生 UI 待验 |
| 个人改动与电脑间合并 | 新增 | 工作副本保存、文件传递 | personal.rs、storage.rs、gui/sync.rs | personal.rs 集成测试和 egui 预览 | 已测并发冲突、撤回排序、重放旧文件、新底表与改词删除，双电脑实际操作待验 |
| iRime 手机词表 | 新增 | 小鹤 flypy_top 和 flypy_user | irime.rs、jobs.rs | 两工作目录导出对照、权重与宏排除 | 已测文件转换，未连接真机，不能删除内置词或保证实际候选位置 |
| 小鹤直通 | 新增 | 两个内置 Windows 动作 | direct.rs、gui/candidates.rs、gui/hotkey.rs | 同码计数、快捷键冲突及释放、隔离桌面小窗 | 已实现可选全局快捷键，命令确认和取消自动测试通过。隔离桌面用线程活动窗口代替真实前台，启动动作由测试替身接收 |
| 86/98/091/092/新世纪/小鹤/郑码/表形码多版本目录 | lib/app/lexNetContents.aardio:getTable；dlg/dict/lex.aardio | 36 个真实公共下载文件；名称和版本源自源码目录 | gui.rs 原有词库；resources/manifest.json | 下载解压哈希、名称、记录数、选择导入 | Rust 36 份真实词库已下载并验证；离线目录与导入已实现；点击验收待做 |
| 本地/网络浏览、下载、更新 | lib/app/lexContents.aardio；lexNetContents.aardio | HTTP index.json、lex.lzma、AppData 工作词库 | storage.rs；gui.rs；tools/fetch_original_resources.py | 下载解压校验，离线错误，工作副本 | 本地导入和浏览已实现；构建下载已验证；GUI 在线更新待实现 |
| 复制独立 .lex 文件 | lib/app/lexContents.aardio:copyByIndex；dlg/dict/lex.aardio | 原 .lex | storage.rs:copy_table；gui.rs | 编辑副本后原件 SHA 不变，写入路径不同 | Rust 自动验证通过；真实点击待验 |
| .lex 读写、候选、权重、编辑 | lib/wubi/lexFile.aardio:addFile/saveLex；dlg/dict/wordWeight.aardio | imscwubi 文件、word-weight.lzma | lex.rs；operations.rs；history.rs；gui.rs 编辑器 | lex_probe 逐条解析，顺序/0权重/重复/非BMP/坏文件 | Rust 36 库 4,645,654 条往返通过；编辑逻辑与同码重排/无关权重/无操作保护已测；自动/显式权重可选；额外权重库未提供，UI 待验 |
| 方案管理 | 新增 | 独立工作根目录 | schemes.rs、gui/schemes.rs | 复制隔离、重开、拒绝同名与路径越界、1080×680 布局测试 | 已实现，真实切换操作待验 |
| 系统安装与恢复 | lib/tsfUtil.aardio；dlg/dict/lex.aardio | System32/SysWOW64 IME 文件、ACL/TSF | installation.rs；system_install.rs/ps1；jobs.rs；gui.rs | 同一执行器临时目标安装/恢复/权限/冲突；不改本机 | Rust 只读预览、管理员安装/还原入口、原件/权限备份与故障恢复已实现；临时目标与拒写 DACL 验证通过；主库与用户短语按不同候选分别写入，临时四目标安装、故障回滚和还原已测，真实 UAC 与候选待验 |
| 短语、特殊字符数组与多行文本 | lib/wubi/phrase.aardio；dlg/dict/phrase.aardio | mschxudp v1/v2、日期变量 | phrase.rs、gui/split.rs、delivery.rs | 二进制/文本往返、$[]、名次、UTF-16 | 旧版写入布局及默认短语验证通过，真实系统文件变体和日期展开待验 |
| 智能造词、空码补词、郑码/表形码算法 | lib/wubi/lexFile.aardio:combine/combineZhengma/combineBxm；dlg/dict/lex.aardio | 单字全码、词频/流行词来源 | algorithms.rs；gui.rs 反查 | 2/3/4+字词，缺字、非空码不写 | Rust 基础算法和给定词列表补空码自动验证；在线词频/智能筛选尚未迁移 |
| 文本方向、一行多码/多词、CSV、JSON、LZMA | lib/wubi/lexFile.aardio:addText/getTableData；lib/app/lexContents.aardio:addFile | UTF16/UTF8/旧编码 | formats.rs；gui.rs 导入/导出 | 格式矩阵、百分号空白转义、权重往返 | Rust 基本方向、多码/多词、CSV/JSON/LZMA、UTF16 已测；极点/YAML/INI 全变体、反向带权重待补；GBK 显式导入选择已接入；旧变体仍待验证 |
| 单字/词组反查 | dlg/spelling.aardio；lexFile.aardio:spelling | 当前 .lex | algorithms.rs；gui.rs | 合成单字/词组查码；逐词对照旧版 | Rust 基础实现与算法测试通过；全部旧版反查选项与真实交互待验 |
| 拆字图解、笔顺动画、单键字根图 | dlg/spelling.aardio；wubi/spellingTable.aardio；wubi/fonts.aardio | spelling.tar.lzma；网络 gif/otf | resources + animated GUI（后续） | 解压真实图片、版本、动画重播、缺失提示 | 旧版实现；Rust 待实现，字体/字根图未在仓库提供 |
| 虚拟键盘 | dlg/spelling.aardio；lib/wubi/table.aardio | 字根文本/图、当前编码 | GUI（后续） | 编码高亮、悬停显示单键字根 | 旧版实现；Rust 待实现 |
| 托盘、Ctrl+F2、窗口切换、设置 | main.aardio；dlg/setting.aardio；lib/config.aardio | Win32 热键、AppData 配置 | windows（后续） | 启停/冲突、前窗口恢复、持久化 | 旧版实现；Rust 待实现 |
| 超级热键 | lib/app/hotkey.aardio；README；默认入口未 import | 历史配置代码 | 不恢复默认加载 | 查运行调用链 | 历史移除：保留历史文件；替代 ImTip |
| 英文/五笔/拼音及双拼方案 | main.aardio；lib/tsfInput.aardio；lib/ui/doublePinyinMenu.aardio | TSF/注册表 | windows（后续） | 方案枚举、安装预览、临时 hive 回滚 | 旧版实现；Rust 待实现 |
| 帮助/字根资源 | dlg/help/*.aardio；lib/wubi/table.aardio | 网络 etymon/*.jpg；源码文本 | resources + GUI | 来源/许可证、版本逐项检查 | 旧版实现；Rust 待实现 |
| 多表项目导入/分类/搜索/编辑/持久化 | lib/wubi/xhyxProject.aardio；dlg/dict/flypy.aardio | txt、旧 project JSON、.flypy-manager.json | model.rs/flypy.rs/storage.rs/editor.rs/gui.rs | Python 契约差分；保存重开、源目录持久化 | Rust 12 表/158,256 条实际数据差分通过；旧 JSON 独立导入已测；分类/重码/来源/表属性已接入；0.3.0 新建空表、跨表复制/移动及显示排序状态/保存/撤销回归通过；真实点击待验 |
| #固/#删与用户合并 | xhyxProject.aardio:mergeUserTable | 用户文本副本 | flypy.rs:merge_user；gui.rs | 契约统计及逐项记录相等 | Rust 合成用户合并差分通过；UI 待验 |
| 首选/上移/下移/顶部/候选顺序 | xhyxProject.aardio:moveEntry；flypy.aardio | 稳定条目身份 | flypy.rs；gui.rs | 排序后身份保持、导出候选顺序 | Rust 自动验证通过；真实点击待验 |
| 未保存草稿提示/关闭保护/筛选恢复 | dlg/dict/flypy.aardio | 内存草稿与项目状态 | gui.rs | 应用/放弃/取消、筛选隐藏选择、冲突不清 dirty | Rust 状态逻辑测试通过；真实弹窗路径待验 |
| 大词库虚拟行与热查询 | dlg/dict/flypy.aardio:vlistview | 全内存项目 | gui.rs:show_rows，250ms 延迟 | 十万行滚动、延迟检索、不截断查询 | Rust 可见行、延迟查询及后台数据作业已实现；16万行合成前缀约8ms/重码约59ms；查询非后台，真实滚动待验 |
| ymy/hhh 短码锚点及完整编码 | xhyxProject.aardio:toWubiText；tools/flypy_contract.py | 合成项目、原始实际词库只读 | flypy.rs + lex.rs | 现有契约、lex_probe、完整编码权重 | Rust 实际数据确认 ymy→有没有、hhh→哈哈哈；自动验证通过 |
| 简繁转换 | dlg/dict/lex.aardio:createMenuItems | string.conv、当前词库 | Rust 左侧码表右键菜单；editor.rs 调用 OpenCC 词表 | 碰撞样例、预览与回退、候选/权重保留 | Rust 已接入单表后台预览和撤销；真实鼠标验收待做 |
| GB2312/词长精简、一字一码、一码一词 | dlg/dict/lex.aardio:createMenuItems、ddSimplified/ddSimplified/ddUnique；lexFile.aardio | 当前词库 | 后续词库操作模块 | 规则及碰撞样例；变更预览与回退；候选/权重保留 | 旧版有实现，Rust 待实现 |
| 重新计算权重、出简后出全、首选单字/词组 | dlg/dict/lex.aardio:1055-1167；lexFile.aardio:sort/loadWordWeight | 当前候选及词频库 | 后续显式调频操作，区别于普通编辑排序 | 未选编码权重不变；目标组与旧算法逐项比对 | 旧版有实现，运行待验；Rust 普通移动整表重算问题已在 0.2.0/0.2.1 修复，同完整编码组赋权与无关权重保留已测；原显式调频菜单待迁移 |
| 编码/重码等词库统计、分离系统短语与 z 键短语 | dlg/dict/lex.aardio:965-1023、1240；lexFile.aardio:statistics/removePhrase/removeFromSystemPhrase | 当前词库、系统短语只读快照 | phrase.rs、gui/split.rs | 主库与短语分离、文件回读、同码合并 | 分组与旧库合并自动验证通过。旧库需手动选择，通用统计功能待补 |

## 资源账本

`resources.json` 记录迁移开始时的源码基线：22 个跟踪资源、36 个网络目录版本、压缩包中 12,729 个文件。基线中网络词库 `bundled=false`、校验值 null，因为当时仓库确实没有这些文件，不能事后改写成随原仓库提供。

本轮通过公开源实际下载了全部 36 份压缩词库，解压后共 4,645,654 条有效记录。`rust/resource-cache/manifest.json` 单独记录名称、来源、路径、格式、压缩/解压 SHA-256、记录数及可用状态。便携包按允许清单复制原压缩文件，包内 `resources/manifest.json` 才标记 `bundled=true`。原始压缩包、七份字根文本和图解 tar.lzma 同样保持字节与许可文件。个人导入文件、个人配置和密钥不进入发布包。

项目导入/导出另提供完整项目 JSON，所选表或全部项目的原权重、标记、完整长码和候选顺序均保留，已完成重新导入与保存重开回归。旧候选数组 JSON 与项目 JSON 分别处理。

仍缺失：项目声明但不存在的 res 目录、按需下载字根字体、全图/单键字根图、word-weight/词频及流行词库。图解 tar 的字节已保留，但显示功能尚未实现；“资源存在”不等于“UI 已迁移”。仓库 MIT 许可证保留；网络数据及字体的独立许可仍需核对。

## 未完成项的原因与过渡方案

| 未完成能力 | 具体原因 / 下一步 | 过渡方案 |
|---|---|---|
| 真实系统安装验收与完整短语迁移 | 管理员安装/原件还原已实现，同一执行器临时目标与 ACL 恢复已测；真实 UAC/TrustedInstaller 目标/Windows 输入候选及短语协议待验或待补 | 整套安装自动合并已有用户短语并演练回滚。高级主库入口单独排除短语。开发不替换本机词库 |
| 短语、特殊数组、日期变量 | mschxudp v1/v2 是独立协议，普通 lex 不能表达；需专用解析器及变量展开差分测试 | Rust 已支持双表合并、导出及整套方案安装，真实候选与系统变量展开待验 |
| 托盘、全局热键、切换与原设置 | 已实现直通全局快捷键，原版托盘、Ctrl+F2、TSF 和注册表设置待迁移 | 使用旧版托盘、热键与设置；两程序并存 |
| 英文/五笔/拼音、双拼方案 | 方案枚举、注册表安装/撤销与 TSF 配置未迁移 | 继续旧版菜单或 Windows 输入法设置 |
| 拆字、笔顺、虚拟键盘、字根图、帮助 | tar 资源尚未建立字符/版本映射与动画播放器；网络字体/图片仍需获取及许可核对 | 保留旧版反查图解/帮助；Rust 基础文本反查可用 |
| 在线浏览、更新及词频补词 | 已实现构建期真实下载和离线目录；UI 网络状态、超时/取消/更新比对与词频资源未实施 | 旧版更新，或明确运行公开下载脚本后重新打包；不覆盖工作副本 |
| 其余旧文本变体 | 需旧解析器逐分支样例及差分；当前 UTF8/UTF16/显式 GBK 与基本文本/候选数组已验证 | 明确编码转换或在旧版导出受支持格式；原输入字节保留 |
| 完整桌面交互验收 | computer-use 服务无法启动 codex app-server（os error 3）；原生截图和逻辑测试只能证明对应范围 | 后续恢复服务并完成点击、关闭、滚动、文件选择器验收；预览版保持标识 |
| 整项目崩溃一致性 | 事务日志、校验提交点、未完成事务启动回滚及外部冲突保护已实现并自动验证；真实断电/磁盘故障待验 | 保留全部唯一备份与日志；遇到外部冲突拒绝覆盖并保留现场，提供完整快照恢复 |

最新验证证据见 `verification.md` 和 `verification.json`。完整日用迁移尚未完成。

## 0.3.0 编辑与安装结果（2026-10-12）

- 常用编辑：新建 txt/lex 表、跨表批量复制/移动、来源/原行/标记/权重保留、撤销/重做/保存重开；表头显示排序不改变候选数据，删除条目退出重码结果；无效草稿/新增在修改项目前验证整表能写出。
- 系统流程：生成计划后明确确认并请求管理员授权，校验执行器/计划/候选/原件，只允许系统 CHS lex 目标。原件与 ACL 先备份，独占写入、权限恢复、失败恢复及明确还原；输入法重新加载依赖用户注销登录。
- 临时目标：两文件安装/还原、逐文件写后故障、拒写权限下授权/恢复、外部冲突拒绝覆盖、候选缺失/项目损坏仍可还原、越界/执行器变更拒绝；真实主机未改。
- 尚未完成：实际 UAC/系统输入验收、全流程鼠标/滚动/文件选择器验收、完整系统短语转换，以及原版清洗/调频/统计/网络/图解/Windows 集成等清单剩余项。

## 第二轮评估与用户意见（2026-10-09）

用户明确优先推进「小鹤编辑 → 导出 → 系统生效」和「词库管理与编辑交互」，其余旧版能力仍全部保留在迁移范围。此前评估阶段只审查源码和更新台账；这些发现保留为历史记录，当前实施结果见文末。

### 评估时发现的问题（历史；修复状态见文末）

- `gui.rs:reorder` 每次操作重算整表权重，即使上移已经到顶也会改权重；普通 lex 首选还调用小鹤三码分组。必须分别处理小鹤与普通 lex 的候选组，保留无关编码权重，将整表调频改为独立、显式操作。
- 新增普通 lex 记录的权重为 None，而编辑器仅在 Some 时显示权重控件。需支持自动权重/指定权重，新增前先填写有效内容，不先落入 aaaa/新词条占位记录。
- 当前保存按文件依次替换，尚无跨工作文件/project.json 的恢复事务。损坏/外部修改会拒绝打开，GUI 没有脱离成功加载项目的恢复入口。需事务记录、失败注入、启动恢复、备份时间/原因/范围及恢复预览。
- 分类只出现在悬停说明，缺分类/重码筛选、完整来源列、表别名/分类编辑、批量操作、撤销/重做、候选组预览。原小鹤导出多张 txt 目前也没有一键目录导出，应恢复两行头与文件名去碰撞约定。
- GUI 的“计算词组编码”从整个项目聚合单字码，并未绑定所选码表/方案；混合五笔、郑码、小鹤可能产生不对应所选方案的结果。反查结果亦应显示来源和方案。
- 导入、解压、导出、保存、查询仍在 UI 调用链同步执行；存在大库操作停顿风险，尚未量测。可见行绘制不能证明查询/磁盘作业流畅。需任务队列、进度与安全取消，避免每帧全表扫描选中身份。
- “迁移状态”仍写网络词库本地文件缺失，与真实包内 36 份公共文件矛盾。需按 manifest 实际状态显示，区分随包、已下载、工作副本和待获取资源。

### 评估时建议的实施顺序（后经用户“ok，先做这些吧”授权）

1. 修候选/权重副作用及新增编辑流程，补同编码组、无关权重不变、无效/无操作不改文件的回归；完善工作副本与恢复事务。
2. 补小鹤分类/重码筛选、表属性、来源、候选预览、批量操作和撤销；项目数据与升级包分离，通过明确启动根目录持久复用用户数据。
3. 打通小鹤多表 txt 导出、微软候选预览、受支持/不支持项报告、lex 输出验证；长码/快符始终保留，排除需明确选择。
4. 新建 Windows 集成边界：只读目标探测、安装计划、唯一备份、临时副本回滚/故障验证先完成；再进入实际系统安装实施与独立验收。开发验证不替换本机系统词库。
5. 补在线版本浏览/下载/更新、格式选择和 GBK UI、旧清洗/调频/统计操作；并推进原版短语、反查图解、托盘、输入法/双拼等剩余能力。
6. 按实际用户操作补真实 UI 和大库性能验收，再打包；原 computer-use 阻断只影响相应验收，不能作为停止实现其余能力的理由。

本次批量操作按可逆原则先提供删除/恢复标记与固顶开关，用户可继续补充日常使用意见；不改变旧标记契约。

## 第二轮实施结果（0.2.0）

用户授权后完成评估顺序 1–4 的核心及界面接线：分类/重码/来源、别名与分类、有效新增与显式权重、普通 lex 同完整编码候选排序、批量标记与补丁撤销、多表原 txt 导出、实际候选预览、不兼容项报告、后台数据作业、备份内容校验/预览、项目损坏恢复、跨文件事务及安装副本演练。UI 渲染和状态逻辑分别验证，完整鼠标交互仍待验。

| 新补功能 | Rust 实现 | 验收与状态 |
|---|---|---|
| 分类/重码/来源、表属性、批量标记/撤销 | gui.rs；history.rs | 隐藏选择、批量往返、表顺序选择绑定、万条补丁插入/冲突原子保护测试通过；UI 待验 |
| 候选同码重排与权重 | operations.rs；gui.rs | 完整码组、无关权重不变、到顶无操作、撤销恢复权重通过；小鹤保留三码契约与长码 |
| 跨文件保存/恢复、备份预览 | transaction.rs；storage.rs；jobs.rs | 替换第1/2/3文件后中断重开回滚、外部冲突、损坏项目快照与备份校验回归通过；真实断电未验 |
| 全部小鹤 txt / 实际 lex 候选 | delivery.rs；jobs.rs；gui.rs | BOM/双头/长码/标记/重名文件、显式排除报告、既有契约差分；真实导出点击待验 |
| 安装预览/副本应用与回滚 | installation.rs；jobs.rs；gui.rs | 合成系统目标成功及应用后故障回滚通过；真实目标未写入，真实系统安装待实施 |
| 后台作业与查询 | jobs.rs；gui.rs | 导入/复制/合并/保存/导出/预览/恢复在后台；保存成功及冲突保留 dirty 已测。查询仍为延迟刷新，16万合成行8ms/59ms；滚动待验 |

尚需继续的实施顺序 5–6：在线更新、旧清洗/调频/统计、完整格式矩阵、短语协议、图解/动画/键盘/帮助、TSF/双拼/托盘/设置、真实系统安装与完整 UI 验收。新功能不构成全部旧功能已迁完。

## 0.2.1 候选优先级（2026-10-10）

用户反馈手填权重难用。本次在编辑器增加首选/提高/降低/指定第几位和组内预览，原始权重置于高级选项。`operations.rs:set_priority` 只交换当前表、当前候选组的原槽位：lex 使用完整码并自动给此组赋权，Flypy 使用已有三码规则，待导出时生成权重。其他编码的原表位置、相对顺序、权重及其他表均不修改；删除记录不参与，同组被越过的候选按移动调整。跨表排序仍由项目规则决定。

回归覆盖：无效名次/删除记录/无操作不改数据、其他编码/表/原件字节保持、保存重开权重、选择缓存和撤销、Flypy 全码/标记及无关 hhh 锚点不变。真实权重是否改变 Windows 输入候选仍需后续系统安装验收；开发不替换系统词库。UI 仅记录原生渲染与状态测试，鼠标点击全流程仍待验。
