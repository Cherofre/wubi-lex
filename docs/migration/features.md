# 功能迁移对照清单

状态规则：`旧版已实现/待验` 表示源码存在；`历史移除` 表示默认运行链不存在；`Rust 待实现`、`自动验证`、`UI 验证`独立记录。未运行的验收不能记为通过。

| 原功能 | 原源码位置 | 依赖资源 | Rust 位置/计划 | 验收方法 | 当前状态 |
|---|---|---|---|---|---|
| 86/98/091/092/新世纪/小鹤/郑码/表形码多版本目录 | lib/app/lexNetContents.aardio:getTable；dlg/dict/lex.aardio | 36 个真实公共下载文件；名称和版本源自源码目录 | gui.rs 原有词库；resources/manifest.json | 下载解压哈希、名称、记录数、选择导入 | Rust 36 份真实词库已下载并验证；离线目录与导入已实现；点击验收待做 |
| 本地/网络浏览、下载、更新 | lib/app/lexContents.aardio；lexNetContents.aardio | HTTP index.json、lex.lzma、AppData 工作词库 | storage.rs；gui.rs；tools/fetch_original_resources.py | 下载解压校验，离线错误，工作副本 | 本地导入和浏览已实现；构建下载已验证；GUI 在线更新待实现 |
| 复制独立 .lex 文件 | lib/app/lexContents.aardio:copyByIndex；dlg/dict/lex.aardio | 原 .lex | storage.rs:copy_table；gui.rs | 编辑副本后原件 SHA 不变，写入路径不同 | Rust 自动验证通过；真实点击待验 |
| .lex 读写、候选、权重、编辑 | lib/wubi/lexFile.aardio:addFile/saveLex；dlg/dict/wordWeight.aardio | imscwubi 文件、word-weight.lzma | lex.rs；gui.rs 编辑器 | lex_probe 逐条解析，顺序/0权重/重复/非BMP/坏文件 | Rust 36 库 4,645,654 条往返通过；编辑逻辑已测；额外权重库未提供，UI 待验 |
| 系统安装与恢复 | lib/tsfUtil.aardio；dlg/dict/lex.aardio | System32/SysWOW64 IME 文件、ACL/TSF | windows（后续） | 临时根目录预览、备份、替换、回滚；不改本机 | 旧版实现；Rust 待实现，需独立 Windows 安装器权限边界 |
| 短语、特殊字符数组与多行文本 | lib/wubi/phrase.aardio；dlg/dict/phrase.aardio | mschxudp v1/v2、日期变量 | phrase（后续） | 二进制/文本往返、$[]、次序、UTF16 | 旧版实现；Rust 待实现，不能仅当普通 .lex |
| 智能造词、空码补词、郑码/表形码算法 | lib/wubi/lexFile.aardio:combine/combineZhengma/combineBxm；dlg/dict/lex.aardio | 单字全码、词频/流行词来源 | algorithms.rs；gui.rs 反查 | 2/3/4+字词，缺字、非空码不写 | Rust 基础算法和给定词列表补空码自动验证；在线词频/智能筛选尚未迁移 |
| 文本方向、一行多码/多词、CSV、JSON、LZMA | lib/wubi/lexFile.aardio:addText/getTableData；lib/app/lexContents.aardio:addFile | UTF16/UTF8/旧编码 | formats.rs；gui.rs 导入/导出 | 格式矩阵、百分号空白转义、权重往返 | Rust 基本方向、多码/多词、CSV/JSON/LZMA、UTF16 已测；极点/YAML/INI 全变体、反向带权重待补；GBK UI 选择待接入 |
| 单字/词组反查 | dlg/spelling.aardio；lexFile.aardio:spelling | 当前 .lex | algorithms.rs；gui.rs | 合成单字/词组查码；逐词对照旧版 | Rust 基础实现与算法测试通过；全部旧版反查选项与真实交互待验 |
| 拆字图解、笔顺动画、单键字根图 | dlg/spelling.aardio；wubi/spellingTable.aardio；wubi/fonts.aardio | spelling.tar.lzma；网络 gif/otf | resources + animated GUI（后续） | 解压真实图片、版本、动画重播、缺失提示 | 旧版实现；Rust 待实现，字体/字根图未在仓库提供 |
| 虚拟键盘 | dlg/spelling.aardio；lib/wubi/table.aardio | 字根文本/图、当前编码 | GUI（后续） | 编码高亮、悬停显示单键字根 | 旧版实现；Rust 待实现 |
| 托盘、Ctrl+F2、窗口切换、设置 | main.aardio；dlg/setting.aardio；lib/config.aardio | Win32 热键、AppData 配置 | windows（后续） | 启停/冲突、前窗口恢复、持久化 | 旧版实现；Rust 待实现 |
| 超级热键 | lib/app/hotkey.aardio；README；默认入口未 import | 历史配置代码 | 不恢复默认加载 | 查运行调用链 | 历史移除：保留历史文件；替代 ImTip |
| 英文/五笔/拼音及双拼方案 | main.aardio；lib/tsfInput.aardio；lib/ui/doublePinyinMenu.aardio | TSF/注册表 | windows（后续） | 方案枚举、安装预览、临时 hive 回滚 | 旧版实现；Rust 待实现 |
| 帮助/字根资源 | dlg/help/*.aardio；lib/wubi/table.aardio | 网络 etymon/*.jpg；源码文本 | resources + GUI | 来源/许可证、版本逐项检查 | 旧版实现；Rust 待实现 |
| 多表项目导入/分类/搜索/编辑/持久化 | lib/wubi/xhyxProject.aardio；dlg/dict/flypy.aardio | txt、旧 project JSON、.flypy-manager.json | model.rs/flypy.rs/storage.rs/gui.rs | Python 契约差分；保存重开、源目录持久化 | Rust 12 表/158,256 条实际数据差分通过；旧 JSON 独立导入已测；分类单独筛选及全部旧排序选项待补 |
| #固/#删与用户合并 | xhyxProject.aardio:mergeUserTable | 用户文本副本 | flypy.rs:merge_user；gui.rs | 契约统计及逐项记录相等 | Rust 合成用户合并差分通过；UI 待验 |
| 首选/上移/下移/顶部/候选顺序 | xhyxProject.aardio:moveEntry；flypy.aardio | 稳定条目身份 | flypy.rs；gui.rs | 排序后身份保持、导出候选顺序 | Rust 自动验证通过；真实点击待验 |
| 未保存草稿提示/关闭保护/筛选恢复 | dlg/dict/flypy.aardio | 内存草稿与项目状态 | gui.rs | 应用/放弃/取消、筛选隐藏选择、冲突不清 dirty | Rust 状态逻辑测试通过；真实弹窗路径待验 |
| 大词库虚拟行与热查询 | dlg/dict/flypy.aardio:vlistview | 全内存项目 | gui.rs:show_rows，250ms 延迟 | 十万行滚动、延迟检索、不截断查询 | Rust 可见行绘制与缓存已实现；真实滚动性能未验 |
| ymy/hhh 短码锚点及完整编码 | xhyxProject.aardio:toWubiText；tools/flypy_contract.py | 合成项目、原始实际词库只读 | flypy.rs + lex.rs | 现有契约、lex_probe、完整编码权重 | Rust 实际数据确认 ymy→有没有、hhh→哈哈哈；自动验证通过 |

## 资源账本

`resources.json` 记录迁移开始时的源码基线：22 个跟踪资源、36 个网络目录版本、压缩包中 12,729 个文件。基线中网络词库 `bundled=false`、校验值 null，因为当时仓库确实没有这些文件，不能事后改写成随原仓库提供。

本轮通过公开源实际下载了全部 36 份压缩词库，解压后共 4,645,654 条有效记录。`rust/resource-cache/manifest.json` 单独记录名称、来源、路径、格式、压缩/解压 SHA-256、记录数及可用状态。便携包按允许清单复制原压缩文件，包内 `resources/manifest.json` 才标记 `bundled=true`。原始压缩包、七份字根文本和图解 tar.lzma 同样保持字节与许可文件。个人导入文件、个人配置和密钥不进入发布包。

项目导入/导出另提供完整项目 JSON，所选表或全部项目的原权重、标记、完整长码和候选顺序均保留，已完成重新导入与保存重开回归。旧候选数组 JSON 与项目 JSON 分别处理。

仍缺失：项目声明但不存在的 res 目录、按需下载字根字体、全图/单键字根图、word-weight/词频及流行词库。图解 tar 的字节已保留，但显示功能尚未实现；“资源存在”不等于“UI 已迁移”。仓库 MIT 许可证保留；网络数据及字体的独立许可仍需核对。

## 未完成项的原因与过渡方案

| 未完成能力 | 具体原因 / 下一步 | 过渡方案 |
|---|---|---|
| 系统码表安装、备份恢复 | ACL、重定向及 TSF 生命周期尚未迁移；先做受限安装计划与临时副本回滚验证，再实现权限提升边界 | 继续旧版安装流程；Rust 仅导出 lex，本轮不替换系统词库 |
| 短语、特殊数组、日期变量 | mschxudp v1/v2 是独立协议，普通 lex 不能表达；需专用解析器及变量展开差分测试 | 保留旧短语编辑器；不在 Rust 放无效入口 |
| 托盘、全局热键、切换与原设置 | Win32/TSF/注册表集成尚未实施，现有 Ctrl+S 只是窗口内快捷键 | 使用旧版托盘、热键与设置；两程序并存 |
| 英文/五笔/拼音、双拼方案 | 方案枚举、注册表安装/撤销与 TSF 配置未迁移 | 继续旧版菜单或 Windows 输入法设置 |
| 拆字、笔顺、虚拟键盘、字根图、帮助 | tar 资源尚未建立字符/版本映射与动画播放器；网络字体/图片仍需获取及许可核对 | 保留旧版反查图解/帮助；Rust 基础文本反查可用 |
| 在线浏览、更新及词频补词 | 已实现构建期真实下载和离线目录；UI 网络状态、超时/取消/更新比对与词频资源未实施 | 旧版更新，或明确运行公开下载脚本后重新打包；不覆盖工作副本 |
| 其余旧文本变体、GBK 选择 | 需旧解析器逐分支样例及差分；当前 UTF8/UTF16 与基本文本/候选数组已验证 | 明确编码转换或在旧版导出受支持格式；原输入字节保留 |
| 完整桌面交互验收 | computer-use 服务无法启动 codex app-server（os error 3）；原生截图和逻辑测试只能证明对应范围 | 后续恢复服务并完成点击、关闭、滚动、文件选择器验收；预览版保持标识 |
| 整项目崩溃一致性 | 单文件校验/备份/原子替换已实现，跨文件事务日志未实施 | 保留唯一备份，发生中途 I/O 故障时恢复快照；后续补事务恢复 |

最新验证证据见 `verification.md` 和 `verification.json`。完整日用迁移尚未完成。
