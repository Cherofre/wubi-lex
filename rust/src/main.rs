#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod gui;
use anyhow::{Context, Result};
use std::{fs, path::PathBuf};
use wubilex_rust::{flypy, formats, lex, model::Project, storage::Store};
fn main() {
    if let Err(err) = run() {
        eprintln!("{err:#}");
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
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
            let mut store = Store::open(&PathBuf::from(&args[2]))?;
            store.import_directory(&PathBuf::from(&args[1]))?;
            if let Some(user) = args.get(3) {
                let t = formats::read(&fs::read(user)?, user)?;
                println!(
                    "{}",
                    serde_json::to_string(&flypy::merge_user(&mut store.project, &t)?)?
                );
            }
            store.export(
                "exports/preview.txt",
                flypy::to_wubi_text(&store.project).as_bytes(),
            )?;
            let (supported, excluded): (Vec<_>, Vec<_>) = flypy::to_wubi(&store.project)
                .into_iter()
                .partition(|e| lex::valid_code(&e.code));
            store.export(
                "exports/incompatible.json",
                &serde_json::to_vec_pretty(&excluded)?,
            )?;
            store.export("exports/xhyx.lex", &lex::write(&supported)?)?;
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
            "WubiLex Rust 迁移预览\n[--root <工作根目录>]\nprobe <file.lex>\nconvert <input> <root> <output-name> <format>\nflypy-export <source-directory> <root> [user.txt]\nproject-check <root>"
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
                .unwrap_or(std::env::current_exe()?.parent().unwrap().join("resources"));
            gui::launch(root, resources, capture).map_err(|e| anyhow::anyhow!(e.to_string()))?;
        }
    }
    Ok(())
}
