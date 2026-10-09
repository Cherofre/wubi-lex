# WubiLex Rust 迁移预览 0.1.0

这是与 Aardio 旧版并存的迁移预览，尚未完成全部 WubiLex 能力与日用交互验收。默认旧版启动入口未变。

## 运行

双击包中的 `启动Rust预览.cmd`。程序使用包内空白 `workspace/`，在“原有词库”选择真实公共版本后导入工作副本，也可导入自己的小鹤目录/文本、lex、CSV、JSON、LZMA。默认使用 Windows 系统中文字体，不复制字体文件。

`WubiLex-Rust.exe --root "D:\我的词库工作目录"` 可指定独立根目录。移动整个工作目录后从新路径启动即可。原件字节保存在 `baselines/`；`work/` 是独立可编辑副本；`exports/` 为输出；`backups/` 为唯一备份；`project.json` 保存项目状态。文件实际路径必须在根目录内，链接/越界路径被拒绝。选择导入文件时只读输入源。

## 已实现及限制

- 多文件/小鹤目录导入，码表分类/选择、前缀或包含搜索、虚拟列表；250ms 热查询。
- 词条编辑、添加、删除标记、固顶标记、权重、候选排序、首选、上下移动、顶部、独立码表复制。
- 保存预览、未应用草稿保护、关闭保护、项目持久化；筛选保留稳定词条身份。
- `.lex` 严格读写，UTF-8 BOM 小鹤两行头、UTF-16 文本、候选数组 CSV/JSON、LZMA。
- 原版 36 个公共词库版本随包提供，每个有来源 URL、压缩及解压后 SHA-256，原始顺序/词条/权重回归验证。字根/拆分资源按原样保存。
- 用户词库合并、#删/#固、ymy→有没有、hhh→哈哈哈 短码锚点与完整编码。
- “完整项目 JSON”导出所选表或全部项目，保留权重、长码、标记、分类和候选顺序，可在新工作目录再次导入。
- 反查和五笔/郑码/表形码基础造词、用户给定词列表补空码。

CSV/JSON 使用旧版 `[编码,候选1,候选2,...]`，没有权重/标记字段；为防数据丢失，含这些字段时拒绝导出，请使用 lex/小鹤文本/项目 JSON。旧 GBK 文件目前需先在外部以明确编码转换；Rust 解码工具已有单元测试，UI 编码选择尚未接入。不支持的文本变体会报错，原件保留。

普通小鹤 txt 不含微软权重字段，含权重的 lex 转小鹤 txt 会被拒绝。CSV/JSON/普通五笔文本无法表示完整小鹤长码，需用小鹤原格式保存。百分号字面文本与旧转义冲突、词前码后的纯字母词条有歧义时同样拒绝，避免导出后再导入悄悄改词。

微软 lex 只能表达 1-4 位小写字母编码。原小鹤项目的特殊编码保留在项目和文本中；CLI 导出会生成 `exports/incompatible.json`，记录未进入 lex 的条目。GUI 默认拒绝含非法编码的 lex 导出；明确勾选排除选项后另存报告，不会悄悄删除它们。

本版尚无 Windows 系统安装、短语二进制/特殊数组、网络更新、拆字/笔顺动画显示、字根图/虚拟键盘、托盘/全局热键、输入法与双拼切换。请继续使用旧版对应功能；完整迁移进度及替代方案见 `docs/features.md`。可从“导入码表文件”导入旧 Aardio 项目 JSON，保留项目内未写回 txt 的内容与顺序，写入独立工作文件。原始导入目录另存为项目 source_root。

## 构建、验证与打包

开发需要 Windows MSVC Rust 工具链（Rust 1.88+）和 Python 3.12+。在仓库根目录运行：

```powershell
cargo test --locked --manifest-path rust\Cargo.toml
cargo clippy --locked --manifest-path rust\Cargo.toml --all-targets -- -D warnings
python -B -m unittest discover -s tests
python -B -m tools.migration_inventory
python -B -m tools.fetch_original_resources
python -B -m tools.verify_rust --corpus rust\resource-cache
python -B -m tools.package_rust
```

依赖使用 Cargo.lock 锁定。如网络需要代理，对当前终端设置 `CARGO_HTTP_PROXY`，不要把个人代理或凭据写入仓库。打包脚本创建新的 dist 目录，不删除现有目录，只复制允许清单资源、exe、说明与许可证，绝不复制个人工作目录或 AppData 配置。

UI 渲染截图（使用合成测试工作目录）可执行：

```powershell
rust\target\debug\WubiLex-Rust.exe --root "临时工作目录" --resources rust\resource-cache --capture "截图.png"
```

截图证明窗口与中文布局渲染，不能代替导入/编辑/关闭等交互验收。保存为每个工作文件提供原子替换，跨多个文件的整个项目保存尚无事务日志；中途磁盘故障需保留备份并恢复，详见验收报告。

## 资源许可

保留原仓库 MIT LICENSE 与下载来源。服务器未给每个词库单独声明许可证，来源及待核对信息在资源 manifest 中；自用预览不应被误标为已经完成公开分发许可审核。第三方 Rust 依赖许可文件位于 `licenses/`。个人词库、配置、密钥不在发布清单中。
