use anyhow::{Context, Result, ensure};
use opencc_fmmseg::OpenccConfig;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};
use wubilex_rust::{
    delivery, editor, flypy, formats, history::Edit, installation, lex, storage::Store,
};
use wubilex_rust::{irime, personal};
pub enum Job {
    Github(wubilex_rust::github::Request),
    Scheme(PathBuf, Option<String>, wubilex_rust::schemes::Mode),
    Detach(String),
    SchemePreview(Option<PathBuf>),
    Shortcuts(PathBuf, PathBuf),
    Preset(PathBuf, PathBuf, String, String),
    SchemeExport,
    PersonalExport,
    MobileExport(bool),
    SyncPreview(PathBuf, bool),
    SyncApply(
        Arc<personal::Plan>,
        std::collections::BTreeMap<String, bool>,
    ),
    Import(Vec<PathBuf>, bool),
    Directory(PathBuf),
    Merge(PathBuf, bool),
    Copy(usize),
    Save,
    Reload,
    Restore(PathBuf, String),
    Export(Option<usize>, String, String, bool),
    Split(Option<usize>, Option<PathBuf>),
    WriteSplit(Arc<wubilex_rust::phrase::Split>, String, bool),
    Preview(Option<usize>),
    ConvertWords(usize, OpenccConfig),
    Installation(Option<usize>, bool, bool),
    SystemInstall(String, bool),
    Rehearse(String),
    BackupPreview(String),
}
pub enum Outcome {
    Github(wubilex_rust::github::Response),
    Switched(Option<String>),
    Preset(String, PathBuf),
    Shortcuts(wubilex_rust::shortcuts::Plan),
    SyncPreview(Arc<personal::Plan>),
    Changed(String),
    Saved(usize),
    Reloaded,
    BackupPreview(wubilex_rust::storage::BackupPreview),
    Exported(String),
    Installed(wubilex_rust::system_install::Receipt),
    Shared(&'static str, String, String),
    Split(Arc<wubilex_rust::phrase::Split>, Option<usize>),
    Preview(delivery::Preview),
    WordConversion(String, Vec<Edit>),
    Installation(String, Box<installation::Plan>),
}
pub struct Finished {
    pub store: Option<Store>,
    pub result: Result<Outcome>,
}
pub struct Worker {
    pub system_operation: Option<bool>,
    pub receiver: mpsc::Receiver<Finished>,
    pub cancel: Arc<AtomicBool>,
    pub progress: Arc<Mutex<String>>,
}
pub fn start(store: Option<Store>, root: PathBuf, job: Job, ctx: eframe::egui::Context) -> Worker {
    let system_operation = match &job {
        Job::SystemInstall(_, restore) => Some(*restore),
        _ => None,
    };
    let (tx, receiver) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let progress = Arc::new(Mutex::new("准备作业".into()));
    let stop = cancel.clone();
    let status = progress.clone();
    std::thread::spawn(move || {
        let mut store = store;
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Outcome> {
                ensure!(!stop.load(Ordering::Relaxed), "已取消");
                if let Job::SystemInstall(path, true) = &job
                    && store.is_none()
                {
                    let mut shell = Store::system_recovery(&root)?;
                    return Ok(Outcome::Installed(wubilex_rust::system_install::run_verified(
                        &mut shell, path, true,
                    )?));
                }
                if let Job::Restore(path, b) = &job
                    && store.is_none()
                {
                    store = Some(Store::recover_snapshot(path, b)?);
                    return Ok(Outcome::Reloaded);
                }
                if matches!(job, Job::Reload) {
                    *status.lock().unwrap() = "打开项目与检查恢复日志".into();
                    store = Some(Store::open(&root)?);
                    return Ok(Outcome::Reloaded);
                }
                if let Job::BackupPreview(path) = &job {
                    return Ok(Outcome::BackupPreview(Store::inspect_backup(&root, path)?));
                }
                let s = store
                    .as_mut()
                    .ok_or_else(|| anyhow::anyhow!("项目无法打开；请选择完整快照恢复"))?;
                match job {
                    Job::Github(req) => {
                        *status.lock().unwrap()="正在核对 GitHub 私有仓库和方案版本…".into();
                        Ok(Outcome::Github(wubilex_rust::github::run(s,req,&stop)?))
                    }
                    Job::Scheme(home, name, mode) => {
                        *status.lock().unwrap() = "打开独立方案".into();
                        let next = wubilex_rust::schemes::switch(s, &home, name.as_deref(), mode)?;
                        *s = next;
                        Ok(Outcome::Switched(name))
                    }
                    Job::Detach(path) => {
                        *status.lock().unwrap() = "备份方案并移出分表".into();
                        s.detach_tables(&[path])?;
                        Ok(Outcome::Reloaded)
                    }
                    Job::Preset(home,resources,relative,name) => {
                        *status.lock().unwrap() = format!("获取并校验预设 {name}");
                        let path=wubilex_rust::presets::get(&home,&resources,&relative)?;
                        ensure!(!stop.load(Ordering::Relaxed), "已取消导入");
                        Ok(Outcome::Preset(name,path))
                    }
                    Job::Shortcuts(home,resources) => {
                        *status.lock().unwrap()="获取并校验小鹤音形小词库".into();
                        let path=wubilex_rust::presets::get(&home,&resources,wubilex_rust::presets::FLYPY)?;
                        ensure!(!stop.load(Ordering::Relaxed), "已取消校正");
                        *status.lock().unwrap() = "正在核对小鹤三码首选".into();
                        Ok(Outcome::Shortcuts(wubilex_rust::shortcuts::preview(&s.project, &path)?))
                    }
                    Job::SchemePreview(home) => {
                        *status.lock().unwrap() =
                            "合并全部分表和旧短语，备份安装目标并演练回滚".into();
                        let (path, plan) = installation::prepare_with_history(
                            s,
                            &installation::windows_targets(),
                            &installation::user_phrase_targets()?,
                            true,
                            home.as_deref(),
                        )?;
                        ensure!(!stop.load(Ordering::Relaxed), "已取消预览");
                        installation::exercise(s, &path)?;
                        Ok(Outcome::Installation(path, Box::new(plan)))
                    }
                    Job::SchemeExport=>{
                        *status.lock().unwrap()="导出全部分表、排序和个人改动".into();
                        Ok(Outcome::Shared("整套方案已导出","把这个 JSON 文件传到另一台电脑，进入「码表编辑 → 添加方案 → 从文件导入」。打开新方案后，单独安装到那台电脑的微软五笔。".into(),personal::export_scheme(s)?))
                    }
                    Job::PersonalExport => {
                        s.saved_checksum()?;
                        Ok(Outcome::Shared("个人改动已导出","在另一台电脑打开同一套方案，进入「备份与同步 → 预览合并」，核对冲突后应用并保存。".into(),personal::export(s)?))
                    }
                    Job::MobileExport(full) => {
                        s.saved_checksum()?;
                        let report=irime::export(s,full)?;
                        Ok(Outcome::Shared(if full{"iRime 完整词表已生成"}else{"iRime 个人词表已生成"},
                            format!("{}\n请先备份手机旧词表，再把 flypy_top.txt 和 flypy_user.txt 传到手机方案同名位置并重新部署。空表也会覆盖旧文件，请核对后再替换。",report.summary()),irime::folder(full).into()))
                    }
                    Job::SyncPreview(path, mobile) => {
                        let data = if mobile {
                            irime::seed(&s.project, &path)?
                        } else {
                            personal::decode(&std::fs::read(path)?)?
                        };
                        let plan = personal::plan(&s.project, data)?;
                        ensure!(!stop.load(Ordering::Relaxed), "已取消预览");
                        Ok(Outcome::SyncPreview(Arc::new(plan)))
                    }
                    Job::SyncApply(plan, choices) => {
                        let mut next = s.project.clone();
                        plan.apply(&mut next, &choices)?;
                        ensure!(!stop.load(Ordering::Relaxed), "已取消合并");
                        if next == s.project {
                            return Ok(Outcome::Exported("已是最新，没有改动".into()));
                        }
                        s.project = next;
                        Ok(Outcome::Changed(
                            "已合并到工作副本。请检查后保存，或重新加载放弃本次合并".into(),
                        ))
                    }
                    Job::BackupPreview(_) => unreachable!(),
                    Job::Import(paths, gbk) => {
                        let before = s.project.clone();
                        let result = (|| -> Result<()> {
                            for (i, p) in paths.iter().enumerate() {
                                ensure!(!stop.load(Ordering::Relaxed), "已取消导入，项目保持原样");
                                *status.lock().unwrap() = format!("导入 {}/{}", i + 1, paths.len());
                                let raw = std::fs::read(p)?;
                                let is_project = formats::decode(&raw)
                                    .ok()
                                    .and_then(|s| {
                                        serde_json::from_str::<serde_json::Value>(&s).ok()
                                    })
                                    .is_some_and(|v| v.is_object() && v.get("tables").is_some());
                                if is_project {
                                    s.import_aardio_project(p)?;
                                } else {
                                    s.import_file_encoded(p, gbk)?;
                                }
                            }
                            ensure!(!stop.load(Ordering::Relaxed), "已取消导入，项目保持原样");
                            Ok(())
                        })();
                        if let Err(e) = result {
                            s.project = before;
                            return Err(e);
                        }
                        Ok(Outcome::Changed(format!(
                            "已导入 {} 张独立工作表",
                            s.project.tables.len() - before.tables.len()
                        )))
                    }
                    Job::Directory(p) => {
                        *status.lock().unwrap() = "读取小鹤项目".into();
                        let before = s.project.clone();
                        let n = s.import_directory(&p)?;
                        if stop.load(Ordering::Relaxed) {
                            s.project = before;
                            anyhow::bail!("已取消导入");
                        }
                        Ok(Outcome::Changed(format!("已导入 {n} 张小鹤表")))
                    }
                    Job::Merge(p, gbk) => {
                        *status.lock().unwrap() = "合并用户标记与候选".into();
                        let mut table =
                            formats::read_encoded(&std::fs::read(&p)?, &p.to_string_lossy(), gbk)?;
                        table.source_path = p.to_string_lossy().into_owned();
                        ensure!(table.format == "flypy", "请选择小鹤用户表");
                        ensure!(!stop.load(Ordering::Relaxed), "已取消");
                        let st = flypy::merge_user(&mut s.project, &table)?;
                        Ok(Outcome::Changed(format!(
                            "新增 {} / 更新 {} / 删除 {} / 固顶 {}",
                            st.added, st.updated, st.deleted, st.fixed
                        )))
                    }
                    Job::Copy(i) => {
                        s.copy_table(i)?;
                        Ok(Outcome::Changed("副本已创建，写入目标独立".into()))
                    }
                    Job::Save => {
                        *status.lock().unwrap() = "验证、备份并提交项目；提交阶段不强行中断".into();
                        Ok(Outcome::Saved(s.save()?.len()))
                    }
                    Job::Reload => {
                        *status.lock().unwrap() = "打开项目与检查恢复日志".into();
                        store = Some(Store::open(&root)?);
                        Ok(Outcome::Reloaded)
                    }
                    Job::Restore(_, b) => {
                        *status.lock().unwrap() = "恢复前备份并验证快照".into();
                        s.restore(&b)?;
                        Ok(Outcome::Reloaded)
                    }
                    Job::Export(selected, format, name, skip) => {
                        *status.lock().unwrap() = "准备全部导出与字段校验".into();
                        let files = delivery::prepare(&s.project, selected, &format, &name, skip)?;
                        let n = files.len();
                        ensure!(!stop.load(Ordering::Relaxed), "已取消导出");
                        *status.lock().unwrap() = "备份并提交导出".into();
                        s.export_batch(files, "导出码表")?;
                        Ok(Outcome::Exported(format!(
                            "已导出 {n} 个文件到 exports/{name}"
                        )))
                    }
                    Job::Split(selected, source) => {
                        *status.lock().unwrap() = "核对主词库、短语和同码冲突".into();
                        let split =
                            delivery::preview_split(&s.project, selected, source.as_deref())?;
                        ensure!(!stop.load(Ordering::Relaxed), "已取消分库预览");
                        Ok(Outcome::Split(Arc::new(split), selected))
                    }
                    Job::WriteSplit(split, name, skip) => {
                        *status.lock().unwrap() = "校验并提交主词库、短语文件和报告".into();
                        ensure!(!stop.load(Ordering::Relaxed), "已取消分库导出");
                        delivery::export_split(s, &split, &name, skip)?;
                        Ok(Outcome::Exported(format!(
                            "已导出到 exports/{name}，主词库 {} 条，短语 {} 条",
                            split.main.len(),
                            split.phrases.len()
                        )))
                    }
                    Job::Preview(selected) => {
                        *status.lock().unwrap() = "生成实际 lex 候选与权重预览".into();
                        let p = delivery::preview(&s.project, selected)?;
                        ensure!(!stop.load(Ordering::Relaxed), "已取消预览");
                        Ok(Outcome::Preview(p))
                    }
                    Job::ConvertWords(index, config) => {
                        *status.lock().unwrap() = "准备简繁转换预览".into();
                        let table = s.project.tables.get(index).context("码表已不存在")?;
                        let edits = editor::convert_words(table, config, || {
                            ensure!(!stop.load(Ordering::Relaxed), "已取消简繁转换预览");
                            Ok(())
                        })?;
                        Ok(Outcome::WordConversion(table.alias.clone(), edits))
                    }
                    Job::Installation(selected, skip, exclude_phrases) => {
                        *status.lock().unwrap() = "只读探测系统码表与准备备份".into();
                        let p = delivery::preview(&s.project, selected)?;
                        ensure!(
                            p.excluded.is_empty() || skip,
                            "存在 {} 条不支持编码或直通宏；请先预览并明确排除",
                            p.excluded.len()
                        );
                        ensure!(!stop.load(Ordering::Relaxed), "已取消");
                        let bytes = lex::write(&p.entries)?;
                        let (path, plan) = installation::prepare_supported(
                            s,
                            &bytes,
                            &installation::windows_targets(),
                            exclude_phrases,
                        )?;
                        if !p.excluded.is_empty() {
                            s.export_batch(
                                vec![(
                                    format!("installation-sandbox/{}/incompatible.json", plan.id),
                                    serde_json::to_vec_pretty(&p.excluded)?,
                                )],
                                "安装预览不兼容项报告",
                            )?;
                        }
                        Ok(Outcome::Installation(path, Box::new(plan)))
                    }
                    Job::Rehearse(p) => {
                        *status.lock().unwrap() = "仅演练副本应用、备份与回滚".into();
                        let report = installation::exercise(s, &p)?;
                        Ok(Outcome::Exported(format!("演练已通过，报告：{report}")))
                    }
                    Job::SystemInstall(path, restore) => {
                        ensure!(!stop.load(Ordering::Relaxed), "已取消");
                        *status.lock().unwrap() =
                            "等待管理员授权并执行系统词库备份、写入与权限恢复；执行期间不强行中断"
                                .into();
                        Ok(Outcome::Installed(wubilex_rust::system_install::run_verified(
                            s, &path, restore,
                        )?))
                    }
                }
            }))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("后台任务异常；保留当前数据和恢复日志")));
        let _ = tx.send(Finished { store, result });
        ctx.request_repaint();
    });
    Worker {
        system_operation,
        receiver,
        cancel,
        progress,
    }
}
