# Rust 0.3.0 系统安装与还原

默认仅管理启动工作目录中的副本。写系统文件必须进入系统安装入口，核对计划、明确确认，并通过 Windows 管理员授权。开发验证不执行本机系统安装。

## 使用流程

1. 使用 `--root` 打开原有完整工作目录；新包的空 workspace 不应覆盖原工作目录。选择目标码表，或选择全部码表。
2. 点击“系统安装与还原”，核对范围。长码/特殊编码及需要短语转换的候选默认拒绝；若明确选择排除，会生成独立完整报告，项目保留这些条目。
3. 生成只读计划，核对候选数量、系统目标路径及原件备份。可先做副本演练，不改系统文件。
4. 点击“安装到系统（管理员）”，在最终确认里再次核对目标，然后完成 Windows 管理员授权。取消授权不会开始目标写入。
5. 完成后注销并重新登录以重新加载输入法，验证预期候选。程序不会自动注销或强行停止输入法进程。

需要还原时，使用当前计划中的还原按钮。重开程序后可通过“打开已有系统安装计划”选择 `installation-sandbox/<id>/plan.json`；原件在 `original/`，原权限在 `system-journal.json`，每次操作有唯一 `system-report-*.json`。保留整个工作目录才能完整还原。

CLI：

```text
install-preview <root> [--skip] [--exclude-phrases]
install-system <root> installation-sandbox/<id>/plan.json --confirm
restore-system <root> installation-sandbox/<id>/plan.json --confirm
```

还原不依赖候选文件存在或项目 JSON 成功加载。当前系统文件若与原件/本次候选都不同，则拒绝覆盖并保留现场；文件被占用、真实断电造成部分写入或磁盘故障可能需要后续人工恢复，不能保证所有物理故障都自动回滚。

## 实现边界

允许目标仅限实际 Windows 目录下 `InputMethod/CHS`、`System32/InputMethod/CHS`、`SysWOW64/InputMethod/CHS` 中已存在的 `ChsWubi.lex` / `ChsWubiNew.lex`。拒绝链接、重复或其他目标，不操作注册表、服务、输入语言列表或系统短语库。

执行器代码编译嵌入 exe；管理员进程只读一次生成的执行器字节，验证预期 SHA-256 后在内存执行。计划/候选/原件均校验，备份先于目标写入，文件独占写入并验证。权限受保护时仅临时获得写入能力，随后恢复原拥有者、组、DACL 与继承保护，不修改审计权限。操作使用系统互斥锁。

管理员授权使用 [Start-Process 的 RunAs 机制](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.management/start-process?view=powershell-5.1)，临时进程权限通过 [AdjustTokenPrivileges](https://learn.microsoft.com/en-us/windows/win32/api/securitybaseapi/nf-securitybaseapi-adjusttokenprivileges) 启用既有的 ownership/restore 权限；不会将该权限永久授予用户。

含 z 的编码以及符合旧版特殊键名候选条件的编码组需要独立短语协议，默认阻止真实安装。普通单字母编码正常保留。选择排除后生成 `phrase-excluded.json`；完整短语迁移尚未实现，不能将排除当作短语已安装。

## 当前验证

同一执行器和哈希加载器在一次性临时目标中通过：两文件成功安装及还原、写入第 1/2 个目标后模拟故障并恢复原件、显式拒写 DACL 下临时授权/写入/还原原权限、目标外部变化预检拒绝覆盖、计划目标越界拒绝、候选/执行器变更拒绝、候选文件丢失及项目损坏时仍可还原。P/Invoke 权限绑定编译通过；测试没有开启本机管理员权限或修改本机系统词库。

尚未验收：真实 UAC 提权、TrustedInstaller 所有的本机系统目标、实际 Windows 输入候选生效、真实断电/磁盘满及完整鼠标操作。当前 computer-use 服务启动仍报 app-server os error 3。产品继续标记迁移预览，旧版默认入口保留。
