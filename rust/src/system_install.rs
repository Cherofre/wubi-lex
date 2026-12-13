//! Explicit Windows installation with a hashed embedded elevated helper.
//! Tests use the same helper against root/test-system only, without elevation.
use crate::{
    installation::Plan,
    lex,
    storage::{Store, hash},
};
use anyhow::{Context, Result, ensure};
use std::{fs, path::Path};

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for block in bytes.chunks(3) {
        let bits = ((block[0] as u32) << 16)
            | ((block.get(1).copied().unwrap_or(0) as u32) << 8)
            | (block.get(2).copied().unwrap_or(0) as u32);
        for i in 0..4 {
            out.push(if i > block.len() {
                '='
            } else {
                ALPHABET[((bits >> (18 - i * 6)) & 63) as usize] as char
            });
        }
    }
    out
}
fn ps_string(value: &str) -> String {
    format!(
        "([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{}')))",
        base64(value.as_bytes())
    )
}
fn path_text(path: &Path) -> String {
    path.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string()
}
fn script(
    store: &Store,
    plan_path: &str,
    report: &str,
    restore: bool,
    test: bool,
    fault: usize,
) -> Result<String> {
    let path = store.resolve(plan_path)?;
    let bytes = fs::read(&path)?;
    let plan: Plan = serde_json::from_slice(&bytes)?;
    ensure!(
        plan.validate_layout().is_ok()
            && uuid::Uuid::parse_str(&plan.id).is_ok()
            && plan_path == format!("installation-sandbox/{}/plan.json", plan.id),
        "请选择有效安装计划"
    );
    ensure!(
        restore || !plan.phrase_review_required,
        "候选含需短语转换的编码；请先明确排除并重新预览"
    );
    ensure!(!plan.targets.is_empty(), "没有系统安装目标");
    ensure!(
        plan.candidate == format!("installation-sandbox/{}/candidate.lex", plan.id),
        "候选路径无效"
    );
    if !restore {
        if plan.version == 2 {
            ensure!(
                plan.project_sha256 == Some(store.saved_checksum()?),
                "方案已改变，请重新预览"
            );
            let rehearsal: serde_json::Value = serde_json::from_slice(
                &fs::read(
                    store.resolve(&format!("installation-sandbox/{}/rehearsal.json", plan.id))?,
                )
                .context("请先演练副本应用与回滚")?,
            )?;
            ensure!(
                rehearsal["rollback_verified"] == true
                    && rehearsal["simulated_failure"] == false
                    && rehearsal["plan_sha256"] == hash(&bytes),
                "请先对当前计划重新演练"
            );
        }
        let candidate = fs::read(store.resolve(&plan.candidate)?)?;
        ensure!(hash(&candidate) == plan.candidate_sha256, "候选已改变");
        let entries = lex::read(&candidate)?;
        plan.phrase_bytes(store)?;
        ensure!(
            crate::installation::phrase_codes(&entries).is_empty(),
            "安装候选仍包含需要短语转换的编码，请重新生成计划"
        );
        ensure!(plan.records == entries.len(), "安装计划记录数与候选不匹配");
    }
    Ok(format!(
        "$WubiRoot={}\n$WubiPlanPath={}\n$WubiPlanHash='{}'\n$WubiReportPath={}\n$WubiOperation='{}'\n$WubiTestRoot={}\n$WubiFaultAfter={}\n{}",
        ps_string(&path_text(&store.root)),
        ps_string(&path_text(&path)),
        hash(&bytes),
        ps_string(&path_text(&store.resolve(report)?)),
        if restore { "restore" } else { "install" },
        ps_string(&if test {
            path_text(&store.root.join("test-system"))
        } else {
            String::new()
        }),
        fault,
        include_str!("system_install.ps1")
    ))
}

#[cfg(windows)]
fn powershell() -> std::path::PathBuf {
    std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:/Windows".into())
        .join("System32/WindowsPowerShell/v1.0/powershell.exe")
}
#[cfg(windows)]
fn encoded(value: &str) -> String {
    base64(
        &value
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    )
}
#[cfg(windows)]
fn loader(path: &Path, checksum: &str) -> String {
    format!(
        "$ErrorActionPreference='Stop';[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); $b=[IO.File]::ReadAllBytes({}); $h=[Security.Cryptography.SHA256]::Create(); try{{$s=([BitConverter]::ToString($h.ComputeHash($b))).Replace('-','').ToLowerInvariant()}}finally{{$h.Dispose()}}; if($s -ne '{}'){{throw 'Installer script changed'}}; & ([scriptblock]::Create([Text.Encoding]::UTF8.GetString($b)))",
        ps_string(&path_text(path)),
        checksum
    )
}
pub struct Receipt {
    pub restored: bool,
    pub targets: usize,
    pub report: String,
}

#[cfg(windows)]
fn verify_report(response: &serde_json::Value, restore: bool, report: String) -> Result<Receipt> {
    let operation = if restore { "restore" } else { "install" };
    ensure!(
        response["success"] == true
            && response["real_installation"] == true
            && response["operation"] == operation,
        "未收到对应的系统操作成功报告，请核对 {report}"
    );
    let targets = response["targets"]
        .as_u64()
        .filter(|n| *n > 0)
        .context("报告没有已验证的文件数量")? as usize;
    Ok(Receipt {
        restored: restore,
        targets,
        report,
    })
}

/// Called only after explicit UI confirmation / CLI --confirm. No automatic installation.
pub fn run(store: &mut Store, plan_path: &str, restore: bool) -> Result<String> {
    let result = run_verified(store, plan_path, restore)?;
    Ok(format!(
        "{}成功，已校验 {} 个文件。请注销并重新登录。报告位于 {}",
        if restore { "还原" } else { "安装" },
        result.targets,
        path_text(&store.resolve(&result.report)?)
    ))
}
pub fn run_verified(store: &mut Store, plan_path: &str, restore: bool) -> Result<Receipt> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let operation_guard = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(store.resolve(".system-operation.lock")?)?;
        operation_guard
            .try_lock()
            .context("另一个安装操作正在执行")?;
        let id = uuid::Uuid::new_v4();
        let base = plan_path
            .strip_suffix("/plan.json")
            .context("安装计划路径无效")?;
        let report = format!("{base}/system-report-{id}.json");
        let helper = format!("{base}/system-helper-{id}.ps1");
        let source = script(store, plan_path, &report, restore, false, 0)?;
        let checksum = hash(source.as_bytes());
        store.export_batch(
            vec![(helper.clone(), source.into_bytes())],
            "准备已校验系统安装执行器",
        )?;
        // The elevated process reads the helper exactly once, verifies its compiled hash,
        // then executes that in-memory string. Paths/data never become shell source.
        let loader = loader(&store.resolve(&helper)?, &checksum);
        let launch = format!(
            "$ErrorActionPreference='Stop'; try{{$p=Start-Process -FilePath (Join-Path ([Environment]::GetFolderPath('Windows')) 'System32\\WindowsPowerShell\\v1.0\\powershell.exe') -ArgumentList '-NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand {}' -Verb RunAs -WindowStyle Hidden -Wait -PassThru; exit $p.ExitCode}}catch{{[Console]::Error.WriteLine($_.Exception.Message);exit 1}}",
            encoded(&loader)
        );
        let result = std::process::Command::new(powershell())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
                &encoded(&launch),
            ])
            .creation_flags(0x08000000)
            .output()?;
        let path = store.resolve(&report)?;
        ensure!(
            path.is_file(),
            "未完成管理员安装授权，或执行器未返回报告：{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let response: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        ensure!(
            result.status.success() && response["success"] == true,
            "{}；报告：{}",
            response["message"].as_str().unwrap_or("安装/还原失败"),
            path_text(&path)
        );
        verify_report(&response, restore, report)
    }
    #[cfg(not(windows))]
    {
        let _ = (store, plan_path, restore);
        anyhow::bail!("系统安装仅支持 Windows")
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::{installation, model::Entry};
    use std::os::windows::process::CommandExt;
    #[test]
    fn only_verified_real_operations_produce_receipts() {
        let mut data = serde_json::json!({"success":true,"operation":"install","real_installation":true,"targets":4});
        assert_eq!(
            verify_report(&data, false, "test".into()).unwrap().targets,
            4
        );
        assert!(verify_report(&data, true, "test".into()).is_err());
        for key in ["success", "real_installation", "targets", "operation"] {
            let mut bad = data.clone();
            bad[key] = serde_json::Value::Null;
            assert!(verify_report(&bad, false, "test".into()).is_err());
        }
        data["real_installation"] = false.into();
        assert!(verify_report(&data, false, "test".into()).is_err());
        data["real_installation"] = true.into();
        data["operation"] = "restore".into();
        assert!(verify_report(&data, true, "test".into()).unwrap().restored);
    }
    fn exercise(store: &Store, plan: &str, restore: bool, fault: usize) -> serde_json::Value {
        let report = format!(
            "installation-sandbox/{}/test-report-{}.json",
            serde_json::from_slice::<Plan>(&fs::read(store.resolve(plan).unwrap()).unwrap())
                .unwrap()
                .id,
            uuid::Uuid::new_v4()
        );
        let source = script(store, plan, &report, restore, true, fault).unwrap();
        let path = store.root.join("test-helper.ps1");
        fs::write(&path, &source).unwrap();
        let command = loader(&path, &hash(source.as_bytes()));
        let output = std::process::Command::new(powershell())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
                &encoded(&command),
            ])
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        let result = fs::read(store.resolve(&report).unwrap()).unwrap_or_else(|_| {
            panic!(
                "helper failed: {} {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
        });
        serde_json::from_slice(&result).unwrap()
    }
    #[test]
    fn scheme_rejects_divergent_user_files_stale_plans_and_tampering() {
        use crate::{
            model::Table,
            phrase::{self, Phrase},
        };
        let tmp = tempfile::tempdir().unwrap();
        let mut store = Store::open(tmp.path()).unwrap();
        store.project.tables.push(Table {
            format: "flypy".into(),
            alias: "首选字词".into(),
            relative_path: "work/a.txt".into(),
            entries: vec![Entry::new("aa", "甲"), Entry::new("zz", "短语")],
            ..Default::default()
        });
        store.project.assign_ids();
        store.save().unwrap();
        let main = [tmp.path().join("ChsWubi.lex")];
        let users = [
            tmp.path().join("ChsWubiEUDPv1.lex"),
            tmp.path().join("ChsWubiEUDPv2.lex"),
        ];
        fs::write(&main[0], lex::write(&[Entry::new("bb", "原")]).unwrap()).unwrap();
        let bytes = phrase::write(&[Phrase {
            code: "zz".into(),
            word: "旧".into(),
            position: 1,
        }])
        .unwrap();
        fs::write(&users[0], &bytes).unwrap();
        fs::write(&users[1], phrase::write(&[]).unwrap()).unwrap();
        assert!(installation::prepare_scheme(&mut store, &main, &users, true).is_err());
        assert!(installation::prepare_scheme(&mut store, &main, &[], true).is_err());
        fs::write(&users[1], &bytes).unwrap();
        let (name, plan) = installation::prepare_scheme(&mut store, &main, &users, true).unwrap();
        assert!(script(&store, &name, "report.json", false, true, 0).is_err());
        installation::exercise(&mut store, &name).unwrap();
        assert!(script(&store, &name, "report.json", false, true, 0).is_ok());
        let path = store.resolve(&plan.phrases.unwrap().candidate).unwrap();
        let valid = fs::read(&path).unwrap();
        fs::write(&path, b"changed").unwrap();
        assert!(script(&store, &name, "report.json", false, true, 0).is_err());
        fs::write(&path, valid).unwrap();
        store.project.tables[0].entries[0].word = "乙".into();
        store.save().unwrap();
        assert!(script(&store, &name, "report.json", false, true, 0).is_err());
        assert_eq!(fs::read(&users[1]).unwrap(), bytes);
    }
    #[test]
    fn scheme_installs_each_format_and_rolls_back_all_four_targets() {
        use crate::{
            model::Table,
            phrase::{self, Phrase},
        };
        for fault in [0, 3, 4] {
            let root = tempfile::tempdir().unwrap();
            let mut store = Store::open(root.path()).unwrap();
            let dir = store.root.join("test-system");
            fs::create_dir(&dir).unwrap();
            let paths = [
                dir.join("ChsWubi.lex"),
                dir.join("ChsWubiNew.lex"),
                dir.join("ChsWubiEUDPv1.lex"),
                dir.join("ChsWubiEUDPv2.lex"),
            ];
            let main = lex::write(&[Entry::new("aa", "原件")]).unwrap();
            let old = phrase::write(&[Phrase {
                code: "zz".into(),
                word: "旧词".into(),
                position: 1,
            }])
            .unwrap();
            let originals = [&main, &main, &old, &old];
            for (p, bytes) in paths.iter().zip(originals) {
                fs::write(p, bytes).unwrap();
            }
            store.project.tables.push(Table {
                relative_path: "work/a.txt".into(),
                format: "flypy".into(),
                alias: "首选字词".into(),
                entries: vec![Entry::new("aa", "首选"), Entry::new("zz", "新词")],
                ..Default::default()
            });
            store.project.assign_ids();
            store.save().unwrap();
            let (plan, data) =
                installation::prepare_scheme(&mut store, &paths[..2], &paths[2..], false).unwrap();
            assert_eq!(data.records, 1);
            assert_eq!(data.phrases.as_ref().unwrap().records, 2);
            installation::exercise(&mut store, &plan).unwrap();
            let report = exercise(&store, &plan, false, fault);
            assert_eq!(report["success"], fault == 0, "{report}");
            if fault == 0 {
                for path in &paths[..2] {
                    assert_eq!(lex::read(&fs::read(path).unwrap()).unwrap()[0].word, "首选");
                }
                for path in &paths[2..] {
                    let rows = phrase::read(&fs::read(path).unwrap()).unwrap().rows;
                    assert_eq!(rows[0].word, "新词");
                    assert_eq!(rows[1].word, "旧词");
                }
                fs::remove_file(
                    store
                        .resolve(&data.phrases.as_ref().unwrap().candidate)
                        .unwrap(),
                )
                .unwrap();
                let restore = exercise(&store, &plan, true, 0);
                assert_eq!(restore["success"], true, "{restore}");
            }
            for (p, bytes) in paths.iter().zip(originals) {
                assert_eq!(&fs::read(p).unwrap(), bytes);
            }
        }
    }
    #[test]
    fn production_helper_install_restore_failure_and_conflict_on_temporary_targets() {
        for fault in [0, 1, 2] {
            let temp = tempfile::tempdir().unwrap();
            let mut store = Store::open(temp.path()).unwrap();
            let dir = store.root.join("test-system");
            fs::create_dir(&dir).unwrap();
            let originals = [
                lex::write(&[Entry::new("aa", "原件甲")]).unwrap(),
                lex::write(&[Entry::new("bb", "原件乙")]).unwrap(),
            ];
            let paths = [dir.join("ChsWubi.lex"), dir.join("ChsWubiNew.lex")];
            for (p, b) in paths.iter().zip(&originals) {
                fs::write(p, b).unwrap();
            }
            let candidate = lex::write(&[Entry::new("cc", "新候选")]).unwrap();
            let (plan, _) = installation::prepare(&mut store, &candidate, &paths).unwrap();
            let result = exercise(&store, &plan, false, fault);
            assert_eq!(result["success"], fault == 0, "{result}");
            assert_eq!(result["real_installation"], false);
            if fault == 0 {
                for p in &paths {
                    assert_eq!(fs::read(p).unwrap(), candidate);
                }
                let external = lex::write(&[Entry::new("dd", "外部修改")]).unwrap();
                fs::write(&paths[1], &external).unwrap();
                assert_eq!(exercise(&store, &plan, true, 0)["success"], false);
                assert_eq!(fs::read(&paths[0]).unwrap(), candidate);
                assert_eq!(fs::read(&paths[1]).unwrap(), external);
                fs::write(&paths[1], &candidate).unwrap();
                let saved: Plan =
                    serde_json::from_slice(&fs::read(store.resolve(&plan).unwrap()).unwrap())
                        .unwrap();
                fs::remove_file(store.resolve(&saved.candidate).unwrap()).unwrap();
                fs::write(store.root.join("project.json"), b"corrupt project").unwrap();
                assert!(Store::open(&store.root).is_err());
                let shell = Store::system_recovery(&store.root).unwrap();
                assert_eq!(exercise(&shell, &plan, true, 0)["success"], true);
                assert_eq!(
                    fs::read(store.root.join("project.json")).unwrap(),
                    b"corrupt project"
                );
            }
            for (p, b) in paths.iter().zip(&originals) {
                assert_eq!(fs::read(p).unwrap(), *b);
            }
        }
    }
    #[test]
    fn installer_refuses_targets_outside_allowlist_and_changed_candidates() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(temp.path()).unwrap();
        let source = store.root.join("untouched.lex");
        let bytes = lex::write(&[Entry::new("aa", "原件")]).unwrap();
        fs::write(&source, &bytes).unwrap();
        let (plan, p) =
            installation::prepare(&mut store, &bytes, std::slice::from_ref(&source)).unwrap();
        assert_eq!(exercise(&store, &plan, false, 0)["success"], false);
        assert_eq!(fs::read(source).unwrap(), bytes);
        fs::write(store.resolve(&p.candidate).unwrap(), b"changed").unwrap();
        assert!(script(&store, &plan, "report.json", false, true, 0).is_err());
    }
    #[test]
    fn helper_temporarily_grants_write_and_restores_denied_acl() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(temp.path()).unwrap();
        let directory = store.root.join("test-system");
        fs::create_dir(&directory).unwrap();
        let path = directory.join("ChsWubi.lex");
        let original = lex::write(&[Entry::new("aa", "原件")]).unwrap();
        fs::write(&path, &original).unwrap();
        let setup = format!(
            "$ErrorActionPreference='Stop';$env:PSModulePath=Join-Path $PSHOME 'Modules';$p={};$a=Get-Acl -LiteralPath $p;$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User;$a.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($sid,[Security.AccessControl.FileSystemRights]::WriteData,[Security.AccessControl.AccessControlType]::Deny));Set-Acl -LiteralPath $p -AclObject $a",
            ps_string(&path_text(&path))
        );
        let result = std::process::Command::new(powershell())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
                &encoded(&setup),
            ])
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
        let candidate = lex::write(&[Entry::new("bb", "新词")]).unwrap();
        let (plan, _) =
            installation::prepare(&mut store, &candidate, std::slice::from_ref(&path)).unwrap();
        let installed = exercise(&store, &plan, false, 0);
        assert_eq!(installed["success"], true, "{installed}");
        assert_eq!(fs::read(&path).unwrap(), candidate);
        assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
        let restored = exercise(&store, &plan, true, 0);
        assert_eq!(restored["success"], true, "{restored}");
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
    }
    #[test]
    fn base64_vectors() {
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
    }
    #[test]
    fn elevated_loader_rejects_changed_helper_and_privilege_binding_compiles() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("helper.ps1");
        let source = "throw 'must not execute'";
        let command = loader(&path, &hash(source.as_bytes()));
        fs::write(&path, "throw 'changed script executed'").unwrap();
        let result = std::process::Command::new(powershell())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
                &encoded(&command),
            ])
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("Installer script changed"));
        let source = include_str!("system_install.ps1").replace("\r\n", "\n");
        let cs = source
            .split("@'\n")
            .nth(1)
            .unwrap()
            .split("\n'@")
            .next()
            .unwrap();
        let compile = format!(
            "$ErrorActionPreference='Stop';Add-Type -TypeDefinition {};if($null -eq [WubiLexPrivilege].GetMethod('Enable')){{throw 'Missing privilege binding'}}",
            ps_string(cs)
        );
        let result = std::process::Command::new(powershell())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
                &encoded(&compile),
            ])
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}
