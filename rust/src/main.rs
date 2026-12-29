#![cfg_attr(windows, windows_subsystem = "windows")]
mod gui;
mod jobs;
use anyhow::{Context, Result};
use std::{fs, path::PathBuf};
use wubilex_rust::{delivery, flypy, formats, installation, lex, model::Project, storage::Store};
fn main() {
    if let Err(err) = run() {
        eprintln!("{err:#}");
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("github-compare") => {
            use wubilex_rust::github::{self, Request, Response};
            anyhow::ensure!(args.len() == 3, "github-compare <root> <owner/repo>");
            let mut store = Store::open(&PathBuf::from(&args[1]))?;
            if let Response::Reviewed(v) = github::run(
                &mut store,
                Request::Compare(args[2].clone()),
                &std::sync::atomic::AtomicBool::new(false),
            )? {
                println!("main={} status={:?}", v.tip, v.status);
            }
        }
        Some("phrase-probe") => {
            let file = args
                .get(1)
                .context("phrase-probe <phrases.lex|phrases.txt>")?;
            let data = wubilex_rust::phrase::read_input(&fs::read(file)?)?;
            println!("{}", serde_json::to_string_pretty(&data.rows)?);
        }
        Some("probe") => {
            let file = args.get(1).context("probe <file.lex>")?;
            println!(
                "{}",
                serde_json::to_string_pretty(&lex::read(&fs::read(file)?)?)?
            );
        }
        Some("convert") => {
            anyhow::ensure!(
                args.len() == 5,
                "convert <input> <workspace-root> <output-name> <format>"
            );
            let t = formats::read(&fs::read(&args[1])?, &args[1])?;
            if matches!(args[4].as_str(), "lex" | "lzma") {
                anyhow::ensure!(
                    !t.entries
                        .iter()
                        .any(|e| !e.deleted && wubilex_rust::direct::is_macro(&e.word)),
                    "检测到小鹤宏，请使用项目导出并确认排除"
                );
            }
            let mut store = Store::open(&PathBuf::from(&args[2]))?;
            store.export(
                &format!("exports/{}", args[3]),
                &formats::write(&t, &args[4])?,
            )?;
        }
        Some("flypy-export") => {
            anyhow::ensure!(
                args.len() >= 3,
                "flypy-export <input-directory> <workspace-root> [user.txt]"
            );
            let root = PathBuf::from(&args[2]);
            anyhow::ensure!(
                !root.try_exists()? || fs::read_dir(&root)?.next().is_none(),
                "请为 flypy-export 指定新工作目录，已有项目请使用 deliver"
            );
            let mut store = Store::open(&root)?;
            store.import_directory(&PathBuf::from(&args[1]))?;
            if let Some(user) = args.get(3) {
                let t = formats::read(&fs::read(user)?, user)?;
                println!(
                    "{}",
                    serde_json::to_string(&flypy::merge_user(&mut store.project, &t)?)?
                );
            }
            let output = wubilex_rust::ranking::build(&store.project, None)?;
            let excluded = output.excluded;
            let files = vec![
                (
                    "exports/preview.txt".into(),
                    flypy::to_wubi_text(&store.project).into_bytes(),
                ),
                (
                    "exports/incompatible.json".into(),
                    serde_json::to_vec_pretty(&excluded)?,
                ),
                ("exports/xhyx.lex".into(), lex::write(&output.entries)?),
            ];
            store.export_batch(files, "小鹤合并导出")?;
            println!(
                "excluded_from_lex={} (retained in project/preview and exports/incompatible.json)",
                excluded.len()
            );
            store.save()?;
            println!(
                "tables={} entries={}",
                store.project.tables.len(),
                store
                    .project
                    .tables
                    .iter()
                    .map(|t| t.entries.len())
                    .sum::<usize>()
            );
        }
        Some(
            "scheme-export" | "personal-export" | "personal-preview" | "personal-merge"
            | "irime-export" | "irime-preview" | "irime-import",
        ) => {
            use wubilex_rust::{irime, personal};
            let command = args[0].as_str();
            let mut store = Store::open(&PathBuf::from(args.get(1).context("缺少工作根目录")?))?;
            match command {
                "scheme-export" => println!("{}", personal::export_scheme(&mut store)?),
                "personal-export" => println!("{}", personal::export(&mut store)?),
                "irime-export" => {
                    anyhow::ensure!(
                        args.len() == 2 || (args.len() == 3 && args[2] == "--full"),
                        "irime-export <root> [--full]"
                    );
                    println!(
                        "{}",
                        serde_json::to_string(&irime::export(&mut store, args.len() == 3)?)?
                    );
                }
                _ => {
                    let path = PathBuf::from(args.get(2).context("缺少个人 JSON 或旧 iRime 目录")?);
                    let profile = if command.starts_with("irime") {
                        irime::seed(&store.project, &path)?
                    } else {
                        personal::decode(&fs::read(path)?)?
                    };
                    let plan = personal::plan(&store.project, profile)?;
                    let conflicts: Vec<_> = plan
                        .conflicts
                        .iter()
                        .map(|key| {
                            serde_json::json!({
                                "key":key,
                                "local":store.project.personal[key].value,
                                "incoming":plan.incoming[key].value
                            })
                        })
                        .collect();
                    println!(
                        "{}",
                        serde_json::json!({"changes":plan.accepted.len(),"conflicts":conflicts,"unchanged":plan.incoming.len()-plan.accepted.len()-plan.conflicts.len()})
                    );
                    if !command.ends_with("preview") {
                        let choices = match args.get(3).map(String::as_str) {
                            None => Default::default(),
                            Some(policy @ ("--ours" | "--theirs")) => plan
                                .conflicts
                                .iter()
                                .map(|k| (k.clone(), policy == "--theirs"))
                                .collect(),
                            _ => anyhow::bail!("冲突处理请选择 --ours 或 --theirs"),
                        };
                        anyhow::ensure!(args.len() <= 4, "参数过多");
                        plan.apply(&mut store.project, &choices)?;
                        store.save()?;
                    }
                }
            }
        }
        Some("deliver") => {
            anyhow::ensure!(args.len() >= 4, "deliver <root> <format> <name> [--skip]");
            let mut store = Store::open(&PathBuf::from(&args[1]))?;
            if args[2] == "wubi" {
                let mut source = None;
                let mut skip = false;
                let mut opts = args[4..].iter();
                while let Some(option) = opts.next() {
                    match option.as_str() {
                        "--skip" => skip = true,
                        "--phrases" if source.is_none() => {
                            source = Some(PathBuf::from(
                                opts.next().context("--phrases 需要旧短语文件路径")?,
                            ))
                        }
                        _ => anyhow::bail!("未知或重复参数 {option}"),
                    }
                }
                let split = delivery::preview_split(&store.project, None, source.as_deref())?;
                delivery::export_split(&mut store, &split, &args[3], skip)?;
                println!("{}", serde_json::to_string(&split.report)?);
                return Ok(());
            }
            anyhow::ensure!(
                !args[4..].iter().any(|v| v == "--phrases"),
                "--phrases 仅用于 wubi 分库导出"
            );
            let files = delivery::prepare(
                &store.project,
                None,
                &args[2],
                &args[3],
                args.iter().any(|a| a == "--skip"),
            )?;
            let n = files.len();
            store.export_batch(files, "命令行批量导出")?;
            println!("files={n}");
        }
        Some("priority") => {
            anyhow::ensure!(
                args.len() == 5,
                "priority <root> <table-work-path> <entry-id> <rank>"
            );
            let mut s = Store::open(&PathBuf::from(&args[1]))?;
            let id = args[3].parse()?;
            let rank: usize = args[4].parse()?;
            anyhow::ensure!(rank >= 1, "候选名次从 1 开始");
            let table = s
                .project
                .tables
                .iter_mut()
                .find(|t| t.relative_path == args[2])
                .context("请选择当前项目工作表")?;
            let changed = wubilex_rust::operations::set_priority(table, id, rank - 1)?;
            if changed {
                s.save()?;
            }
            println!("rank={rank} changed={changed}");
        }
        Some("recover") => {
            anyhow::ensure!(args.len() == 3, "recover <root> <backups/id/project.json>");
            let store = Store::recover_snapshot(&PathBuf::from(&args[1]), &args[2])?;
            println!("tables={}", store.project.tables.len());
        }
        Some("scheme-preview") => {
            let skip = args.get(2).is_some_and(|a| a == "--skip");
            let start = 2 + usize::from(skip);
            let home = match args.get(start..) {
                Some([]) => None,
                Some([opt, folder]) if opt == "--history-home" => {
                    Some(std::path::Path::new(folder))
                }
                _ => anyhow::bail!("scheme-preview <root> [--skip] [--history-home <home>]"),
            };
            let mut store = Store::open(&PathBuf::from(&args[1]))?;
            let (path, _) = installation::prepare_with_history(
                &mut store,
                &installation::windows_targets(),
                &installation::user_phrase_targets()?,
                skip,
                home,
            )?;
            println!("{path}");
        }
        Some("install-preview") => {
            let mut store = Store::open(&PathBuf::from(
                args.get(1)
                    .context("install-preview <root> [--skip] [--source <lex>]")?,
            ))?;
            let preview = delivery::preview(&store.project, None)?;
            anyhow::ensure!(
                preview.excluded.is_empty() || args.iter().any(|a| a == "--skip"),
                "不兼容编码和直通宏必须显式排除"
            );
            let sources = if let Some(i) = args.iter().position(|a| a == "--source") {
                vec![PathBuf::from(args.get(i + 1).context("缺少只读目标")?)]
            } else {
                installation::windows_targets()
            };
            let (path, plan) = installation::prepare_supported(
                &mut store,
                &lex::write(&preview.entries)?,
                &sources,
                args.iter().any(|a| a == "--exclude-phrases"),
            )?;
            if !preview.excluded.is_empty() {
                store.export_batch(
                    vec![(
                        format!("installation-sandbox/{}/incompatible.json", plan.id),
                        serde_json::to_vec_pretty(&preview.excluded)?,
                    )],
                    "安装预览排除项",
                )?;
            }
            println!("{path}");
        }
        Some("install-rehearse") => {
            anyhow::ensure!(args.len() == 3, "install-rehearse <root> <plan-path>");
            let mut store = Store::open(&PathBuf::from(&args[1]))?;
            println!("{}", installation::exercise(&mut store, &args[2])?);
        }
        Some("install-system" | "restore-system") => {
            anyhow::ensure!(
                args.len() == 4 && args[3] == "--confirm",
                "install-system / restore-system <root> <plan-path> --confirm；会修改系统词库并请求管理员授权"
            );
            let mut store = if args[0] == "restore-system" {
                Store::system_recovery(&PathBuf::from(&args[1]))?
            } else {
                Store::open(&PathBuf::from(&args[1]))?
            };
            println!(
                "{}",
                wubilex_rust::system_install::run(
                    &mut store,
                    &args[2],
                    args[0] == "restore-system"
                )?
            );
        }
        Some("preset-fetch") => {
            anyhow::ensure!(args.len() == 3, "preset-fetch <root> <lex/file.lex.lzma>");
            let resources = std::env::current_exe()?
                .parent()
                .context("缺少程序目录")?
                .join("resources");
            let path =
                wubilex_rust::presets::get(std::path::Path::new(&args[1]), &resources, &args[2])?;
            println!("{}", path.display());
        }
        Some("shortcode-copy") => {
            use wubilex_rust::{
                schemes::{self, Mode},
                shortcuts,
            };
            anyhow::ensure!(
                args.len() == 4,
                "shortcode-copy <root> <name> <flypy.lex[.lzma]>"
            );
            let home = PathBuf::from(&args[1]);
            let mut s = Store::open(&home)?;
            let plan = shortcuts::preview(&s.project, std::path::Path::new(&args[3]))?;
            plan.edit()?.apply_forward(&mut s.project)?;
            s.saved_checksum()?;
            let mut next = schemes::switch(&s, &home, Some(&args[2]), Mode::Copy)?;
            let mut report = String::from("\u{feff}三码\t原首选\t新首选\t来源全码\r\n");
            for row in &plan.rows {
                report.push_str(&format!(
                    "{}\t{}\t{}\t{}\r\n",
                    row.code, row.current, row.preferred, row.full_code
                ));
            }
            next.export("exports/三码首选对照.txt", report.as_bytes())?;
            println!("changes={}", plan.rows.len());
        }
        Some("scheme-import") => {
            use wubilex_rust::schemes::{self, Mode};
            anyhow::ensure!(args.len() == 4, "scheme-import <root> <name> <source>");
            let home = PathBuf::from(&args[1]);
            let current = Store::system_recovery(&home)?;
            let next = schemes::switch(
                &current,
                &home,
                Some(&args[2]),
                Mode::Import(PathBuf::from(&args[3])),
            )?;
            println!(
                "tables={} entries={}",
                next.project.tables.len(),
                next.project
                    .tables
                    .iter()
                    .map(|t| t.entries.len())
                    .sum::<usize>()
            );
        }
        Some("detach-tables") => {
            anyhow::ensure!(args.len() >= 3, "detach-tables <root> <work/path> ...");
            let mut s = Store::open(&PathBuf::from(&args[1]))?;
            for b in s.detach_tables(&args[2..])? {
                if b.ends_with("/project.json") {
                    println!("{b}");
                }
            }
        }
        Some("project-check") => {
            let p = Store::open(&PathBuf::from(args.get(1).context("project-check <root>")?))?;
            println!(
                "tables={} entries={}",
                p.project.tables.len(),
                p.project
                    .tables
                    .iter()
                    .map(|t| t.entries.len())
                    .sum::<usize>()
            );
        }
        Some("--help") => println!(
            "WubiLex Rust 迁移预览\n[--root <工作根目录>] [--opengl] [--code <编码前缀>] [--sync]\ngithub-compare <root> <owner/repo>\nscheme-export <root>\npersonal-export <root>\npersonal-preview|personal-merge <root> <file.json> [--ours|--theirs]\nirime-preview|irime-import <root> <directory> [--ours|--theirs]\nirime-export <root> [--full]\nprobe <file.lex>\nphrase-probe <phrases.lex|phrases.txt>\ndeliver <root> wubi <folder> [--phrases <file>] [--skip]\nconvert <input> <root> <output-name> <format>\nflypy-export <source-directory> <root> [user.txt]\npreset-fetch <root> <lex/file.lex.lzma>\nshortcode-copy <root> <name> <flypy.lex[.lzma]>\nscheme-import <root> <name> <source>\ndetach-tables <root> <work/path> ...\nproject-check <root>\ndeliver <root> <format> <name> [--skip]\nrecover <root> <backups/id/project.json>\nscheme-preview <root> [--skip] [--history-home <home>]\ninstall-preview <root> [--skip] [--exclude-phrases]\ninstall-rehearse <root> <plan-path>\ninstall-system <root> <plan-path> --confirm\nrestore-system <root> <plan-path> --confirm"
        ),
        Some("contract-json") => {
            let mut p: Project = serde_json::from_slice(&fs::read(
                args.get(1).context("contract-json <project.json>")?,
            )?)?;
            p.assign_ids();
            println!("{}", flypy::to_wubi_text(&p));
        }
        _ => {
            let root = if args.first().map(String::as_str) == Some("--root") {
                PathBuf::from(args.get(1).context("缺少根目录")?)
            } else {
                std::env::current_exe()?.parent().unwrap().join("workspace")
            };
            let capture = args
                .iter()
                .position(|s| s == "--capture")
                .and_then(|i| args.get(i + 1))
                .map(PathBuf::from);
            let resources = args
                .iter()
                .position(|s| s == "--resources")
                .and_then(|i| args.get(i + 1))
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    let exe = std::env::current_exe().unwrap_or_default();
                    let dir = exe.parent().unwrap_or(std::path::Path::new("."));
                    let bundled = dir.join("resources");
                    if cfg!(debug_assertions) && !bundled.join("manifest.json").is_file() {
                        let cache =
                            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resource-cache");
                        if cache.join("manifest.json").is_file() {
                            return cache;
                        }
                    }
                    bundled
                });
            gui::launch(
                root,
                resources,
                capture,
                args.iter()
                    .position(|s| s == "--capture-select")
                    .map(|i| {
                        args.get(i + 1)
                            .context("缺少截图选择身份")?
                            .parse::<u64>()
                            .map_err(anyhow::Error::from)
                    })
                    .transpose()?,
            )
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        }
    }
    Ok(())
}
