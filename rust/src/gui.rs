use anyhow::{Context, Result, ensure};
use eframe::egui::{self, Color32, RichText};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use wubilex_rust::{
    algorithms, flypy, formats, lex,
    model::{Entry, Table},
    storage::Store,
};

#[derive(Clone)]
enum Action {
    Select(u64),
    Table(Option<usize>),
    Import(Vec<PathBuf>),
    Directory(PathBuf),
    Merge(PathBuf),
    Copy,
    Reload,
    Close,
    Restore(String),
}
struct App {
    root: PathBuf,
    store: Option<Store>,
    error: String,
    message: String,
    tab: usize,
    selected_table: Option<usize>,
    selected: Option<u64>,
    draft: Option<Entry>,
    original: Option<Entry>,
    dirty: bool,
    code: String,
    word: String,
    fuzzy: bool,
    fixed_only: bool,
    deleted_only: bool,
    rows: Vec<(usize, usize)>,
    query_due: Option<Instant>,
    pending: Option<Action>,
    close_confirm: bool,
    save_preview: bool,
    backups_open: bool,
    export_open: bool,
    export_name: String,
    export_format: String,
    export_skip_unsupported: bool,
    reverse_word: String,
    reverse_result: Vec<String>,
    scheme: String,
    fill_text: String,
    resources: PathBuf,
    catalog: Vec<serde_json::Value>,
    capture: Option<PathBuf>,
    frames: usize,
}
impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        root: PathBuf,
        resources: PathBuf,
        capture: Option<PathBuf>,
    ) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        for name in ["C:/Windows/Fonts/msyh.ttc", "C:/Windows/Fonts/simhei.ttf"] {
            if let Ok(bytes) = fs::read(name) {
                fonts
                    .font_data
                    .insert("Chinese".into(), egui::FontData::from_owned(bytes).into());
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .insert(0, "Chinese".into());
                fonts
                    .families
                    .entry(egui::FontFamily::Monospace)
                    .or_default()
                    .push("Chinese".into());
                break;
            }
        }
        cc.egui_ctx.set_fonts(fonts);
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        cc.egui_ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(10., 8.);
            s.spacing.button_padding = egui::vec2(12., 6.);
            s.visuals.selection.bg_fill = Color32::from_rgb(205, 230, 226);
            s.visuals.selection.stroke = egui::Stroke::new(1., Color32::from_rgb(20, 79, 73));
            s.text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(16.));
            s.text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(16.));
        });
        Self::load(root, resources, capture)
    }
    fn load(root: PathBuf, resources: PathBuf, capture: Option<PathBuf>) -> Self {
        let (store, error) = match Store::open(&root) {
            Ok(s) => (Some(s), String::new()),
            Err(e) => (None, format!("{e:#}")),
        };
        let catalog = fs::read(resources.join("manifest.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut app = Self {
            root,
            store,
            error,
            message: String::new(),
            tab: 0,
            selected_table: None,
            selected: None,
            draft: None,
            original: None,
            dirty: false,
            code: String::new(),
            word: String::new(),
            fuzzy: false,
            fixed_only: false,
            deleted_only: false,
            rows: vec![],
            query_due: None,
            pending: None,
            close_confirm: false,
            save_preview: false,
            backups_open: false,
            export_open: false,
            export_name: "xhyx.lex".into(),
            export_format: "lex".into(),
            export_skip_unsupported: false,
            reverse_word: String::new(),
            reverse_result: vec![],
            scheme: "86".into(),
            fill_text: String::new(),
            resources,
            catalog,
            capture,
            frames: 0,
        };
        app.refresh();
        app
    }
    fn pending_edit(&self) -> bool {
        self.draft != self.original
    }
    fn refresh(&mut self) {
        self.rows.clear();
        let Some(s) = &self.store else {
            return;
        };
        let code = self.code.trim().to_lowercase();
        let word = self.word.trim().to_lowercase();
        for (ti, t) in s.project.tables.iter().enumerate() {
            if self.selected_table.is_some_and(|i| i != ti) {
                continue;
            }
            for (ei, e) in t.entries.iter().enumerate() {
                let matched = |value: &str, needle: &str| {
                    if needle.is_empty() {
                        true
                    } else if self.fuzzy {
                        value.to_lowercase().contains(needle)
                    } else {
                        value.to_lowercase().starts_with(needle)
                    }
                };
                if self.fixed_only && !e.fixed
                    || self.deleted_only && !e.deleted
                    || !matched(&e.code, &code)
                    || !matched(&e.word, &word)
                {
                    continue;
                }
                self.rows.push((ti, ei));
            }
        }
    }
    fn select(&mut self, id: u64) {
        self.selected = Some(id);
        self.original = self
            .store
            .as_ref()
            .and_then(|s| {
                s.project
                    .tables
                    .iter()
                    .flat_map(|t| &t.entries)
                    .find(|e| e.id == id)
            })
            .cloned();
        self.draft = self.original.clone();
    }
    fn apply(&mut self) -> Result<()> {
        let Some(e) = self.draft.clone() else {
            return Ok(());
        };
        ensure!(!e.word.is_empty() && !e.word.contains('\0'), "词条不能为空");
        let s = self.store.as_mut().context("项目不可用")?;
        let table = s
            .project
            .tables
            .iter_mut()
            .find(|t| t.entries.iter().any(|v| v.id == e.id))
            .context("所选记录已不存在")?;
        let mut trial = table.clone();
        if table.format == "lex" {
            ensure!(
                lex::valid_code(&e.code),
                "微软 lex 编码须为 1-4 位小写字母；小鹤文本可保留完整长码"
            );
        }
        *trial.entries.iter_mut().find(|v| v.id == e.id).unwrap() = e.clone();
        formats::write(&trial, &trial.format)?;
        *table = trial;
        self.original = Some(e);
        self.dirty = true;
        self.refresh();
        Ok(())
    }
    fn request(&mut self, a: Action, ctx: &egui::Context) {
        if self.pending_edit() {
            self.pending = Some(a);
        } else {
            self.perform(a, ctx);
        }
    }
    fn perform(&mut self, a: Action, ctx: &egui::Context) {
        let result = (|| -> Result<()> {
            match a {
                Action::Select(id) => self.select(id),
                Action::Table(i) => {
                    self.selected_table = i;
                    self.refresh();
                }
                Action::Import(paths) => {
                    let s = self.store.as_mut().context("项目不可用")?;
                    s.import_files(&paths)?;
                    self.dirty = true;
                    self.refresh();
                    self.message = format!("已导入 {} 个独立工作码表", paths.len());
                }
                Action::Directory(p) => {
                    let n = self
                        .store
                        .as_mut()
                        .context("项目不可用")?
                        .import_directory(&p)?;
                    self.dirty = true;
                    self.refresh();
                    self.message = format!("已导入 {n} 张码表，源文件保持原样");
                }
                Action::Merge(p) => {
                    let table = formats::read(&fs::read(&p)?, &p.to_string_lossy())?;
                    ensure!(table.format == "flypy", "请选择小鹤用户 txt");
                    let stats = flypy::merge_user(
                        &mut self.store.as_mut().context("项目不可用")?.project,
                        &table,
                    )?;
                    self.dirty = true;
                    self.refresh();
                    self.message = format!(
                        "新增 {} / 更新 {} / 删除 {} / 固顶 {}",
                        stats.added, stats.updated, stats.deleted, stats.fixed
                    );
                }
                Action::Copy => {
                    let i = self.selected_table.context("请先选择码表")?;
                    let i = self.store.as_mut().context("项目不可用")?.copy_table(i)?;
                    self.selected_table = Some(i);
                    self.dirty = true;
                    self.refresh();
                    self.message = "副本已创建，保存时写入独立文件".into();
                }
                Action::Reload => {
                    if self.dirty {
                        self.close_confirm = true;
                        self.pending = Some(Action::Reload);
                    } else {
                        self.store = Some(Store::open(&self.root)?);
                        self.selected_table = None;
                        self.selected = None;
                        self.draft = None;
                        self.original = None;
                        self.refresh();
                    }
                }
                Action::Close => {
                    if self.dirty {
                        self.close_confirm = true;
                        self.pending = Some(Action::Close);
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                Action::Restore(b) => {
                    ensure!(!self.dirty, "请先保存项目修改再恢复备份");
                    let p = self.store.as_mut().context("项目不可用")?.restore(&b)?;
                    self.selected_table = None;
                    self.selected = None;
                    self.draft = None;
                    self.original = None;
                    self.refresh();
                    self.message = format!("已恢复 {p}，恢复前内容已备份");
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.error = format!("{e:#}");
        }
    }
    fn save(&mut self) -> bool {
        let result = (|| -> Result<usize> {
            if self.pending_edit() {
                self.apply()?;
            }
            Ok(self.store.as_mut().context("项目不可用")?.save()?.len())
        })();
        match result {
            Ok(n) => {
                self.dirty = false;
                self.save_preview = false;
                self.message = format!("已保存工作副本，新增 {n} 个唯一备份");
                true
            }
            Err(e) => {
                self.error = format!("{e:#}");
                false
            }
        }
    }
    fn reorder(&mut self, mode: &str) -> Result<()> {
        if self.pending_edit() {
            self.apply()?;
        }
        let id = self.selected.context("请选择词条")?;
        let s = self.store.as_mut().context("项目不可用")?;
        let t = s
            .project
            .tables
            .iter_mut()
            .find(|t| t.entries.iter().any(|e| e.id == id))
            .context("词条不存在")?;
        let index = t.entries.iter().position(|e| e.id == id).unwrap();
        match mode {
            "preferred" => {
                flypy::prefer(t, index, true)?;
            }
            "top" => {
                flypy::move_entry(t, index, 0)?;
            }
            "up" if index > 0 => {
                flypy::move_entry(t, index, index - 1)?;
            }
            "down" if index + 1 < t.entries.len() => {
                flypy::move_entry(t, index, index + 1)?;
            }
            _ => {}
        }
        let mut ranks = std::collections::HashMap::new();
        for e in &mut t.entries {
            let n = ranks.entry(e.code.clone()).or_insert(0u16);
            e.weight = if t.format == "lex" { Some(*n) } else { None };
            *n = n.saturating_add(1);
        }
        self.dirty = true;
        self.select(id);
        self.refresh();
        Ok(())
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() && !self.close_confirm {
            egui::Modal::new(egui::Id::new("pending_edit")).show(ctx, |ui| {
                ui.heading("尚未应用的词条修改");
                ui.label("切换前处理编辑器中的修改。");
                ui.horizontal(|ui| {
                    if ui.button("应用修改并继续").clicked() {
                        match self.apply() {
                            Ok(()) => {
                                let a = self.pending.take().unwrap();
                                self.perform(a, ctx);
                            }
                            Err(e) => self.error = format!("{e:#}"),
                        }
                    }
                    if ui.button("放弃草稿并继续").clicked() {
                        self.draft = self.original.clone();
                        let a = self.pending.take().unwrap();
                        self.perform(a, ctx);
                    }
                    if ui.button("取消切换").clicked() {
                        self.pending = None;
                    }
                });
            });
        }
        if self.close_confirm {
            egui::Modal::new(egui::Id::new("pending_project")).show(ctx, |ui| {
                ui.heading("项目有未保存修改");
                ui.label("保存会写入根目录内工作文件；输入源文件保持原样。");
                ui.horizontal(|ui| {
                    if ui.button("保存并继续").clicked() && self.save() {
                        self.close_confirm = false;
                        let a = self.pending.take().unwrap_or(Action::Close);
                        self.perform(a, ctx);
                    }
                    if ui.button("放弃项目修改").clicked() {
                        self.dirty = false;
                        self.draft = self.original.clone();
                        self.close_confirm = false;
                        let a = self.pending.take().unwrap_or(Action::Close);
                        self.perform(a, ctx);
                    }
                    if ui.button("取消").clicked() {
                        self.close_confirm = false;
                        self.pending = None;
                    }
                });
            });
        }
        if self.save_preview {
            egui::Window::new("保存预览")
                .collapsible(false)
                .default_width(600.)
                .show(ctx, |ui| {
                    ui.label("验证全部输出，改动文件先创建唯一备份，临时文件校验后原子替换。");
                    if let Some(s) = &self.store {
                        egui::ScrollArea::vertical()
                            .max_height(250.)
                            .show(ui, |ui| {
                                for t in &s.project.tables {
                                    ui.label(format!(
                                        "{} · {} 条 · {}",
                                        t.alias,
                                        t.entries.len(),
                                        t.relative_path
                                    ));
                                }
                            });
                    }
                    ui.horizontal(|ui| {
                        if ui.button("确认保存工作副本").clicked() {
                            self.save();
                        }
                        if ui.button("取消").clicked() {
                            self.save_preview = false;
                        }
                    });
                });
        }
        if self.export_open {
            egui::Window::new("导出码表")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label("目标位于根目录 exports/；同名文件先备份。");
                    ui.text_edit_singleline(&mut self.export_name);
                    egui::ComboBox::from_id_salt("export_format")
                        .selected_text(&self.export_format)
                        .show_ui(ui, |ui| {
                            for fmt in ["lex", "flypy", "project", "text", "reverse", "json", "csv", "lzma"] {
                                let label = if fmt == "project" { "完整项目 JSON" } else { fmt };
                                if ui.selectable_value(&mut self.export_format, fmt.into(), label).clicked() {
                                    self.export_name = match fmt {
                                        "project" => "项目导出.json".into(),
                                        "flypy" | "text" | "reverse" => "码表导出.txt".into(),
                                        "lzma" => "码表导出.lex.lzma".into(),
                                        _ => format!("码表导出.{fmt}"),
                                    };
                                }
                            }
                        });
                    ui.label(
                        "全部表导出微软格式时应用小鹤优先级与短码锚点。CSV/JSON 无权重或标记字段。",
                    );
                    ui.checkbox(&mut self.export_skip_unsupported,"微软 lex 导出排除超长/特殊编码，同时另存不兼容项报告");
                    if ui.button("生成导出文件").clicked() {
                        let result = (|| -> Result<()> {
                            if self.pending_edit() {
                                self.apply()?;
                            }
                            let s = self.store.as_mut().context("项目不可用")?;
                            if self.export_format == "project" {
                                let mut project = s.project.clone();
                                if let Some(i) = self.selected_table {
                                    project.tables = vec![project.tables[i].clone()];
                                }
                                ensure!(!self.export_name.contains(['/', '\\']), "只填写文件名");
                                s.export(&format!("exports/{}", self.export_name), &serde_json::to_vec_pretty(&project)?)?;
                                return Ok(());
                            }
                            let mut table = if let Some(i) = self.selected_table {
                                let t=s.project.tables[i].clone();
                                if t.format=="flypy" && matches!(self.export_format.as_str(),"lex"|"text"|"lzma") {
                                    Table {entries:flypy::to_wubi(&wubilex_rust::model::Project{tables:vec![t],..Default::default()}),..Default::default()}
                                } else {t}
                            } else {
                                ensure!(
                                    matches!(self.export_format.as_str(), "lex" | "text" | "lzma"),
                                    "此格式请先选单张码表"
                                );
                                Table {
                                    entries: flypy::to_wubi(&s.project),
                                    ..Table::default()
                                }
                            };
                            if matches!(self.export_format.as_str(), "lex"|"lzma") {
                                let excluded: Vec<_> = table.entries.iter().filter(|e| !lex::valid_code(&e.code)).cloned().collect();
                                ensure!(excluded.is_empty() || self.export_skip_unsupported, "有 {} 条超长/特殊编码无法写入微软 lex；可导出单张小鹤文本，或勾选排除并保留报告",excluded.len());
                                if !excluded.is_empty() {
                                    ensure!(!self.export_name.contains(['/', '\\']), "只填写文件名");
                                    s.export(&format!("exports/{}.incompatible.json",self.export_name),&serde_json::to_vec_pretty(&excluded)?)?;
                                    table.entries.retain(|e| lex::valid_code(&e.code));
                                }
                            }
                            let bytes = formats::write(&table, &self.export_format)?;
                            ensure!(!self.export_name.contains(['/', '\\']), "只填写文件名");
                            s.export(&format!("exports/{}", self.export_name), &bytes)?;
                            Ok(())
                        })();
                        match result {
                            Ok(()) => {
                                self.message = format!("已导出 exports/{}", self.export_name);
                                self.export_open = false;
                            }
                            Err(e) => self.error = format!("{e:#}"),
                        }
                    }
                    if ui.button("取消导出").clicked() {
                        self.export_open = false;
                    }
                });
        }
        if self.backups_open {
            egui::Window::new("恢复备份")
                .default_width(740.)
                .show(ctx, |ui| {
                    ui.label("恢复前先保存当前修改；恢复操作再次备份当前文件。");
                    let items = self
                        .store
                        .as_ref()
                        .and_then(|s| s.backups().ok())
                        .unwrap_or_default();
                    if items.is_empty() {
                        ui.label("当前项目尚无备份。");
                    }
                    egui::ScrollArea::vertical()
                        .max_height(300.)
                        .show(ui, |ui| {
                            for b in items {
                                ui.horizontal(|ui| {
                                    if ui.button("恢复").clicked() {
                                        self.request(Action::Restore(b.clone()), ctx);
                                    }
                                    ui.label(b);
                                });
                            }
                        });
                    if ui.button("关闭备份列表").clicked() {
                        self.backups_open = false;
                    }
                });
        }
    }
    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("WubiLex");
                ui.label(RichText::new("Rust 迁移预览").color(Color32::from_rgb(102, 74, 24)));
                ui.separator();
                for (i, label) in ["词库管理", "反查与造词", "原有词库", "迁移状态"]
                    .iter()
                    .enumerate()
                {
                    ui.selectable_value(&mut self.tab, i, *label);
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("导入码表文件").clicked()
                    && let Some(p) = rfd::FileDialog::new()
                        .add_filter(
                            "码表",
                            &["lex", "txt", "yaml", "ini", "json", "csv", "lzma"],
                        )
                        .pick_files()
                {
                    self.request(Action::Import(p), ctx);
                }
                if ui.button("导入小鹤目录").clicked()
                    && let Some(p) = rfd::FileDialog::new().pick_folder()
                {
                    self.request(Action::Directory(p), ctx);
                }
                if ui.button("合并用户词库").clicked()
                    && let Some(p) = rfd::FileDialog::new()
                        .add_filter("小鹤用户表", &["txt"])
                        .pick_file()
                {
                    self.request(Action::Merge(p), ctx);
                }
                if ui
                    .add_enabled(self.store.is_some(), egui::Button::new("保存项目"))
                    .clicked()
                {
                    self.save_preview = true;
                }
                if ui.button("导出码表").clicked() {
                    self.export_open = true;
                }
                if ui.button("恢复备份").clicked() {
                    self.backups_open = true;
                }
                if ui.button("重新打开项目").clicked() {
                    self.request(Action::Reload, ctx);
                }
            });
            ui.horizontal(|ui| {
                ui.label("工作根目录");
                ui.label(self.root.to_string_lossy());
                if self.dirty || self.pending_edit() {
                    ui.label(RichText::new("未保存").color(Color32::from_rgb(135, 72, 8)));
                }
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            if !self.error.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&self.error).color(Color32::from_rgb(161, 35, 35)));
                    if ui.small_button("收起错误").clicked() {
                        self.error.clear();
                    }
                });
            }
            if !self.message.is_empty() {
                ui.label(&self.message);
            }
            if let Some(s) = &self.store {
                ui.label(format!(
                    "{} 张码表 · {} 条词条 · {} 条匹配",
                    s.project.tables.len(),
                    s.project
                        .tables
                        .iter()
                        .map(|t| t.entries.len())
                        .sum::<usize>(),
                    self.rows.len()
                ));
            }
        });
    }
    fn tables_ui(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("table_list")
            .default_width(230.)
            .width_range(180.0..=400.0)
            .show(ctx, |ui| {
                ui.heading("项目码表");
                if ui
                    .selectable_label(self.selected_table.is_none(), "全部码表")
                    .clicked()
                {
                    self.request(Action::Table(None), ctx);
                }
                let tables = self
                    .store
                    .as_ref()
                    .map(|s| {
                        s.project
                            .tables
                            .iter()
                            .enumerate()
                            .map(|(i, t)| (i, t.alias.clone(), t.category.clone(), t.entries.len()))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                egui::ScrollArea::vertical()
                    .max_height(ui.available_height() - 145.)
                    .show(ui, |ui| {
                        for (i, alias, category, n) in tables {
                            let response = ui.selectable_label(
                                self.selected_table == Some(i),
                                format!("{alias}  ({n})"),
                            );
                            if response.clicked() {
                                self.request(Action::Table(Some(i)), ctx);
                            }
                            response.on_hover_text(category);
                        }
                    });
                ui.separator();
                if ui
                    .add_enabled(self.selected_table.is_some(), egui::Button::new("复制码表"))
                    .clicked()
                {
                    self.request(Action::Copy, ctx);
                }
                ui.horizontal(|ui| {
                    for (label, up) in [("码表上移", true), ("码表下移", false)] {
                        if ui
                            .add_enabled(
                                self.selected_table.is_some() && !self.pending_edit(),
                                egui::Button::new(label),
                            )
                            .clicked()
                            && let (Some(i), Some(s)) = (self.selected_table, &mut self.store)
                        {
                            let to = if up {
                                i.saturating_sub(1)
                            } else {
                                (i + 1).min(s.project.tables.len() - 1)
                            };
                            s.project.tables.swap(i, to);
                            self.selected_table = Some(to);
                            self.dirty = true;
                            self.refresh();
                        }
                    }
                });
                ui.label("原始输入保存在 baselines/；每张码表有独立工作文件。");
            });
        egui::SidePanel::right("editor")
            .default_width(285.)
            .width_range(240.0..=450.0)
            .show(ctx, |ui| {
                ui.heading("词条编辑");
                let flypy_draft = self
                    .selected
                    .and_then(|id| {
                        self.store
                            .as_ref()
                            .and_then(|s| {
                                s.project
                                    .tables
                                    .iter()
                                    .find(|t| t.entries.iter().any(|e| e.id == id))
                            })
                            .map(|t| t.format == "flypy")
                    })
                    .unwrap_or(false);
                if let Some(e) = &mut self.draft {
                    ui.label("编码");
                    ui.text_edit_singleline(&mut e.code);
                    ui.label("词条");
                    ui.text_edit_singleline(&mut e.word);
                    ui.horizontal(|ui| {
                        ui.add_enabled(flypy_draft, egui::Checkbox::new(&mut e.fixed, "固顶 #固"));
                        ui.checkbox(&mut e.deleted, "删除 #删");
                    });
                    if let Some(w) = &mut e.weight {
                        ui.horizontal(|ui| {
                            ui.label("权重");
                            ui.add(egui::DragValue::new(w).range(0..=65535));
                        });
                    }
                    ui.label(format!("来源行 {} · 记录 {}", e.source_line, e.id));
                } else {
                    ui.label("选择列表中的词条。筛选保留所选词条与编辑草稿。");
                }
                if ui
                    .add_enabled(self.pending_edit(), egui::Button::new("应用词条修改"))
                    .clicked()
                    && let Err(e) = self.apply()
                {
                    self.error = format!("{e:#}");
                }
                if ui
                    .add_enabled(self.pending_edit(), egui::Button::new("放弃编辑草稿"))
                    .clicked()
                {
                    self.draft = self.original.clone();
                }
                ui.separator();
                for (label, mode) in [
                    ("设为首选", "preferred"),
                    ("上移", "up"),
                    ("下移", "down"),
                    ("移到顶部", "top"),
                ] {
                    if ui
                        .add_enabled(self.selected.is_some(), egui::Button::new(label))
                        .clicked()
                        && let Err(e) = self.reorder(mode)
                    {
                        self.error = format!("{e:#}");
                    }
                }
                ui.separator();
                if ui
                    .add_enabled(self.selected_table.is_some(), egui::Button::new("添加词条"))
                    .clicked()
                {
                    if self.pending_edit() {
                        self.error = "请先应用或放弃草稿".into();
                    } else if let (Some(ti), Some(s)) = (self.selected_table, &mut self.store) {
                        let id = s.project.next_id();
                        let mut e = Entry::new("aaaa", "新词条");
                        e.id = id;
                        s.project.tables[ti].entries.push(e);
                        self.dirty = true;
                        self.select(id);
                        self.refresh();
                    }
                }
                if ui
                    .add_enabled(self.selected.is_some(), egui::Button::new("复制词条文本"))
                    .clicked()
                    && let Some(e) = &self.draft
                {
                    ctx.copy_text(e.word.clone());
                }
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("编码");
                let a = ui
                    .add(egui::TextEdit::singleline(&mut self.code).desired_width(100.))
                    .changed();
                ui.label("词条");
                let b = ui
                    .add(egui::TextEdit::singleline(&mut self.word).desired_width(150.))
                    .changed();
                if a || b {
                    self.query_due = Some(Instant::now() + Duration::from_millis(250));
                    ctx.request_repaint_after(Duration::from_millis(250));
                }
                if ui.button("查询").clicked() {
                    self.query_due = None;
                    self.refresh();
                }
            });
            ui.horizontal_wrapped(|ui| {
                let a = ui.checkbox(&mut self.fuzzy, "包含匹配").changed();
                let b = ui.checkbox(&mut self.fixed_only, "仅固顶").changed();
                let c = ui.checkbox(&mut self.deleted_only, "仅删除").changed();
                if a || b || c {
                    self.refresh();
                }
                if ui.button("显示全部").clicked() {
                    self.code.clear();
                    self.word.clear();
                    self.fixed_only = false;
                    self.deleted_only = false;
                    self.refresh();
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.add_sized([55., 22.], egui::Label::new("序号"));
                ui.add_sized([68., 22.], egui::Label::new("编码"));
                ui.add_sized([175., 22.], egui::Label::new("词条"));
                ui.label("来源 / 标记 / 权重");
            });
            if self.rows.is_empty() {
                ui.add_space(25.);
                ui.label("没有匹配词条。可导入文件或清空筛选条件，当前编辑草稿仍保留。");
            }
            let mut select = None;
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show_rows(ui, 28., self.rows.len(), |ui, range| {
                    let Some(s) = &self.store else {
                        return;
                    };
                    for row in range {
                        let (ti, ei) = self.rows[row];
                        let t = &s.project.tables[ti];
                        let e = &t.entries[ei];
                        let clicked = ui
                            .horizontal(|ui| {
                                let r = ui.add_sized(
                                    [55., 24.],
                                    egui::Button::new(format!("{}", row + 1))
                                        .selected(self.selected == Some(e.id)),
                                );
                                ui.add_sized(
                                    [68., 24.],
                                    egui::Label::new(RichText::new(&e.code).monospace()),
                                );
                                let r2 = ui.add_sized(
                                    [175., 24.],
                                    egui::Button::new(&e.word)
                                        .frame(false)
                                        .selected(self.selected == Some(e.id)),
                                );
                                ui.label(format!(
                                    "{} {}{} {}",
                                    t.alias,
                                    if e.fixed { "固 " } else { "" },
                                    if e.deleted { "删 " } else { "" },
                                    e.weight.map(|w| w.to_string()).unwrap_or_default()
                                ));
                                r.clicked() || r2.clicked()
                            })
                            .inner;
                        if clicked {
                            select = Some(e.id);
                        }
                    }
                });
            if let Some(id) = select {
                self.request(Action::Select(id), ctx);
            }
        });
    }
    fn reverse_ui(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("反查与智能造词");
            ui.label("使用当前项目真实词条和单字全码。");
            let entries = |store: &Option<Store>| {
                store
                    .as_ref()
                    .map(|s| {
                        s.project
                            .tables
                            .iter()
                            .flat_map(|t| t.entries.clone())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            };
            ui.horizontal(|ui| {
                ui.label("字 / 词组");
                ui.text_edit_singleline(&mut self.reverse_word);
                if ui.button("反查编码").clicked() {
                    self.reverse_result =
                        algorithms::reverse(&entries(&self.store), &self.reverse_word);
                }
                egui::ComboBox::from_id_salt("scheme")
                    .selected_text(&self.scheme)
                    .show_ui(ui, |ui| {
                        for s in ["86", "98", "06", "091", "092", "zhengma", "bxm"] {
                            ui.selectable_value(&mut self.scheme, s.into(), s);
                        }
                    });
                if ui.button("计算词组编码").clicked() {
                    self.reverse_result = algorithms::combine(
                        &algorithms::char_codes(&entries(&self.store)),
                        &self.reverse_word,
                        &self.scheme,
                    )
                    .into_iter()
                    .collect();
                }
            });
            for code in &self.reverse_result {
                ui.label(RichText::new(code).monospace().size(24.));
            }
            ui.separator();
            ui.heading("用词列表补空码");
            ui.label("每行一个词，仅补不存在的编码。先在词库管理中选择目标码表。");
            ui.add(
                egui::TextEdit::multiline(&mut self.fill_text)
                    .desired_rows(8)
                    .desired_width(600.),
            );
            if ui
                .add_enabled(
                    self.selected_table.is_some(),
                    egui::Button::new("补词到所选码表"),
                )
                .clicked()
            {
                if self.pending_edit() {
                    self.error = "请先处理编辑草稿".into();
                } else if let (Some(i), Some(s)) = (self.selected_table, &mut self.store) {
                    let words = self
                        .fill_text
                        .lines()
                        .filter(|x| !x.trim().is_empty())
                        .map(|x| x.trim().to_string())
                        .collect::<Vec<_>>();
                    let n = algorithms::fill_empty(
                        &mut s.project.tables[i].entries,
                        &words,
                        &self.scheme,
                    );
                    s.project.assign_ids();
                    self.selected = None;
                    self.original = None;
                    self.draft = None;
                    self.dirty |= n > 0;
                    self.refresh();
                    self.message = format!("已补 {n} 个空码");
                }
            }
        });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frames += 1;
        if let Some(path) = &self.capture {
            if self.frames == 8 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            let screenshot = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(img) = screenshot {
                let bytes: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
                if let Err(err) = image::save_buffer(
                    path,
                    &bytes,
                    img.size[0] as u32,
                    img.size[1] as u32,
                    image::ColorType::Rgba8,
                ) {
                    self.error = format!("截图保存失败：{err}");
                }
                self.capture = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && (self.dirty || self.pending_edit()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.request(Action::Close, ctx);
        }
        if self.query_due.is_some_and(|t| Instant::now() >= t) {
            self.query_due = None;
            self.refresh();
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
            self.save_preview = true;
        }
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect::<Vec<_>>()
        });
        if !dropped.is_empty() {
            self.request(Action::Import(dropped), ctx);
        }
        self.toolbar(ctx);
        match self.tab {
            0 => self.tables_ui(ctx),
            1 => self.reverse_ui(ctx),
            2 => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.heading("原有词库与版本");
                    ui.label("公共原版词库按来源清单保存。导入创建独立工作副本，编辑不会修改随包原件。");
                    if self.catalog.is_empty() { ui.label("未装入资源清单。请使用打包版本，或用 --resources 指定 resource-cache 目录。"); }
                    let mut import = None;
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for item in &self.catalog {
                            let name = item["name"].as_str().unwrap_or("未命名");
                            let path = item["relative_path"].as_str().map(|p| self.resources.join(p));
                            ui.horizontal(|ui| {
                                if ui.add_enabled(path.as_ref().is_some_and(|p| p.exists()), egui::Button::new("导入工作副本")).clicked() { import = path; }
                                ui.label(name);ui.label(format!("{} 条",item["records"].as_u64().unwrap_or(0)));
                                if let Some(url) = item["source_url"].as_str() { ui.hyperlink_to("来源",url); }
                            });
                        }
                    });
                    if let Some(p) = import { self.request(Action::Import(vec![p]),ctx); }
                });
            }
            _ => {
                egui::CentralPanel::default().show(ctx,|ui|{
            ui.heading("迁移状态与使用边界");ui.label("当前为 Rust 工作副本管理预览。Aardio 仍是完整功能对照，默认入口保持原样。");ui.separator();
            ui.label("本版：本地导入、工作副本编辑、排序、标记、用户合并、格式转换、保存与恢复、反查及基础造词。");
            ui.label("待迁移：网络词库目录与更新、系统安装、微软短语和特殊数组、拆字/笔顺动画、字根图、虚拟键盘、托盘/全局热键、输入法与双拼。");
            ui.label("缺少：网络词库本地文件、字根字体和字根图、独立资源许可确认。不会用空词库或假数据填补。");ui.separator();
            ui.label("baselines/ 为原始导入；work/ 为工作文件；exports/ 为导出；backups/ 为唯一备份；project.json 为状态。请一并备份根目录。");ui.hyperlink_to("WubiLex 原项目及 MIT 许可证","https://github.com/aardio/wubi-lex");
        });
            }
        }
        self.dialogs(ctx);
    }
}
pub fn launch(root: PathBuf, resources: PathBuf, capture: Option<PathBuf>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400., 850.])
            .with_min_inner_size([1080., 680.]),
        ..Default::default()
    };
    eframe::run_native(
        "WubiLex Rust · 迁移预览",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, root, resources, capture)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(root: PathBuf) -> App {
        let mut a = App::load(root, PathBuf::new(), None);
        let mut table = flypy::parse(
            "---config@码表分类=主码\n---config@码表别名=用户\n甲\taaaa\n乙\tbbbb\n长码\tabcdef\n",
            "a.txt",
        )
        .unwrap();
        table.relative_path = "work/a.txt".into();
        a.store.as_mut().unwrap().project.tables.push(table);
        a.refresh();
        a
    }
    #[test]
    fn filtering_retains_hidden_selection_and_draft() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        a.select(1);
        a.draft.as_mut().unwrap().word = "未应用".into();
        a.code = "bb".into();
        a.refresh();
        assert_eq!(a.rows.len(), 1);
        assert_eq!(a.selected, Some(1));
        assert!(a.pending_edit());
        a.code.clear();
        a.refresh();
        assert_eq!(a.selected, Some(1));
    }
    #[test]
    fn draft_selection_and_close_are_guarded() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        let ctx = egui::Context::default();
        a.select(1);
        a.draft.as_mut().unwrap().word = "修改".into();
        a.request(Action::Select(2), &ctx);
        assert_eq!(a.selected, Some(1));
        assert!(matches!(a.pending, Some(Action::Select(2))));
        a.pending = None;
        a.request(Action::Close, &ctx);
        assert!(matches!(a.pending, Some(Action::Close)));
        a.apply().unwrap();
        a.pending = None;
        a.request(Action::Close, &ctx);
        assert!(a.close_confirm);
        assert!(a.dirty);
    }
    #[test]
    fn long_flypy_code_is_editable_and_identity_survives_reorder() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        a.select(3);
        a.draft.as_mut().unwrap().word = "长码修改".into();
        a.apply().unwrap();
        a.reorder("top").unwrap();
        assert_eq!(a.selected, Some(3));
        assert_eq!(
            a.store.as_ref().unwrap().project.tables[0].entries[0].code,
            "abcdef"
        );
    }
    #[test]
    fn conflict_does_not_clear_dirty_state_or_overwrite_external_file() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        a.dirty = true;
        assert!(a.save());
        a.select(1);
        a.draft.as_mut().unwrap().word = "修改".into();
        a.apply().unwrap();
        let p = a.store.as_ref().unwrap().resolve("work/a.txt").unwrap();
        fs::write(&p, b"external").unwrap();
        assert!(!a.save());
        assert!(a.dirty);
        assert_eq!(fs::read(p).unwrap(), b"external");
    }
}
