mod candidates;
mod cloud;
#[cfg(windows)]
mod hotkey;
mod schemes;
mod split;
mod sync;
use crate::jobs::{self, Job, Outcome, Worker};
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, Color32, RichText};
use egui_extras::{Column, TableBuilder};
use opencc_fmmseg::OpenccConfig;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use wubilex_rust::{
    algorithms, delivery, editor, flypy, formats,
    history::{Edit, History},
    installation,
    model::{Entry, Table},
    operations,
    storage::Store,
};

#[derive(Clone)]
enum Action {
    Select(u64),
    Edit(u64),
    Table(Option<usize>),
    Import(Vec<PathBuf>),
    Directory(PathBuf),
    Merge(PathBuf),
    Copy(usize),
    Reload,
    Close,
    Restore(String),
}
struct Notice {
    title: &'static str,
    body: String,
    location: Option<PathBuf>,
    failure: bool,
}
struct App {
    notice: Option<Notice>,
    shortcut_plan: Option<wubilex_rust::shortcuts::Plan>,
    shortcut_filter: String,
    library: schemes::Pane,
    sync: sync::Pane,
    candidates: candidates::Pane,
    split: Option<split::Dialog>,
    exact: bool,
    paste_list: Option<String>,
    #[cfg(windows)]
    hotkey: hotkey::Controls,
    direct_code: String,
    suggestions: Vec<String>,
    root: PathBuf,
    store: Option<Store>,
    error: String,
    message: String,
    tab: usize,
    selected_table: Option<usize>,
    selected: Option<u64>,
    selected_format: String,
    priority_rows: Vec<(u64, String, String)>,
    priority_rank: usize,
    priority_current: usize,
    priority_group: String,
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
    worker: Option<Worker>,
    close_after_job: bool,
    copy_job: bool,
    history: History,
    category: String,
    duplicate_mode: usize,
    marked: HashSet<u64>,
    batch_action: Option<String>,
    gbk: bool,
    new_entry_open: bool,
    new_entry: Entry,
    new_target: Option<usize>,
    show_sources: bool,
    properties_table: Option<usize>,
    word_conversion: Option<(String, Vec<Edit>)>,
    table_alias: String,
    table_category: String,
    preview: Option<delivery::Preview>,
    preview_open: bool,
    preview_code: String,
    preview_excluded: bool,
    preview_rows: Vec<usize>,
    install_plan: Option<(String, installation::Plan)>,
    install_open: bool,
    backup_items: Vec<wubilex_rust::storage::BackupInfo>,
    backup_selected: Option<String>,
    backup_preview: Option<wubilex_rust::storage::BackupPreview>,
    transfer_open: bool,
    transfer_target: String,
    transfer_moving: bool,
    create_table_open: bool,
    create_table_flypy: bool,
    install_exclude_phrases: bool,
    install_confirmation: Option<bool>,
    install_options_open: bool,
    sort_column: usize,
    sort_descending: bool,
    table_query: String,
    focus_query: bool,
    editor_open: bool,
    focus_editor: bool,
}

const ACCENT: Color32 = Color32::from_rgb(32, 106, 100);
const MUTED: Color32 = Color32::from_rgb(86, 99, 102);
const WORKSPACE: Color32 = Color32::from_rgb(252, 253, 253);
const SIDEBAR: Color32 = Color32::from_rgb(244, 247, 247);

fn matching_rows(
    project: &wubilex_rust::model::Project,
    rows: &[(usize, usize)],
    list: &str,
) -> HashSet<u64> {
    let words: HashSet<_> = list
        .lines()
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .collect();
    rows.iter()
        .map(|(ti, ei)| &project.tables[*ti].entries[*ei])
        .filter(|e| words.contains(e.word.as_str()))
        .map(|e| e.id)
        .collect()
}
fn results_focus_id() -> egui::Id {
    egui::Id::new("results_focus")
}

fn primary_button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(ACCENT),
    )
}

fn weak_note(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(MUTED).small());
}

fn warn_note(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .color(Color32::from_rgb(168, 92, 12))
            .small(),
    );
}

fn header_cell(
    ui: &mut egui::Ui,
    label: &str,
    sorted: Option<bool>,
    tooltip: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let text_rect = if sorted.is_some() {
        rect.with_max_x(rect.right() - 14.)
    } else {
        rect
    };
    let color = if sorted.is_some() {
        ACCENT
    } else {
        ui.visuals().strong_text_color()
    };
    ui.painter().with_clip_rect(text_rect).text(
        text_rect.left_center() + egui::vec2(3., 0.),
        egui::Align2::LEFT_CENTER,
        label,
        egui::TextStyle::Button.resolve(ui.style()),
        color,
    );
    if let Some(descending) = sorted {
        let center = egui::pos2(response.rect.right() - 9., response.rect.center().y + 1.);
        let (a, b, c) = if descending {
            (
                center + egui::vec2(-3., -2.),
                center + egui::vec2(3., -2.),
                center + egui::vec2(0., 2.),
            )
        } else {
            (
                center + egui::vec2(-3., 2.),
                center + egui::vec2(3., 2.),
                center + egui::vec2(0., -2.),
            )
        };
        ui.painter().add(egui::Shape::convex_polygon(
            vec![a, b, c],
            ACCENT,
            egui::Stroke::NONE,
        ));
    }
    response.on_hover_text(tooltip)
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        root: PathBuf,
        resources: PathBuf,
        capture: Option<PathBuf>,
        capture_selected: Option<u64>,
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
            s.spacing.item_spacing = egui::vec2(9., 6.);
            s.spacing.scroll.floating = false;
            s.spacing.scroll.bar_width = 7.;
            s.spacing.scroll.bar_inner_margin = 4.;
            s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(232, 238, 239);
            s.visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(42, 59, 65);
            s.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(43, 59, 66);
            s.visuals.widgets.inactive.bg_stroke =
                egui::Stroke::new(1., Color32::from_rgb(183, 203, 206));
            s.visuals.window_corner_radius = egui::CornerRadius::same(8);
            s.spacing.button_padding = egui::vec2(11., 5.);
            s.visuals.panel_fill = SIDEBAR;
            s.visuals.hyperlink_color = ACCENT;
            s.visuals.faint_bg_color = Color32::from_rgb(244, 248, 248);
            s.visuals.widgets.hovered.bg_fill = Color32::from_rgb(230, 239, 238);
            s.visuals.selection.bg_fill = Color32::from_rgb(205, 230, 226);
            s.visuals.selection.stroke = egui::Stroke::new(1., Color32::from_rgb(20, 79, 73));
            s.text_styles
                .insert(egui::TextStyle::Small, egui::FontId::proportional(13.));
            s.text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(16.));
            s.text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(16.));
        });
        let mut app = Self::load(root, resources, capture);
        if let Some(prefix) = std::env::args().skip_while(|s| s != "--code").nth(1) {
            app.code = prefix;
            app.filter_rows();
        }
        if std::env::args_os().any(|s| s == "--sync") {
            app.tab = 6;
            if app.sync.cloud.bound && std::env::args_os().any(|s| s == "--sync-check") {
                let req = wubilex_rust::github::Request::Compare(app.sync.cloud.repo.clone());
                app.start_job(Job::Github(req), &cc.egui_ctx);
            }
        }
        if app.capture.is_some()
            && std::env::args_os().any(|s| s == "--capture-shortcuts")
            && let Some(store) = &app.store
        {
            app.tab = 4;
            app.shortcut_filter = app.code.clone();
            app.shortcut_plan = wubilex_rust::shortcuts::preview(
                &store.project,
                &app.resources.join("lex/xhyx.lex.lzma"),
            )
            .ok();
        }
        if app.capture.is_some() && std::env::args_os().any(|s| s == "--presets") {
            app.add_scheme();
        }
        if app.capture.is_some()
            && let Some(id) = capture_selected
        {
            app.tab = 0;
            app.select(id);
            app.editor_open = true;
        }
        app
    }
    fn load(root: PathBuf, resources: PathBuf, capture: Option<PathBuf>) -> Self {
        let (store, error) = match Store::open(&root) {
            Ok(s) => (Some(s), String::new()),
            Err(e) => (None, format!("{e:#}")),
        };
        Self::with_store(root, resources, capture, store, error)
    }
    fn with_store(
        root: PathBuf,
        resources: PathBuf,
        capture: Option<PathBuf>,
        store: Option<Store>,
        error: String,
    ) -> Self {
        let catalog = fs::read(resources.join("manifest.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut app = Self {
            notice: None,
            shortcut_plan: None,
            shortcut_filter: String::new(),
            library: schemes::Pane {
                home: root.clone(),
                ..Default::default()
            },
            root,
            sync: sync::Pane::new(store.as_ref()),
            store,
            error,
            message: String::new(),
            tab: 0,
            candidates: Default::default(),
            split: None,
            exact: false,
            paste_list: None,
            #[cfg(windows)]
            hotkey: Default::default(),
            direct_code: String::new(),
            suggestions: vec![],
            selected_table: None,
            selected: None,
            selected_format: String::new(),
            priority_rows: vec![],
            priority_rank: 1,
            priority_current: 1,
            priority_group: String::new(),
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
            worker: None,
            close_after_job: false,
            copy_job: false,
            history: History::default(),
            category: String::new(),
            duplicate_mode: 0,
            marked: HashSet::new(),
            batch_action: None,
            gbk: false,
            new_entry_open: false,
            new_entry: Entry::default(),
            new_target: None,
            show_sources: false,
            properties_table: None,
            word_conversion: None,
            table_alias: String::new(),
            table_category: String::new(),
            preview: None,
            preview_open: false,
            preview_code: String::new(),
            preview_excluded: false,
            preview_rows: vec![],
            install_plan: None,
            install_open: false,
            backup_items: vec![],
            backup_selected: None,
            backup_preview: None,
            transfer_open: false,
            transfer_target: String::new(),
            transfer_moving: false,
            create_table_open: false,
            create_table_flypy: true,
            install_exclude_phrases: false,
            install_confirmation: None,
            install_options_open: false,
            sort_column: 0,
            sort_descending: false,
            table_query: String::new(),
            focus_query: false,
            editor_open: false,
            focus_editor: false,
        };
        app.refresh();
        app
    }
    fn output_scope(&self) -> Option<usize> {
        if self.tab == 4 {
            None
        } else {
            self.selected_table
        }
    }
    fn pending_edit(&self) -> bool {
        self.draft != self.original
    }
    fn refresh(&mut self) {
        self.library.update_label(self.store.as_ref());
        self.candidates.invalidate();
        self.filter_rows();
    }
    fn filter_rows(&mut self) {
        self.rows.clear();
        let Some(s) = &self.store else {
            return;
        };
        let code = self.code.trim().to_lowercase();
        let word = self.word.trim().to_lowercase();
        let mut prefix: HashMap<String, usize> = HashMap::new();
        let mut exact: HashMap<String, usize> = HashMap::new();
        let key = |ti: usize, t: &Table, e: &Entry, full: bool| {
            if t.format == "lex" {
                format!("lex:{ti}:{}", e.code)
            } else {
                format!(
                    "flypy:{}",
                    if full {
                        e.code.clone()
                    } else {
                        flypy::candidate_key(&e.code)
                    }
                )
            }
        };
        if self.duplicate_mode != 0 {
            for (ti, t) in s.project.tables.iter().enumerate().filter(|(ti, t)| {
                self.selected_table.is_none_or(|i| i == *ti)
                    && (self.category.is_empty() || t.category == self.category)
            }) {
                for e in t.entries.iter().filter(|e| !e.deleted) {
                    *prefix.entry(key(ti, t, e, false)).or_default() += 1;
                    *exact.entry(key(ti, t, e, true)).or_default() += 1;
                }
            }
        }
        for (ti, t) in s.project.tables.iter().enumerate() {
            if self.selected_table.is_some_and(|i| i != ti) {
                continue;
            }
            if !self.category.is_empty() && t.category != self.category {
                continue;
            }
            for (ei, e) in t.entries.iter().enumerate() {
                if self.duplicate_mode != 0 && e.deleted {
                    continue;
                }
                let duplicates = match self.duplicate_mode {
                    1 => prefix.get(&key(ti, t, e, false)).copied().unwrap_or(0) > 1,
                    2 => exact.get(&key(ti, t, e, true)).copied().unwrap_or(0) > 1,
                    3 => prefix.get(&key(ti, t, e, false)).copied().unwrap_or(0) <= 1,
                    _ => true,
                };
                if !duplicates {
                    continue;
                }
                let matched = |value: &str, needle: &str| {
                    if needle.is_empty() {
                        true
                    } else if self.exact {
                        value.to_lowercase() == needle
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
        self.sort_rows();
    }
    fn sort_rows(&mut self) {
        if self.sort_column == 0 {
            return;
        }
        let Some(store) = &self.store else {
            return;
        };
        let column = self.sort_column;
        if matches!(column, 8 | 10 | 11) {
            self.candidates.prepare_positions(&store.project);
        }
        let descending = self.sort_descending;
        self.rows.sort_by(|&(at, ae), &(bt, be)| {
            let a = &store.project.tables[at];
            let b = &store.project.tables[bt];
            let ea = &a.entries[ae];
            let eb = &b.entries[be];
            let order = match column {
                2 => ea.code.cmp(&eb.code),
                3 => ea.word.cmp(&eb.word),
                4 => a.alias.cmp(&b.alias),
                5 => (ea.deleted, ea.fixed).cmp(&(eb.deleted, eb.fixed)),
                6 => a.category.cmp(&b.category),
                7 => ea.source_line.cmp(&eb.source_line),
                8 => self
                    .candidates
                    .position(ea.id)
                    .weight
                    .cmp(&self.candidates.position(eb.id).weight),
                10 => self
                    .candidates
                    .position(ea.id)
                    .local
                    .cmp(&self.candidates.position(eb.id).local),
                11 => self
                    .candidates
                    .position(ea.id)
                    .exact
                    .cmp(&self.candidates.position(eb.id).exact),
                9 => (if ea.source_path.is_empty() {
                    &a.source_path
                } else {
                    &ea.source_path
                })
                .cmp(if eb.source_path.is_empty() {
                    &b.source_path
                } else {
                    &eb.source_path
                }),
                _ => std::cmp::Ordering::Equal,
            };
            if descending { order.reverse() } else { order }
        });
    }
    fn sort_by_column(&mut self, column: usize) {
        if column == 1 || (self.sort_column == column && self.sort_descending) {
            self.sort_column = 0;
            self.sort_descending = false;
        } else if self.sort_column == column {
            self.sort_descending = true;
        } else {
            self.sort_column = column;
            self.sort_descending = false;
        }
        self.filter_rows();
    }
    fn select(&mut self, id: u64) {
        self.selected = Some(id);
        let table = self.store.as_ref().and_then(|s| {
            s.project
                .tables
                .iter()
                .find(|t| t.entries.iter().any(|e| e.id == id))
        });
        self.selected_format = table.map(|t| t.format.clone()).unwrap_or_default();
        self.original = table
            .and_then(|t| t.entries.iter().find(|e| e.id == id))
            .cloned();
        self.draft = self.original.clone();
        self.priority_rows = table
            .and_then(|t| {
                operations::candidate_indices(t, id).ok().map(|indices| {
                    indices
                        .into_iter()
                        .map(|i| {
                            let e = &t.entries[i];
                            (e.id, e.word.clone(), e.code.clone())
                        })
                        .collect()
                })
            })
            .unwrap_or_default();
        self.priority_current = self
            .priority_rows
            .iter()
            .position(|(i, _, _)| *i == id)
            .map(|i| i + 1)
            .unwrap_or(1);
        self.priority_rank = self.priority_current;
        self.priority_group = self
            .original
            .as_ref()
            .map(|e| {
                if self.selected_format == "lex" {
                    e.code.clone()
                } else {
                    flypy::candidate_key(&e.code)
                }
            })
            .unwrap_or_default();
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
        operations::validate_entry(&table.format, &e)?;
        let index = table.entries.iter().position(|v| v.id == e.id).unwrap();
        let before = table.entries[index].clone();
        if before == e {
            return Ok(());
        }
        let mut checked = table.clone();
        checked.entries[index] = e.clone();
        formats::write(&checked, &checked.format)?;
        self.history.record(Edit::Entry {
            table: table.relative_path.clone(),
            index,
            before: Some(before),
            after: Some(e.clone()),
        });
        table.entries[index] = e.clone();
        self.select(e.id);
        self.dirty = true;
        self.refresh();
        Ok(())
    }
    fn request(&mut self, a: Action, ctx: &egui::Context) {
        if self.worker.is_some() {
            self.message = "请等待当前任务完成，或请求取消".into();
            return;
        }
        match a {
            Action::Edit(id) if self.selected == Some(id) => {
                self.editor_open = true;
                self.focus_editor = true;
                ctx.request_repaint();
                return;
            }
            Action::Select(id) if self.selected == Some(id) => return,
            _ => {}
        }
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
                Action::Edit(id) => {
                    self.select(id);
                    self.editor_open = true;
                    self.focus_editor = true;
                    ctx.request_repaint();
                }
                Action::Table(i) => {
                    if let Some(table) = i
                        && self.selected_table != i
                        && let Some(id) = self.selected
                        && self.store.as_ref().is_some_and(|s| {
                            !s.project.tables[table].entries.iter().any(|e| e.id == id)
                        })
                    {
                        self.selected = None;
                        self.original = None;
                        self.draft = None;
                        self.editor_open = false;
                        self.focus_editor = false;
                    }
                    self.selected_table = i;
                    self.query_due = None;
                    self.filter_rows();
                }
                Action::Import(paths) => self.start_job(Job::Import(paths, self.gbk), ctx),
                Action::Directory(p) => self.start_job(Job::Directory(p), ctx),
                Action::Merge(p) => self.start_job(Job::Merge(p, self.gbk), ctx),
                Action::Copy(i) => {
                    self.start_job(Job::Copy(i), ctx);
                }
                Action::Reload => {
                    if self.dirty {
                        self.close_confirm = true;
                        self.pending = Some(Action::Reload);
                    } else {
                        self.start_job(Job::Reload, ctx);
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
                    self.start_job(Job::Restore(self.root.clone(), b), ctx);
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.error = format!("{e:#}");
        }
    }
    #[cfg(test)]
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
        self.change_order(Some(mode), 0)
    }
    fn set_priority(&mut self, rank: usize) -> Result<()> {
        ensure!(!self.pending_edit(), "先应用或放弃编辑草稿，再调整优先级");
        self.change_order(None, rank)
    }
    fn change_order(&mut self, mode: Option<&str>, rank: usize) -> Result<()> {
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
        let before: Vec<_> = t.entries.iter().map(|e| e.id).collect();
        let affected = t.entries.iter().find(|e| e.id == id).unwrap().code.clone();
        let old_weights: Vec<_> = t
            .entries
            .iter()
            .filter(|e| t.format == "lex" && e.code == affected)
            .map(|e| (e.id, e.weight))
            .collect();
        let changed = if let Some(mode) = mode {
            operations::reorder(t, id, mode)?
        } else {
            operations::set_priority(t, id, rank)?
        };
        if changed {
            self.history.record(Edit::Order {
                table: t.relative_path.clone(),
                before,
                after: t.entries.iter().map(|e| e.id).collect(),
                old_weights,
                new_weights: t
                    .entries
                    .iter()
                    .filter(|e| t.format == "lex" && e.code == affected)
                    .map(|e| (e.id, e.weight))
                    .collect(),
            });
            self.dirty = true;
        }

        self.select(id);
        self.refresh();
        if mode.is_none() {
            self.message = if changed {
                format!(
                    "已调整为第 {} 位，仅更新当前候选组；可撤销，保存后写入工作副本",
                    rank + 1
                )
            } else {
                "候选名次未变，未改动权重".into()
            };
        }
        Ok(())
    }
    fn start_job(&mut self, job: Job, ctx: &egui::Context) {
        if self.worker.is_some() {
            return;
        }
        if matches!(job, Job::SystemInstall(..)) {
            self.message.clear();
        }
        self.copy_job = matches!(job, Job::Copy(_));
        self.error.clear();
        self.worker = Some(jobs::start(
            self.store.take(),
            self.root.clone(),
            job,
            ctx.clone(),
        ));
    }
    fn queue_save(&mut self, ctx: &egui::Context) {
        if self.pending_edit()
            && let Err(e) = self.apply()
        {
            self.error = format!("{e:#}");
            return;
        }
        self.start_job(Job::Save, ctx);
    }
    fn reset_loaded(&mut self) {
        self.dirty = false;
        self.history.reset(false);
        self.selected_table = None;
        self.selected = None;
        self.original = None;
        self.draft = None;
        self.marked.clear();
        self.install_plan = None;
        self.preview = None;
        self.split = None;
        self.editor_open = false;
    }
    fn poll_job(&mut self, ctx: &egui::Context) {
        let finished = self
            .worker
            .as_ref()
            .and_then(|w| w.receiver.try_recv().ok());
        if let Some(done) = finished {
            let system_operation = self.worker.take().and_then(|w| w.system_operation);
            self.store = done.store;
            self.sync.reset(None);
            self.sync.cloud.invalidate();
            match done.result {
                Ok(Outcome::Github(result)) => {
                    use wubilex_rust::github::Response;
                    match result {
                        Response::Reviewed(v) => {
                            self.sync.cloud.repo = v.binding.repo.clone();
                            self.sync.cloud.bound = true;
                            self.sync.cloud.review = Some(v);
                            self.message = "已核对 GitHub 私有仓库".into();
                        }
                        Response::Unbound => {
                            self.sync.cloud = Default::default();
                            self.message = "已解除绑定，未删除本机或云端数据".into();
                        }
                        Response::Pulled(plan) => {
                            self.reset_loaded();
                            self.sync.reset(plan.map(std::sync::Arc::new));
                            self.sync.from_backup = self.sync.preview.is_some();
                            self.message =
                                "已拉取并保存方案。旧方案保留在本机，微软五笔未改变。".into();
                        }
                    }
                }
                Ok(Outcome::Switched(name)) => {
                    let closing = self.close_after_job;
                    let root = self.store.as_ref().unwrap().root.clone();
                    let mut next = Self::with_store(
                        root,
                        self.resources.clone(),
                        None,
                        self.store.take(),
                        String::new(),
                    );
                    next.library.home = self.library.home.clone();
                    next.library.active = name;
                    next.library.main_label = self.library.main_label.clone();
                    next.library.reveal = true;
                    next.close_after_job = closing;
                    next.message = "已打开方案，系统词库未改变".into();
                    #[cfg(windows)]
                    {
                        std::mem::swap(&mut next.hotkey, &mut self.hotkey);
                    }
                    *self = next;
                }
                Ok(Outcome::Preset(name, path)) => {
                    self.library.name = name;
                    self.library.dialog = Some(schemes::Dialog::Name(
                        wubilex_rust::schemes::Mode::Import(path),
                    ));
                }
                Ok(Outcome::Shortcuts(plan)) => {
                    self.shortcut_filter.clear();
                    self.shortcut_plan = Some(plan);
                }
                Ok(Outcome::SyncPreview(plan)) => self.sync.reset(Some(plan)),
                Ok(Outcome::Changed(message)) => {
                    self.dirty = true;
                    self.history.reset(true);
                    self.message = message;
                    if self.copy_job {
                        self.selected_table =
                            self.store.as_ref().map(|s| s.project.tables.len() - 1);
                        self.selected = None;
                        self.original = None;
                        self.draft = None;
                    } else if let Some(id) = self.selected {
                        self.select(id);
                    }
                }
                Ok(Outcome::Saved(n)) => {
                    self.dirty = false;
                    self.history.mark_saved();
                    self.save_preview = false;
                    self.install_open = false;
                    self.message = format!("已保存，新增 {n} 份备份；项目事务完成");
                    if self.close_confirm {
                        self.close_confirm = false;
                        let a = self.pending.take().unwrap_or(Action::Close);
                        self.perform(a, ctx);
                    }
                }
                Ok(Outcome::Reloaded) => {
                    self.reset_loaded();
                    self.message = "已重新加载方案".into();
                }
                Ok(Outcome::Split(data, selected)) => {
                    let mut dialog = split::Dialog::new(data, selected);
                    if let Some(previous) = self.split.take() {
                        dialog.keep_name(previous);
                    }
                    self.split = Some(dialog);
                }
                Ok(Outcome::Installed(receipt)) => {
                    let title = if receipt.restored {
                        "微软五笔词库已还原"
                    } else {
                        "微软五笔安装成功"
                    };
                    let body = format!(
                        "已写入并校验 {} 个文件，文件权限已恢复。\n\n请先保存其他程序的工作，再注销 Windows 并重新登录，让输入法重新加载词库。",
                        receipt.targets
                    );
                    self.message = title.into();
                    self.install_open = false;
                    self.notice = Some(Notice {
                        title,
                        body,
                        location: Some(self.root.join(receipt.report)),
                        failure: false,
                    });
                }
                Ok(Outcome::Shared(title, body, relative)) => {
                    self.message = title.into();
                    self.notice = Some(Notice {
                        title,
                        body,
                        location: Some(self.root.join(relative)),
                        failure: false,
                    });
                }
                Ok(Outcome::Exported(message)) => {
                    self.split = None;
                    self.message = message;
                    self.export_open = false;
                }
                Ok(Outcome::BackupPreview(p)) => self.backup_preview = Some(p),
                Ok(Outcome::Preview(p)) => {
                    self.preview_rows = (0..p.entries.len()).collect();
                    self.preview = Some(p);
                    self.preview_open = true;
                    self.preview_excluded = false;
                    self.preview_code.clear();
                }
                Ok(Outcome::WordConversion(alias, edits)) => {
                    if edits.is_empty() {
                        self.message = format!("「{alias}」没有需要转换的词条");
                    } else {
                        self.word_conversion = Some((alias, edits));
                    }
                }
                Ok(Outcome::Installation(path, plan)) => {
                    self.install_plan = Some((path, *plan));
                    self.install_open = true;
                }
                Err(e) => {
                    self.error = format!("{e:#}");
                    if let Some(restore) = system_operation {
                        let title = if restore {
                            "未能确认还原成功"
                        } else {
                            "未能确认安装成功"
                        };
                        self.message.clear();
                        self.notice = Some(Notice {
                            title,
                            body: self.error.clone(),
                            location: None,
                            failure: true,
                        });
                    }
                }
            }
            self.refresh();
            if system_operation.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                    egui::UserAttentionType::Informational,
                ));
            }
            if self.close_after_job && self.notice.is_none() {
                self.close_after_job = false;
                self.request(Action::Close, ctx);
            }
        }
    }
    fn undo(&mut self, redo: bool) {
        let result = (|| -> Result<()> {
            ensure!(!self.pending_edit(), "请先处理编辑草稿");
            let s = self.store.as_mut().context("项目不可用")?;
            let table_path = self
                .selected_table
                .and_then(|i| s.project.tables.get(i))
                .map(|t| t.relative_path.clone());
            if redo {
                self.history.redo(&mut s.project)?;
            } else {
                self.history.undo(&mut s.project)?;
            }
            if !self.marked.is_empty() {
                let existing: HashSet<_> = s
                    .project
                    .tables
                    .iter()
                    .flat_map(|t| t.entries.iter().map(|e| e.id))
                    .collect();
                self.marked.retain(|id| existing.contains(id));
            }
            self.selected_table = table_path.and_then(|path| {
                s.project
                    .tables
                    .iter()
                    .position(|t| t.relative_path == path)
            });
            self.dirty = self.history.changed();
            if let Some(id) = self.selected {
                self.select(id);
                self.selected = self.original.as_ref().map(|e| e.id);
            }
            self.refresh();
            Ok(())
        })();
        if let Err(e) = result {
            self.error = format!("{e:#}");
        }
    }
    fn batch(&mut self, action: &str) -> Result<()> {
        ensure!(!self.pending_edit(), "请先处理编辑草稿");
        let s = self.store.as_mut().context("项目不可用")?;
        let mut edits = vec![];
        for t in &s.project.tables {
            for (index, e) in t
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| self.marked.contains(&e.id))
            {
                ensure!(
                    !matches!(action, "fixed" | "unfixed") || t.format == "flypy",
                    "固顶只适用于小鹤表；请重新选择"
                );
                let mut after = e.clone();
                match action {
                    "delete" => after.deleted = true,
                    "restore" => after.deleted = false,
                    "fixed" => after.fixed = true,
                    "unfixed" => after.fixed = false,
                    _ => anyhow::bail!("未知批量操作"),
                };
                if after != *e {
                    edits.push(Edit::Entry {
                        table: t.relative_path.clone(),
                        index,
                        before: Some(e.clone()),
                        after: Some(after),
                    });
                }
            }
        }
        let n = edits.len();
        for t in &s.project.tables {
            let patches: Vec<_> = edits
                .iter()
                .filter(|edit| matches!(edit,Edit::Entry{table,..} if *table==t.relative_path))
                .collect();
            if !patches.is_empty() {
                let mut checked = t.clone();
                for edit in patches {
                    if let Edit::Entry {
                        index,
                        after: Some(e),
                        ..
                    } = edit
                    {
                        checked.entries[*index] = e.clone();
                    }
                }
                formats::write(&checked, &checked.format)?;
            }
        }
        for edit in &edits {
            if let Edit::Entry {
                table,
                index,
                after: Some(e),
                ..
            } = edit
            {
                *s.project
                    .tables
                    .iter_mut()
                    .find(|t| t.relative_path == *table)
                    .unwrap()
                    .entries
                    .get_mut(*index)
                    .unwrap() = e.clone();
            }
        }
        if n > 0 {
            self.history.record(Edit::Batch(edits));
            self.dirty = true;
        }
        if let Some(id) = self.selected {
            self.select(id);
        }
        self.refresh();
        self.message = format!("已处理 {n} 条，可撤销");
        Ok(())
    }
    fn apply_word_conversion(&mut self, edits: Vec<Edit>) -> Result<()> {
        ensure!(!self.pending_edit(), "请先处理编辑草稿");
        let store = self.store.as_mut().context("项目不可用")?;
        let count = edits.len();
        let edit = Edit::Batch(edits);
        edit.apply_forward(&mut store.project)?;
        self.history.record(edit);
        self.dirty = true;
        if let Some(id) = self.selected {
            self.select(id);
        }
        self.refresh();
        self.message = format!("已转换 {count} 条，可撤销");
        Ok(())
    }

    fn transfer_selected(&mut self) -> Result<()> {
        ensure!(!self.pending_edit(), "请先应用或放弃编辑草稿");
        let store = self.store.as_mut().context("项目不可用")?;
        let edit = editor::transfer(
            &store.project,
            &self.marked,
            &self.transfer_target,
            self.transfer_moving,
        )?;
        let copied = if let Edit::Batch(patches) = &edit {
            patches.iter().find_map(|patch| {
                if let Edit::Entry {
                    table,
                    after: Some(e),
                    ..
                } = patch
                {
                    (*table == self.transfer_target).then_some(e.id)
                } else {
                    None
                }
            })
        } else {
            None
        };
        edit.apply_forward(&mut store.project)?;
        self.history.record(edit);
        self.dirty = true;
        self.message = format!(
            "已{} {} 条，可撤销",
            if self.transfer_moving {
                "移动"
            } else {
                "复制"
            },
            self.marked.len()
        );
        self.marked.clear();
        self.selected_table = store
            .project
            .tables
            .iter()
            .position(|t| t.relative_path == self.transfer_target);
        if let Some(id) = copied {
            self.select(id);
        }
        self.refresh();
        Ok(())
    }
    fn create_table(&mut self) -> Result<()> {
        ensure!(!self.pending_edit(), "请先处理编辑草稿");
        ensure!(
            !self.table_alias.trim().is_empty()
                && !self.table_alias.contains(['\r', '\n', '\0'])
                && !self.table_category.contains(['\r', '\n', '\0']),
            "名称/分类无效"
        );
        let store = self.store.as_mut().context("项目不可用")?;
        let format = if self.create_table_flypy {
            "flypy"
        } else {
            "lex"
        };
        let table = Table {
            alias: self.table_alias.clone(),
            category: self.table_category.clone(),
            format: format.into(),
            relative_path: format!(
                "work/{}.{}",
                uuid::Uuid::new_v4(),
                if self.create_table_flypy {
                    "txt"
                } else {
                    "lex"
                }
            ),
            ..Default::default()
        };
        formats::write(&table, format)?;
        let index = store.project.tables.len();
        let edit = Edit::NewTable { index, table };
        edit.apply_forward(&mut store.project)?;
        self.history.record(edit);
        self.selected_table = Some(index);
        self.selected = None;
        self.original = None;
        self.draft = None;
        self.dirty = true;
        self.refresh();
        Ok(())
    }
    fn suggested_table(&self) -> Option<usize> {
        let tables = &self.store.as_ref()?.project.tables;
        self.selected_table
            .or_else(|| {
                tables
                    .iter()
                    .position(|t| t.alias.rsplit(" - ").next() == Some("用户"))
            })
            .or_else(|| (tables.len() == 1).then_some(0))
    }
    fn add_entry(&mut self) -> Result<()> {
        let i = self
            .new_target
            .or(self.selected_table)
            .context("请选择要写入的分表")?;
        let s = self.store.as_mut().context("项目不可用")?;
        operations::validate_entry(&s.project.tables[i].format, &self.new_entry)?;
        let mut entry = self.new_entry.clone();
        entry.id = s.project.next_id();
        let id = entry.id;
        let t = &mut s.project.tables[i];
        let index = t.entries.len();
        let mut checked = t.clone();
        checked.entries.push(entry.clone());
        formats::write(&checked, &checked.format)?;
        self.history.record(Edit::Entry {
            table: t.relative_path.clone(),
            index,
            before: None,
            after: Some(entry.clone()),
        });
        t.entries.push(entry);
        self.dirty = true;
        self.new_entry_open = false;
        self.new_target = None;
        if self.selected_table.is_some() {
            self.selected_table = Some(i);
        }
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
                    if ui.button("保存并继续").clicked() {
                        self.queue_save(ctx);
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
                        ui.label(format!(
                            "项目内保存 {} 组跨表候选排序",
                            s.project.rankings.len()
                        ));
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
                        let save = primary_button(ui, self.store.is_some(), "确认保存工作副本");
                        if save.clicked() {
                            self.queue_save(ctx);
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
                    ui.label(
                        self.output_scope()
                            .and_then(|i| self.store.as_ref()?.project.tables.get(i))
                            .map(|t| format!("导出范围：当前码表 {}", t.alias))
                            .unwrap_or_else(|| "导出范围：全部码表".into()),
                    );
                    let format_label = |fmt: &str| -> &'static str {
                        match fmt {
                            "lex" => "微软 lex（默认）",
                            "flypy" => "小鹤 txt（当前表）",
                            "flypy-all" => "小鹤 txt（全部表 → 目录）",
                            "project" => "完整项目 JSON",
                            "text" => "纯文本（编码 + 词条）",
                            "reverse" => "反查结果文本",
                            "json" => "候选数组 JSON",
                            "csv" => "候选数组 CSV",
                            "lzma" => "lex（LZMA 压缩）",
                            _ => "未知格式",
                        }
                    };
                    ui.horizontal(|ui| {
                        ui.label("文件名");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.export_name)
                                .desired_width(ui.available_width()),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label("格式");
                        egui::ComboBox::from_id_salt("export_format")
                            .selected_text(format_label(&self.export_format))
                            .show_ui(ui, |ui| {
                                for fmt in [
                                    "lex",
                                    "flypy",
                                    "flypy-all",
                                    "project",
                                    "text",
                                    "reverse",
                                    "json",
                                    "csv",
                                    "lzma",
                                ] {
                                    let label = format_label(fmt);
                                    if ui
                                        .selectable_value(
                                            &mut self.export_format,
                                            fmt.into(),
                                            label,
                                        )
                                        .clicked()
                                    {
                                        self.export_name = match fmt {
                                            "flypy-all" => "小鹤导出".into(),
                                            "project" => "项目导出.json".into(),
                                            "flypy" | "text" => "码表导出.txt".into(),
                                            "reverse" => "反查导出.txt".into(),
                                            "lzma" => "码表导出.lex.lzma".into(),
                                            _ => format!("码表导出.{fmt}"),
                                        };
                                    }
                                }
                            });
                    });
                    ui.label(
                        "仅全部表合并导出微软格式时应用跨表候选排序。CSV/JSON 无权重或标记字段。",
                    );
                    ui.checkbox(
                        &mut self.export_skip_unsupported,
                        "微软 lex 导出排除直通宏、超长/特殊编码，同时另存不兼容项报告",
                    );
                    if primary_button(ui, true, "生成导出文件").clicked() {
                        if self.pending_edit()
                            && let Err(e) = self.apply()
                        {
                            self.error = format!("{e:#}");
                        } else {
                            self.start_job(
                                Job::Export(
                                    self.output_scope(),
                                    self.export_format.clone(),
                                    self.export_name.clone(),
                                    self.export_skip_unsupported,
                                ),
                                ctx,
                            );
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
                    if self.backup_items.is_empty() {
                        ui.label("尚无备份。首次保存后再次修改并保存会创建备份。");
                    }
                    let mut picked = None;
                    egui::ScrollArea::vertical()
                        .max_height(280.)
                        .show(ui, |ui| {
                            for b in &self.backup_items {
                                let age = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .unwrap_or_default()
                                    .as_millis()
                                    .saturating_sub(b.created_ms)
                                    / 60000;
                                let when = if b.created_ms == 0 {
                                    "早期备份".into()
                                } else if age < 60 {
                                    format!("{age} 分钟前")
                                } else if age < 1440 {
                                    format!("{} 小时前", age / 60)
                                } else {
                                    format!("{} 天前", age / 1440)
                                };
                                ui.horizontal(|ui| {
                                    if ui
                                        .selectable_label(
                                            self.backup_selected.as_ref() == Some(&b.path),
                                            format!("{} · {when} · {}", b.reason, b.target),
                                        )
                                        .on_hover_text(&b.path)
                                        .clicked()
                                    {
                                        picked = Some(b.path.clone());
                                    }
                                });
                            }
                        });
                    if let Some(path) = picked {
                        self.backup_selected = Some(path.clone());
                        self.backup_preview = None;
                        self.start_job(Job::BackupPreview(path), ctx);
                    }
                    if let Some(path) = &self.backup_selected {
                        ui.label(format!("将恢复：{path}；当前内容先备份。"));
                    }
                    if let Some(p) = &self.backup_preview {
                        ui.label(format!(
                            "范围：{} 张表 / {} 条；{}",
                            p.tables,
                            p.entries,
                            if p.checksum_verified {
                                "SHA-256 已验证"
                            } else {
                                "早期备份无校验记录，格式已验证"
                            }
                        ));
                        if !p.restorable {
                            ui.label("此文件为导出或安装演练备份，请在其对应流程处理。");
                        }
                    }
                    if ui
                        .add_enabled(
                            self.backup_preview.as_ref().is_some_and(|p| {
                                p.restorable && (self.store.is_some() || p.target == "project.json")
                            }),
                            egui::Button::new("恢复选中的备份"),
                        )
                        .clicked()
                    {
                        let path = self.backup_selected.clone().unwrap();
                        self.request(Action::Restore(path), ctx);
                    }
                    if ui.button("关闭备份列表").clicked() {
                        self.backups_open = false;
                    }
                });
        }
    }
    fn extra_dialogs(&mut self, ctx: &egui::Context) {
        if self.install_options_open {
            egui::Modal::new(egui::Id::new("installation_options")).show(ctx, |ui| {
                ui.heading("高级 · 仅安装主词库");
                ui.label("如需同时安装用户短语，请取消并选择「安装到微软五笔」。");
                ui.label(
                    self.output_scope()
                        .and_then(|i| self.store.as_ref()?.project.tables.get(i))
                        .map(|t| format!("范围：当前码表 {}", t.alias))
                        .unwrap_or_else(|| "范围：全部码表".into()),
                );
                ui.label(
                    "此步只预览并备份原件，不修改系统文件。未选择排除时，不支持的编码会阻止安装。",
                );
                ui.checkbox(
                    &mut self.export_skip_unsupported,
                    "明确排除微软 lex 不支持的直通宏、长码/特殊编码，另存完整报告",
                );
                ui.checkbox(
                    &mut self.install_exclude_phrases,
                    "明确排除需要短语转换的编码，另存完整报告",
                );
                if ui.button("只读预览并生成安装计划").clicked() {
                    self.install_options_open = false;
                    self.start_job(
                        Job::Installation(
                            self.output_scope(),
                            self.export_skip_unsupported,
                            self.install_exclude_phrases,
                        ),
                        ctx,
                    );
                }
                if ui.button("取消").clicked() {
                    self.install_options_open = false;
                }
            });
        }
        if let Some(restore) = self.install_confirmation {
            egui::Modal::new(egui::Id::new("system_install_confirm")).show(ctx,|ui| {
                ui.heading(if restore {"还原 Windows 系统词库"} else {"安装到 Windows 系统词库"});
                ui.label("此操作会请求管理员授权并修改下列系统文件。保留独立备份和原权限，失败时尝试恢复。完成后请注销并重新登录，以重新加载输入法。");
                if let Some((path,plan))=&self.install_plan {
                    ui.label(format!("主词库 {} 条，用户短语 {} 条，排除不兼容项 {} 条，另行排除短语 {} 条。",plan.records,plan.phrases.as_ref().map_or(0,|p|p.records),plan.incompatible,plan.phrase_excluded_count));
                    for target in &plan.targets {ui.label(&target.source);}
                    ui.label(format!("备份与报告：{path}"));
                }
                if ui.button(if restore {"确认还原并请求管理员授权"} else {"确认安装并请求管理员授权"}).clicked()
                    && let Some((path,_))=&self.install_plan {let job=Job::SystemInstall(path.clone(),restore);self.install_confirmation=None;self.install_open=false;self.start_job(job,ctx);
                }
                if ui.button("取消").clicked() {self.install_confirmation=None;}
            });
        }
        if self.create_table_open {
            egui::Modal::new(egui::Id::new("create_table")).show(ctx, |ui| {
                ui.heading("新建码表");
                ui.text_edit_singleline(&mut self.table_alias);
                ui.label("分类");
                ui.text_edit_singleline(&mut self.table_category);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.create_table_flypy, true, "小鹤 txt");
                    ui.radio_value(&mut self.create_table_flypy, false, "微软 lex");
                });
                if ui.button("创建独立码表").clicked() {
                    match self.create_table() {
                        Ok(()) => self.create_table_open = false,
                        Err(e) => self.error = format!("{e:#}"),
                    }
                }
                if ui.button("取消").clicked() {
                    self.create_table_open = false;
                }
            });
        }
        if self.transfer_open {
            egui::Modal::new(egui::Id::new("transfer_entries")).show(ctx,|ui| {
                ui.heading(if self.transfer_moving {"移动词条到码表"} else {"复制词条到码表"});
                ui.label(format!("共 {} 条选中词条（包含筛选隐藏的选择）；原权重、标记与顺序完整保留。格式不兼容时整体拒绝。",self.marked.len()));
                if let Some(store)=&self.store { egui::ComboBox::from_id_salt("transfer_target").selected_text(store.project.tables.iter().find(|t|t.relative_path==self.transfer_target).map(|t|t.alias.as_str()).unwrap_or("选择目标码表")).show_ui(ui,|ui|{ for table in &store.project.tables { ui.selectable_value(&mut self.transfer_target,table.relative_path.clone(),format!("{} · {}",table.alias,table.format)); } }); }
                if ui.button("确认并应用（可撤销）").clicked() { match self.transfer_selected() { Ok(())=>self.transfer_open=false,Err(e)=>self.error=format!("{e:#}") } }
                if ui.button("取消").clicked() { self.transfer_open=false; }
            });
        }
        if self.new_entry_open {
            egui::Modal::new(egui::Id::new("new_entry")).show(ctx, |ui| {
                ui.heading("新增词条");
                if let Some(store) = &self.store {
                    let before = self.new_target;
                    ui.label("写入分表");
                    egui::ComboBox::from_id_salt("new_target")
                        .width(270.)
                        .selected_text(
                            self.new_target
                                .and_then(|i| store.project.tables.get(i))
                                .map_or("请选择分表", |t| t.alias.as_str()),
                        )
                        .show_ui(ui, |ui| {
                            for (i, t) in store.project.tables.iter().enumerate() {
                                ui.selectable_value(&mut self.new_target, Some(i), &t.alias);
                            }
                        });
                    if before != self.new_target {
                        self.new_entry.fixed = false;
                        self.new_entry.weight = None;
                    }
                }
                ui.label("编码");
                let code_changed = ui.text_edit_singleline(&mut self.new_entry.code).changed();
                ui.label("词条");
                let word_changed = ui.text_edit_singleline(&mut self.new_entry.word).changed();
                if code_changed || word_changed {
                    self.update_suggestions();
                }
                for line in &self.suggestions {
                    ui.label(line);
                }

                let flypy = self
                    .new_target
                    .and_then(|i| {
                        self.store
                            .as_ref()
                            .map(|s| s.project.tables[i].format == "flypy")
                    })
                    .unwrap_or(false);
                if flypy {
                    ui.checkbox(&mut self.new_entry.fixed, "固顶 #固");
                } else {
                    let mut automatic = self.new_entry.weight.is_none();
                    if ui.checkbox(&mut automatic, "自动权重").changed() {
                        self.new_entry.weight = if automatic { None } else { Some(0) };
                    }
                    if let Some(w) = &mut self.new_entry.weight {
                        ui.add(egui::DragValue::new(w).range(0..=65535));
                    }
                }
                if primary_button(ui, self.new_target.is_some(), "加入词条").clicked() {
                    let result = self.add_entry();
                    if let Err(e) = result {
                        self.error = format!("{e:#}");
                    }
                }
                if ui.button("取消新增").clicked() {
                    self.new_entry_open = false;
                    self.new_target = None;
                }
            });
        }
        if let Some(table_index) = self.properties_table {
            egui::Modal::new(egui::Id::new("table_properties")).show(ctx, |ui| {
                ui.heading("码表属性");
                ui.label("显示名称");
                ui.text_edit_singleline(&mut self.table_alias);
                ui.label("分类");
                ui.text_edit_singleline(&mut self.table_category);
                ui.label("副本与原表仍使用各自独立文件；名称重复时，批量导出自动加编号。");
                if ui.button("应用表属性").clicked() {
                    let result = (|| -> Result<()> {
                        ensure!(
                            !self.table_alias.trim().is_empty()
                                && !self.table_alias.contains(['\r', '\n', '\0'])
                                && !self.table_category.contains(['\r', '\n', '\0']),
                            "名称/分类无效"
                        );
                        let t = self
                            .store
                            .as_mut()
                            .context("项目不可用")?
                            .project
                            .tables
                            .get_mut(table_index)
                            .context("码表已不存在")?;
                        let before = (t.alias.clone(), t.category.clone());
                        let after = (self.table_alias.clone(), self.table_category.clone());
                        if before != after {
                            self.history.record(Edit::Properties {
                                table: t.relative_path.clone(),
                                before,
                                after: after.clone(),
                            });
                            t.alias = after.0;
                            t.category = after.1;
                            self.dirty = true;
                        }
                        self.properties_table = None;
                        self.refresh();
                        Ok(())
                    })();
                    if let Err(e) = result {
                        self.error = format!("{e:#}");
                    }
                }
                if ui.button("取消属性编辑").clicked() {
                    self.properties_table = None;
                }
            });
        }
        if let Some((alias, edits)) = &self.word_conversion {
            let response = egui::Modal::new(egui::Id::new("word_conversion")).show(ctx, |ui| {
                ui.heading("简繁转换预览");
                ui.label(format!(
                    "「{alias}」将转换 {} 条词条，可撤销。",
                    edits.len()
                ));
                ui.label("保留原编码、权重及重复候选，跳过已标记删除的词条。");
                for edit in edits.iter().take(8) {
                    if let Edit::Entry {
                        before: Some(before),
                        after: Some(after),
                        ..
                    } = edit
                    {
                        ui.label(format!("{} → {}", before.word, after.word));
                    }
                }
                ui.horizontal(|ui| {
                    (
                        primary_button(ui, !self.pending_edit(), "应用转换").clicked(),
                        ui.button("取消").clicked(),
                    )
                })
                .inner
            });
            if response.inner.0 {
                let (_, edits) = self.word_conversion.take().unwrap();
                if let Err(e) = self.apply_word_conversion(edits) {
                    self.error = format!("{e:#}");
                }
            } else if response.inner.1 || response.should_close() {
                self.word_conversion = None;
            }
        }
        if let Some(list) = &mut self.paste_list {
            let mut close = false;
            egui::Modal::new(egui::Id::new("paste_list")).show(ctx, |ui| {
                ui.heading("按词句清单勾选");
                ui.label("每行一个词或句子，只在当前查询结果中精确匹配。确认后替换已有勾选。");
                ui.add(
                    egui::TextEdit::multiline(list)
                        .desired_width(410.)
                        .desired_rows(9),
                );
                if let Some(s) = &self.store {
                    let ids = matching_rows(&s.project, &self.rows, list);
                    if ui
                        .add_enabled(
                            !ids.is_empty(),
                            egui::Button::new(format!("勾选匹配的 {} 条", ids.len())),
                        )
                        .clicked()
                    {
                        self.marked = ids;
                        close = true;
                    }
                }
                if ui.button("取消").clicked() {
                    close = true;
                }
            });
            if close {
                self.paste_list = None;
            }
        }
        if let Some(action) = self.batch_action.clone() {
            egui::Modal::new(egui::Id::new("batch_confirm")).show(ctx, |ui| {
                let label = match action.as_str() {
                    "delete" => "标记删除",
                    "restore" => "恢复选中",
                    "fixed" => "固顶选中",
                    _ => "取消固顶",
                };
                ui.heading(format!("批量修改预览 · {label}"));
                if let Some(s) = &self.store {
                    egui::ScrollArea::vertical()
                        .max_height(180.)
                        .show(ui, |ui| {
                            for t in &s.project.tables {
                                let n = t
                                    .entries
                                    .iter()
                                    .filter(|e| self.marked.contains(&e.id))
                                    .count();
                                if n > 0 {
                                    ui.label(format!("{} · {n} 条", t.alias));
                                }
                            }
                        });
                }
                ui.label(format!(
                    "将修改选中的 {} 条记录，包含筛选后隐藏的已选记录；操作可撤销。",
                    self.marked.len()
                ));
                if ui.button("应用批量修改").clicked() {
                    if let Err(e) = self.batch(&action) {
                        self.error = format!("{e:#}");
                    }
                    self.batch_action = None;
                }
                if ui.button("取消批量修改").clicked() {
                    self.batch_action = None;
                }
            });
        }
        if self.preview_open
            && let Some(p) = &self.preview
        {
            egui::Window::new("微软词库候选预览")
                .open(&mut self.preview_open)
                .default_size([850., 500.])
                .show(ctx, |ui| {
                    ui.label(format!(
                        "可写入 lex：{} 条；排除的直通宏/长码/快符：{} 条，原项目完整保留。",
                        p.entries.len(),
                        p.excluded.len()
                    ));
                    let old = (self.preview_code.clone(), self.preview_excluded);
                    ui.horizontal(|ui| {
                        ui.label("编码");
                        ui.text_edit_singleline(&mut self.preview_code);
                        ui.checkbox(&mut self.preview_excluded, "查看不兼容项");
                    });
                    let entries = if self.preview_excluded {
                        &p.excluded
                    } else {
                        &p.entries
                    };
                    if old != (self.preview_code.clone(), self.preview_excluded) {
                        self.preview_rows = entries
                            .iter()
                            .enumerate()
                            .filter(|(_, e)| e.code.starts_with(self.preview_code.trim()))
                            .map(|(i, _)| i)
                            .collect();
                    }
                    ui.label(
                        "这里显示完整 lex 的文件顺序。按主词库和短语分开核对，请使用「微软分库」。",
                    );
                    egui::ScrollArea::both().show_rows(
                        ui,
                        25.,
                        self.preview_rows.len(),
                        |ui, range| {
                            for i in range {
                                let e = &entries[self.preview_rows[i]];
                                ui.horizontal(|ui| {
                                    ui.add_sized([100., 23.], egui::Label::new(&e.code));
                                    ui.add_sized([250., 23.], egui::Label::new(&e.word));
                                    ui.label(
                                        e.weight
                                            .map(|w| w.to_string())
                                            .unwrap_or_else(|| "自动".into()),
                                    );
                                });
                            }
                        },
                    );
                });
        }
        if self.install_open
            && let Some((path, plan)) = &self.install_plan
        {
            let mut run = false;
            let mut trace_history = None;
            let mut rebuild = false;
            let mut install = false;
            let mut restore = false;
            let clean = !self.dirty && !self.pending_edit();
            egui::Window::new("安装预览与副本回滚").open(&mut self.install_open).default_width(780.).vscroll(true).show(ctx,|ui|{
                ui.strong(format!("检测到 {} 个安装目标",plan.targets.len()));
                if plan.version==1{ui.label(format!("仅主词库 {} 条",plan.records));}
                ui.label("预览和演练只写工作目录。安装会替换下列文件，原件和权限记录会保留。");
                for t in &plan.targets {ui.label(&t.source).on_hover_text(format!("原件 SHA-256：{}",t.sha256));}
                if plan.targets.is_empty(){ui.label("没有可验证的系统目标；可导出 lex，但不能冒充安装或恢复已通过。");}
                if plan.phrase_review_required {ui.label("含需短语转换的 z 编码或特殊键名候选；当前计划禁止真实安装。");}
                if plan.phrase_excluded_count>0 {ui.label(format!("已明确排除 {} 条短语编码；完整项目保留，报告在该计划目录 phrase-excluded.json。",plan.phrase_excluded_count));}
                if plan.version==2{
                    ui.heading("整套方案 · 主词库与用户短语");
                    if let Some(p)=&plan.phrases{
                        ui.label(format!("主词库 {} 条   ·   短语 {} 条（含保留的旧短语 {} 条）",plan.records,p.records,p.retained));
                        if p.retired>0 {ui.label(format!("本次不再合并历史方案生成的 {} 条短语，详见计划目录 retired-phrases.json。",p.retired));}
                        if let Some(n) = p.history_steps {
                            if n==0{warn_note(ui,"没有唯一可核对的安装记录，保留现有短语。");}
                            else {ui.label(format!("已核对 {n} 次连续安装的短语备份。"));}
                            if ui.add_enabled(clean,egui::Button::new("返回普通预览")).clicked(){trace_history=Some(None);}
                        }else if ui.add_enabled(clean,egui::Button::new("追溯旧方案短语并重新预览"))
                            .on_hover_text("对照本工作目录连续安装的原件备份，排除旧方案生成、当前方案已不用的短语。仅预览，不写系统。").clicked(){
                            trace_history=Some(Some(self.library.home.clone()));
                        }
                    }
                    else{ui.label(format!("主词库 {} 条，不改用户短语。",plan.records));}
                    ui.label(format!("直通宏、长码和特殊编码共 {} 条不写入微软五笔，原方案保留。详情见 incompatible.json。",plan.incompatible));
                    if self.root.join(path).with_file_name("rehearsal.json").is_file(){
                        ui.colored_label(ACCENT,"已完成副本安装与回滚演练");
                    }
                }else{
                ui.checkbox(&mut self.install_exclude_phrases,"明确排除需要独立短语转换的候选，并保存完整排除报告");
                rebuild=ui.button("按当前选择重新生成安装计划").clicked();
                }
                ui.label(format!("计划与原件备份：{path}"));
                if ui.small_button("复制计划目录路径").clicked() && let Some(folder)=self.root.join(path).parent(){
                    ctx.copy_text(folder.to_string_lossy().trim_start_matches(r"\\?\").to_string());
                }
                run=ui.add_enabled(!plan.targets.is_empty(),egui::Button::new("演练副本应用与回滚")).clicked();
                let started=self.root.join(path).with_file_name("system-journal.json").exists();
                let rehearsed=plan.version==1||self.root.join(path).with_file_name("rehearsal.json").is_file();
                install=ui.add_enabled(!started&&rehearsed&&clean&&!plan.targets.is_empty() && !plan.phrase_review_required,egui::Button::new(if plan.version==2{"安装整套到微软五笔（管理员）"}else{"安装主词库（管理员）"})).clicked();
                restore=ui.add_enabled(self.root.join(path).parent().is_some_and(|p|p.join("system-journal.json").is_file()),egui::Button::new("还原此计划的系统原件（管理员）")).clicked();
                weak_note(ui,"安装后请注销并重新登录。要还原，请在「工具」中打开此计划。");
            });
            let path = path.clone();
            if let Some(home) = trace_history {
                self.install_open = false;
                self.start_job(Job::SchemePreview(home), ctx);
            } else if run {
                self.start_job(Job::Rehearse(path), ctx);
            } else if rebuild {
                self.start_job(
                    Job::Installation(
                        self.output_scope(),
                        self.export_skip_unsupported,
                        self.install_exclude_phrases,
                    ),
                    ctx,
                );
            } else if install {
                self.install_confirmation = Some(false);
            } else if restore {
                self.install_confirmation = Some(true);
            }
        }
    }
    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            if self.worker.is_some() {
                ui.disable();
            }
            ui.horizontal_wrapped(|ui| {
                ui.add_space(6.);
                ui.label(RichText::new("WubiLex").color(ACCENT).size(21.).strong());
                ui.add_space(12.);
                for (i, label, hint) in [
                    (0, "码表编辑", "查看全部分表、搜索和编辑词条"),
                    (4, "候选排序", "调整整套方案中同一编码的候选顺序"),
                    (1, "反查与造词", "输入汉字查编码，计算词组编码"),
                    (
                        6,
                        "备份与同步",
                        "在电脑之间合并个人改动，导出手机 iRime 词库",
                    ),
                ] {
                    let r = ui
                        .add_enabled(
                            !self.pending_edit() || i == 0,
                            egui::Button::selectable(self.tab == i, RichText::new(label).size(16.))
                                .min_size(egui::vec2(0., 34.)),
                        )
                        .on_hover_text(hint)
                        .on_disabled_hover_text("请先应用或放弃编辑草稿");
                    if r.clicked() {
                        self.tab = i;
                        if i == 4 {
                            if let Some(e) = &self.original {
                                self.candidates.focus(&e.code);
                            } else if !self.code.is_empty() {
                                self.candidates.focus(&self.code);
                            }
                        }
                    }
                }
                if self.tab == 5 {
                    ui.selectable_label(true, "直通原文")
                        .on_hover_text("返回码表编辑可继续查词");
                }
                #[cfg(windows)]
                if let Some(label) = self.hotkey.active() {
                    ui.separator();
                    ui.colored_label(ACCENT, format!("直通  {label}"));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let clean = !self.dirty && !self.pending_edit();
                    let has_entries = self
                        .store
                        .as_ref()
                        .is_some_and(|s| s.project.tables.iter().any(|t| !t.entries.is_empty()));
                    if primary_button(ui, clean && has_entries, "安装到微软五笔…")
                        .on_hover_text("预览当前整套方案，确认前不会改动系统词库")
                        .on_disabled_hover_text("请先导入词条并保存方案")
                        .clicked()
                    {
                        self.start_job(Job::SchemePreview(None), ctx);
                    }
                    if ui
                        .add_enabled(
                            self.store.is_some(),
                            egui::Button::new(if clean {
                                "保存方案"
                            } else {
                                "保存修改 *"
                            }),
                        )
                        .on_hover_text("Ctrl+S，保存前会备份")
                        .clicked()
                    {
                        self.save_preview = true;
                    }
                });
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;
                ui.spacing_mut().button_padding = egui::vec2(7., 3.);
                ui.menu_button("项目", |ui| {
                    if ui
                        .add_enabled(!self.pending_edit(), egui::Button::new("新建码表…"))
                        .clicked()
                    {
                        self.table_alias = "用户".into();
                        self.table_category = "主码".into();
                        self.create_table_open = true;
                        ui.close();
                    }
                    if ui.button("重新打开项目").clicked() {
                        self.request(Action::Reload, ctx);
                        ui.close();
                    }
                    if ui.button("恢复备份…").clicked() {
                        self.backups_open = true;
                        match Store::backup_catalog(&self.root) {
                            Ok(items) => self.backup_items = items,
                            Err(e) => self.error = format!("{e:#}"),
                        }
                        ui.close();
                    }
                    if ui.button("复制工作目录路径").clicked() {
                        ctx.copy_text(self.root.to_string_lossy().into_owned());
                        ui.close();
                    }
                });
                ui.menu_button("导入分表   ", |ui| {
                    ui.strong("添加到当前方案");
                    if ui
                        .button("导入码表文件…")
                        .on_hover_text(
                            "lex / txt / json / csv / lzma，可多选；导入创建独立工作副本",
                        )
                        .clicked()
                    {
                        ui.close();
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter(
                                "码表",
                                &["lex", "txt", "yaml", "ini", "json", "csv", "lzma"],
                            )
                            .pick_files()
                        {
                            self.request(Action::Import(p), ctx);
                        }
                    }
                    if ui
                        .button("导入小鹤目录…")
                        .on_hover_text("递归导入整个小鹤 txt 目录；输入源只读")
                        .clicked()
                    {
                        ui.close();
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            self.request(Action::Directory(p), ctx);
                        }
                    }
                    if ui
                        .button("合并用户词库…")
                        .on_hover_text("把用户表合并进当前项目，保留 #固/#删 与短码锚点")
                        .clicked()
                    {
                        ui.close();
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("小鹤用户表", &["txt"])
                            .pick_file()
                        {
                            self.request(Action::Merge(p), ctx);
                        }
                    }
                    ui.separator();
                    ui.menu_button("导入编码", |ui| {
                        ui.selectable_value(&mut self.gbk, false, "UTF-8 / UTF-16 自动识别");
                        ui.selectable_value(&mut self.gbk, true, "GBK（旧文本，明确选择）");
                        ui.separator();
                        ui.small("带 BOM 的文件按 BOM 解码，不猜测其它编码。");
                    });
                });
                if ui
                    .button("导出码表")
                    .on_hover_text("lex / 小鹤 txt / 完整项目 JSON / CSV 等")
                    .clicked()
                {
                    self.export_open = true;
                }
                ui.menu_button("工具", |ui| {
                    if ui
                        .add_enabled(!self.pending_edit(), egui::Button::new("查看直通原文…"))
                        .clicked()
                    {
                        self.tab = 5;
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            self.store.is_some() && !self.pending_edit(),
                            egui::Button::new("分开导出主词库与短语…"),
                        )
                        .clicked()
                    {
                        ui.close();
                        self.start_job(Job::Split(self.output_scope(), None), ctx);
                    }
                    if ui.button("预览微软候选").clicked() {
                        ui.close();
                        if self.pending_edit()
                            && let Err(e) = self.apply()
                        {
                            self.error = format!("{e:#}");
                        } else {
                            self.start_job(Job::Preview(self.output_scope()), ctx);
                        }
                    }
                    if ui
                        .add_enabled(
                            !self.dirty && !self.pending_edit(),
                            egui::Button::new("预览整套安装到微软五笔…"),
                        )
                        .on_disabled_hover_text("请先保存方案")
                        .clicked()
                    {
                        ui.close();
                        self.start_job(Job::SchemePreview(None), ctx);
                    }
                    if ui.button("高级 · 仅安装主词库…").clicked() {
                        ui.close();
                        if self.pending_edit()
                            && let Err(e) = self.apply()
                        {
                            self.error = format!("{e:#}");
                        } else {
                            self.install_options_open = true;
                        }
                    }
                    if ui.button("打开已有系统安装计划…").clicked() {
                        ui.close();
                        if let Some(path) = rfd::FileDialog::new()
                            .set_directory(self.root.join("installation-sandbox"))
                            .add_filter("安装计划", &["json"])
                            .pick_file()
                        {
                            let result = (|| -> Result<()> {
                                let relative = path
                                    .canonicalize()?
                                    .strip_prefix(&self.root)?
                                    .to_string_lossy()
                                    .replace('\\', "/");
                                let plan: installation::Plan =
                                    serde_json::from_slice(&fs::read(path)?)?;
                                ensure!(
                                    relative
                                        == format!("installation-sandbox/{}/plan.json", plan.id),
                                    "请选择当前工作目录中的 plan.json"
                                );
                                self.install_plan = Some((relative, plan));
                                self.install_open = true;
                                Ok(())
                            })();
                            if let Err(e) = result {
                                self.error = format!("{e:#}");
                            }
                        }
                    }
                });
                ui.menu_button("编辑", |ui| {
                    for (label, redo, enabled) in [
                        ("撤销    Ctrl+Z", false, self.history.can_undo()),
                        ("重做    Ctrl+Y", true, self.history.can_redo()),
                    ] {
                        if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                            self.undo(redo);
                            ui.close();
                        }
                    }
                });
                ui.separator();
                if self.tab == 0 {
                    weak_note(ui, "添加方案会新建独立词库，导入分表会加入当前方案。");
                } else {
                    let task = match self.tab {
                        4 => "拖动同码词条调整先后，或将常用词固顶",
                        1 => "输入字词，查找或计算编码",
                        6 => "同步 GitHub 私有方案、合并个人改动或导出 iRime 词表",
                        _ => "宏保留在方案中，安装时跳过",
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{}   /   {task}", self.library.label()))
                                .color(ACCENT),
                        )
                        .truncate(),
                    );
                }
                if self.gbk {
                    weak_note(ui, "导入使用 GBK");
                }
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_space(2.);
            if !self.error.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("错误")
                            .color(Color32::WHITE)
                            .background_color(Color32::from_rgb(161, 35, 35))
                            .small(),
                    );
                    ui.label(RichText::new(&self.error).color(Color32::from_rgb(161, 35, 35)));
                    if ui
                        .small_button("× 清除")
                        .on_hover_text("清除错误提示")
                        .clicked()
                    {
                        self.error.clear();
                    }
                });
            }
            ui.horizontal(|ui| {
                if !self.message.is_empty() {
                    ui.label(RichText::new(&self.message).color(MUTED));
                }
                if self.message.is_empty() && self.tab == 0 {
                    weak_note(
                        ui,
                        "单击分表预览  ·  双击词条编辑  ·  Ctrl+F 搜索整套方案  ·  Ctrl+S 保存",
                    );
                }
                if !self.marked.is_empty() {
                    ui.separator();
                    ui.label(RichText::new(format!("已选 {} 条", self.marked.len())).color(ACCENT));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let path = self.root.to_string_lossy();
                    ui.label(
                        RichText::new(if self.dirty || self.pending_edit() {
                            "有未保存的修改"
                        } else {
                            "工作副本"
                        })
                        .color(MUTED)
                        .small(),
                    )
                    .on_hover_text(format!("工作目录\n{path}"));
                });
            });
        });
    }
    fn filter_summary(&self) -> Vec<String> {
        let mut active = vec![];
        if self.exact {
            active.push("精确匹配".into());
        } else if self.fuzzy {
            active.push("包含匹配".into());
        }
        if self.fixed_only {
            active.push("仅固顶".into());
        }
        if self.deleted_only {
            active.push("仅删除".into());
        }
        if !self.category.is_empty() {
            active.push(format!("分类：{}", self.category));
        }
        match self.duplicate_mode {
            1 => active.push("候选重码".into()),
            2 => active.push("完整编码重码".into()),
            3 => active.push("无候选重码".into()),
            _ => {}
        }
        active
    }
    fn reset_query_filters(&mut self) {
        self.clear_query();
        self.filter_rows();
    }
    fn clear_query(&mut self) {
        self.code.clear();
        self.word.clear();
        self.exact = false;
        self.fuzzy = false;
        self.fixed_only = false;
        self.deleted_only = false;
        self.category.clear();
        self.duplicate_mode = 0;
        self.query_due = None;
    }
    fn query_tools(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let scope = self
            .selected_table
            .and_then(|i| self.store.as_ref()?.project.tables.get(i))
            .map(|t| t.alias.rsplit(" - ").next().unwrap_or(&t.alias).to_owned())
            .unwrap_or_else(|| "全部分表".into());
        ui.horizontal(|ui| {
            let heading_width = (ui.available_width()
                - if self.selected_table.is_some() {
                    430.
                } else {
                    314.
                })
            .max(60.);
            ui.allocate_ui_with_layout(
                egui::vec2(heading_width, 27.),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(heading_width);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{}   /   {scope}", self.library.label()))
                                .size(19.)
                                .strong(),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&scope);
                },
            );
            if self.selected_table.is_some()
                && ui
                    .button("搜全部分表")
                    .on_hover_text("保留当前搜索条件，显示整套方案的结果")
                    .clicked()
            {
                self.request(Action::Table(None), ctx);
            }
            ui.checkbox(&mut self.show_sources, "来源详情")
                .on_hover_text("显示分类、原始行号和来源文件");
            if ui
                .add_enabled(
                    self.store
                        .as_ref()
                        .is_some_and(|s| !s.project.tables.is_empty())
                        && !self.pending_edit(),
                    egui::Button::new("添加词条"),
                )
                .on_disabled_hover_text("先在左侧选择目标码表，并处理未应用的草稿")
                .clicked()
            {
                self.new_target = self.suggested_table();
                self.new_entry = Entry {
                    code: self.code.trim().into(),
                    word: self.word.trim().into(),
                    ..Default::default()
                };
                self.update_suggestions();
                self.new_entry_open = true;
            }
            if ui
                .add_enabled(self.selected.is_some(), egui::Button::new("编辑词条"))
                .on_hover_text("双击词条，或按 F2")
                .clicked()
                && let Some(id) = self.selected
            {
                self.request(Action::Edit(id), ctx);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("编码");
            let code_edit = ui.add(
                egui::TextEdit::singleline(&mut self.code)
                    .desired_width(90.)
                    .hint_text("前缀/包含"),
            );
            let code_changed = code_edit.changed();
            if self.focus_query {
                code_edit.request_focus();
                self.focus_query = false;
            }
            ui.label("词条");
            let word_edit = ui.add(
                egui::TextEdit::singleline(&mut self.word)
                    .desired_width(150.)
                    .hint_text("词条文字"),
            );
            let word_changed = word_edit.changed();
            if code_changed || word_changed {
                self.query_due = Some(Instant::now() + Duration::from_millis(250));
                ctx.request_repaint_after(Duration::from_millis(250));
            }
            if ui.input(|i| i.key_pressed(egui::Key::Enter))
                && (code_edit.has_focus() || word_edit.has_focus())
            {
                self.query_due = None;
                self.filter_rows();
            }
            if ui
                .button("查询")
                .on_hover_text("立即查询；停止输入 250ms 后也会自动刷新")
                .clicked()
            {
                self.query_due = None;
                self.filter_rows();
            }
            if ui
                .checkbox(&mut self.exact, "精确匹配")
                .on_hover_text("编码、候选均按完整内容匹配，取消后默认前缀匹配")
                .changed()
            {
                self.fuzzy = false;
                self.query_due = None;
                self.filter_rows();
            }
            let before = (
                self.fuzzy,
                self.fixed_only,
                self.deleted_only,
                self.category.clone(),
                self.duplicate_mode,
            );
            let count = self.filter_summary().len();
            let mut reset = false;
            let filter_menu = ui.menu_button(
                if count == 0 {
                    "筛选   ".into()
                } else {
                    format!("筛选 · {count}   ")
                },
                |ui| {
                    if ui.checkbox(&mut self.fuzzy, "包含匹配").changed() {
                        self.exact = false;
                    }
                    ui.checkbox(&mut self.fixed_only, "仅固顶");
                    ui.checkbox(&mut self.deleted_only, "仅删除");
                    ui.separator();
                    let categories: BTreeSet<_> = self
                        .store
                        .as_ref()
                        .map(|s| {
                            s.project
                                .tables
                                .iter()
                                .map(|t| t.category.clone())
                                .filter(|s| !s.is_empty())
                                .collect()
                        })
                        .unwrap_or_default();
                    ui.label("分类");
                    egui::ComboBox::from_id_salt("category")
                        .selected_text(if self.category.is_empty() {
                            "全部分类"
                        } else {
                            &self.category
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.category, String::new(), "全部分类");
                            for category in categories {
                                ui.selectable_value(&mut self.category, category.clone(), category);
                            }
                        });
                    ui.label("重码");
                    let labels = [
                        "重码不限",
                        "候选重码（小鹤按三码）",
                        "完整编码重码",
                        "无候选重码",
                    ];
                    egui::ComboBox::from_id_salt("duplicates")
                        .selected_text(labels[self.duplicate_mode])
                        .show_ui(ui, |ui| {
                            for (i, label) in labels.iter().enumerate() {
                                ui.selectable_value(&mut self.duplicate_mode, i, *label);
                            }
                        });
                    ui.separator();
                    if ui.button("清除搜索与筛选").clicked() {
                        reset = true;
                        ui.close();
                    }
                },
            );
            Self::paint_menu_arrow(ui, &filter_menu.response);
            if count > 0 {
                filter_menu
                    .response
                    .on_hover_text(format!("已启用 {count} 个筛选条件"));
            }
            if reset {
                self.reset_query_filters();
            } else if before
                != (
                    self.fuzzy,
                    self.fixed_only,
                    self.deleted_only,
                    self.category.clone(),
                    self.duplicate_mode,
                )
            {
                self.query_due = None;
                self.filter_rows();
            }
            if (!self.code.is_empty() || !self.word.is_empty()) && ui.button("清空").clicked() {
                self.reset_query_filters();
            }
            self.selection_menu(ui);
            let total = self
                .store
                .as_ref()
                .map(|s| {
                    s.project
                        .tables
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| self.selected_table.is_none_or(|sel| sel == *i))
                        .map(|(_, t)| t.entries.len())
                        .sum::<usize>()
                })
                .unwrap_or(0);
            ui.separator();
            ui.label(
                RichText::new(format!("匹配 {} / {}", self.rows.len(), total))
                    .color(MUTED)
                    .size(13.),
            );
        });
        let active = self.filter_summary();
        if !active.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.small(active.join(" · "));
                if ui
                    .small_button("清除过滤")
                    .on_hover_text("清空编码/词条与全部筛选条件；保留所选词条与编辑草稿")
                    .clicked()
                {
                    self.reset_query_filters();
                }
            });
        }
    }
    fn selection_menu(&mut self, ui: &mut egui::Ui) {
        let count = self.marked.len();
        let selection_menu = ui.menu_button(
            if count == 0 {
                "批量操作   ".into()
            } else {
                format!("已选 {count} 条   ")
            },
            |ui| {
                if ui
                    .add_enabled(!self.rows.is_empty(), egui::Button::new("选中当前结果"))
                    .clicked()
                {
                    self.marked = self
                        .store
                        .as_ref()
                        .map(|s| {
                            self.rows
                                .iter()
                                .map(|&(ti, ei)| s.project.tables[ti].entries[ei].id)
                                .collect()
                        })
                        .unwrap_or_default();
                    ui.close();
                }
                if ui.button("按词句清单勾选…").clicked() {
                    self.paste_list = Some(String::new());
                    ui.close();
                }
                if !self.marked.is_empty() && ui.button("清空批量选择").clicked() {
                    self.marked.clear();
                    ui.close();
                }
                if !self.marked.is_empty() || self.selected.is_some() {
                    ui.separator();
                    for (label, moving) in [("复制到…", false), ("移动到…", true)] {
                        if ui
                            .add_enabled(!self.pending_edit(), egui::Button::new(label))
                            .clicked()
                        {
                            if self.marked.is_empty()
                                && let Some(id) = self.selected
                            {
                                self.marked.insert(id);
                            }
                            self.transfer_moving = moving;
                            self.transfer_target.clear();
                            self.transfer_open = true;
                            ui.close();
                        }
                    }
                }
                if !self.marked.is_empty() {
                    ui.separator();
                    for (label, action) in [
                        ("标记删除", "delete"),
                        ("恢复选中", "restore"),
                        ("固顶选中", "fixed"),
                        ("取消固顶", "unfixed"),
                    ] {
                        if ui
                            .add_enabled(!self.pending_edit(), egui::Button::new(label))
                            .clicked()
                        {
                            self.batch_action = Some(action.into());
                            ui.close();
                        }
                    }
                } else {
                    ui.small("勾选行首复选框可批量操作");
                }
                if self.pending_edit() {
                    ui.small("先应用或放弃编辑草稿，再修改词条。");
                }
            },
        );
        Self::paint_menu_arrow(ui, &selection_menu.response);
    }
    fn paint_menu_arrow(ui: &egui::Ui, response: &egui::Response) {
        let center = egui::pos2(response.rect.right() - 9., response.rect.center().y + 1.);
        let color = ui.style().interact(response).fg_stroke.color;
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                center + egui::vec2(-3., -2.),
                center + egui::vec2(3., -2.),
                center + egui::vec2(0., 2.),
            ],
            color,
            egui::Stroke::NONE,
        ));
    }
    fn tables_ui(&mut self, ctx: &egui::Context) {
        self.table_sidebar(ctx);
        if self.editor_open {
            self.entry_editor(ctx);
        }
        self.results_ui(ctx);
    }

    fn table_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("table_list")
            .default_width(252.)
            .width_range(218.0..=360.0)
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .inner_margin(egui::Margin::symmetric(11, 9))
                    .fill(SIDEBAR),
            )
            .show(ctx, |ui| {
                self.show_library(ui, ctx);
                ui.add_space(3.);
                ui.separator();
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
                let total_entries: usize = tables.iter().map(|(_, _, _, n)| *n).sum();
                ui.horizontal(|ui| {
                    ui.strong(format!("{} 张分表", tables.len()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("新建分表").clicked() {
                            self.table_alias = "用户".into();
                            self.table_category = "主码".into();
                            self.create_table_open = true;
                        }
                    });
                });
                if tables.len() > 10 || !self.table_query.is_empty() {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.table_query)
                            .hint_text("筛选分表名称或分类")
                            .desired_width(ui.available_width()),
                    );
                }
                if ui
                    .add_sized(
                        [ui.available_width(), 30.],
                        egui::Button::selectable(self.selected_table.is_none(), "全部分表")
                            .right_text(total_entries.to_string()),
                    )
                    .on_hover_text("搜索当前方案的所有词条")
                    .clicked()
                {
                    self.request(Action::Table(None), ctx);
                }
                let table_query = self.table_query.trim().to_lowercase();
                let visible: Vec<_> = tables
                    .into_iter()
                    .filter(|(_, alias, category, _)| {
                        table_query.is_empty()
                            || alias.to_lowercase().contains(&table_query)
                            || category.to_lowercase().contains(&table_query)
                    })
                    .collect();
                if visible.is_empty() {
                    weak_note(ui, "没有匹配的码表");
                }
                egui::ScrollArea::vertical()
                    .id_salt("members")
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .max_height((ui.available_height() - 51.).max(72.))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.;
                        ui.spacing_mut().button_padding.y = 3.;
                        for (i, alias, category, n) in visible {
                            let title = alias.rsplit(" - ").next().unwrap_or(&alias);
                            let mut state =
                                egui::collapsing_header::CollapsingState::load_with_default_open(
                                    ctx,
                                    ui.id().with((&self.root, i, &alias)),
                                    false,
                                );
                            let response = ui
                                .horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.;
                                    ui.spacing_mut().interact_size.y = 27.;
                                    state
                                        .show_toggle_button(
                                            ui,
                                            egui::collapsing_header::paint_default_icon,
                                        )
                                        .on_hover_text("展开预览前 3 条");
                                    ui.add_sized(
                                        [ui.available_width(), 27.],
                                        egui::Button::selectable(
                                            self.selected_table == Some(i),
                                            title,
                                        )
                                        .right_text(
                                            RichText::new(n.to_string()).small().color(MUTED),
                                        )
                                        .truncate(),
                                    )
                                })
                                .inner
                                .on_hover_text(format!(
                                    "{alias} · {category} · {n} 条\n单击查看，右键管理分表"
                                ));
                            if response.clicked() {
                                self.request(Action::Table(Some(i)), ctx);
                            }
                            state.show_body_indented(&response, ui, |ui| {
                                if let Some(t) =
                                    self.store.as_ref().and_then(|s| s.project.tables.get(i))
                                {
                                    if t.entries.is_empty() {
                                        weak_note(ui, "空分表");
                                    }
                                    for e in t.entries.iter().take(3) {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(format!("{}    {}", e.code, e.word))
                                                    .color(MUTED)
                                                    .small(),
                                            )
                                            .truncate(),
                                        );
                                    }
                                }
                            });
                            response.context_menu(|ui| {
                                if ui
                                    .add_enabled(
                                        !self.dirty && !self.pending_edit(),
                                        egui::Button::new("从方案移出…"),
                                    )
                                    .on_disabled_hover_text("请先保存修改")
                                    .clicked()
                                {
                                    self.library.detach = self
                                        .store
                                        .as_ref()
                                        .map(|s| s.project.tables[i].relative_path.clone());
                                    ui.close();
                                }
                                if ui.button("复制码表").clicked() {
                                    self.request(Action::Copy(i), ctx);
                                    ui.close();
                                }
                                if ui.button("编辑表属性…").clicked() {
                                    self.table_alias = alias.clone();
                                    self.table_category = category.clone();
                                    self.properties_table = Some(i);
                                    ui.close();
                                }
                                ui.add_enabled_ui(!self.pending_edit(), |ui| {
                                    ui.menu_button("简繁转换", |ui| {
                                        for (label, config) in [
                                            ("转为简体…", OpenccConfig::T2s),
                                            ("转为繁体…", OpenccConfig::S2t),
                                        ] {
                                            if ui.button(label).clicked() {
                                                self.start_job(Job::ConvertWords(i, config), ctx);
                                                ui.close();
                                            }
                                        }
                                    });
                                });
                            });
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    for (label, up) in [("上移", true), ("下移", false)] {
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
                            if i == to {
                                return;
                            }
                            let before = s
                                .project
                                .tables
                                .iter()
                                .map(|t| t.relative_path.clone())
                                .collect();
                            s.project.tables.swap(i, to);
                            self.history.record(Edit::Tables {
                                before,
                                after: s
                                    .project
                                    .tables
                                    .iter()
                                    .map(|t| t.relative_path.clone())
                                    .collect(),
                            });
                            self.selected_table = Some(to);
                            self.dirty = true;
                            self.refresh();
                        }
                    }
                    if ui
                        .add_enabled(
                            self.selected_table.is_some() && !self.dirty && !self.pending_edit(),
                            egui::Button::new("移出…"),
                        )
                        .on_hover_text("从当前方案移出选中的分表")
                        .on_disabled_hover_text("选择分表并保存修改后可移出")
                        .clicked()
                    {
                        self.library.detach = self.selected_table.and_then(|i| {
                            Some(
                                self.store
                                    .as_ref()?
                                    .project
                                    .tables
                                    .get(i)?
                                    .relative_path
                                    .clone(),
                            )
                        });
                    }
                });
            });
    }

    fn entry_editor(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("editor")
        .default_width(285.)
        .width_range(240.0..=450.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("editor_scroll")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("编辑词条");
                        if ui.small_button("关闭").on_hover_text("收起编辑区，保留草稿").clicked() {
                            self.editor_open = false;
                            ctx.memory_mut(|m| m.request_focus(results_focus_id()));
                        }
                        if self.pending_edit() {
                            ui.label(
                                RichText::new("未应用")
                                    .color(Color32::WHITE)
                                    .background_color(Color32::from_rgb(168, 92, 12))
                                    .small(),
                            );
                        }
                    });
                    let flypy_draft =
                        self.selected.is_some() && self.selected_format == "flypy";
                    if let Some(e) = &mut self.draft {
                        let field_width = (ui.available_width() - 70.).max(90.);
                        egui::Grid::new("editor_fields")
                            .num_columns(2)
                            .spacing([8., 6.])
                            .show(ui, |ui| {
                                ui.label("编码");
                                ui.add(
                                    egui::TextEdit::singleline(&mut e.code)
                                        .hint_text("编码（可带 #固/#删）")
                                        .desired_width(field_width),
                                );
                                ui.end_row();
                                ui.label("词条");
                                let word = ui.add(
                                    egui::TextEdit::singleline(&mut e.word)
                                        .hint_text("词条文字")
                                        .desired_width(field_width),
                                );
                                if self.focus_editor {
                                    word.request_focus();
                                    self.focus_editor = false;
                                }
                                ui.end_row();
                            });
                        ui.horizontal(|ui| {
                            ui.add_enabled(
                                flypy_draft,
                                egui::Checkbox::new(&mut e.fixed, "固顶 #固"),
                            );
                            ui.checkbox(&mut e.deleted, "删除 #删");
                        });
                        if !flypy_draft {
                            egui::CollapsingHeader::new("原始权重（高级）").show(ui, |ui| {
                                weak_note(
                                    ui,
                                    "日常排序使用下方候选优先级；手填权重仅用于保留或调整原始数值。",
                                );
                                let mut automatic = e.weight.is_none();
                                if ui.checkbox(&mut automatic, "导出时推算权重").changed()
                                {
                                    e.weight = if automatic { None } else { Some(0) };
                                }
                                if let Some(w) = &mut e.weight {
                                    ui.horizontal(|ui| {
                                        ui.label("原始权重");
                                        ui.add(egui::DragValue::new(w).range(0..=65535));
                                    });
                                }
                            });
                        }
                        weak_note(ui, &format!("来源行 {} · 记录 {}", e.source_line, e.id));
                    } else {
                        ui.label("选择列表中的词条。筛选保留所选词条与编辑草稿。");
                    }
                    ui.horizontal(|ui| {
                        let apply = if self.pending_edit() {
                            primary_button(ui, true, "应用修改")
                        } else {
                            ui.add_enabled(false, egui::Button::new("应用修改"))
                        };
                        if (apply.on_hover_text("Ctrl+Enter").clicked()
                            || (self.pending_edit() && !self.workspace_dialog_open()
                                && ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Enter))))
                            && let Err(e) = self.apply()
                        {
                            self.error = format!("{e:#}");
                        }
                        if ui
                            .add_enabled(self.pending_edit(), egui::Button::new("放弃草稿"))
                            .on_hover_text("恢复为进入编辑时的内容")
                            .clicked()
                        {
                            self.draft = self.original.clone();
                        }
                    });
                    ui.separator();
                    if let Some(e)=&self.original && !self.pending_edit() && ui.button("查看跨表候选排序").clicked(){
                         self.candidates.focus(&e.code);self.tab=4;
                    }
                    ui.heading("表内优先级");
                    if self.selected.is_some() {
                        ui.label(if flypy_draft {
                            format!("当前表内 · 三码 {}", self.priority_group)
                        } else {
                            format!("当前表内 · 完整编码 {}", self.priority_group)
                        });
                        weak_note(
                            ui,
                            if flypy_draft {
                                "只调整当前候选组；跨表优先级保持原规则，权重在导出 lex 时生成。"
                            } else {
                                "自动生成这组权重，其他编码的顺序与权重保持原样。"
                            },
                        );
                        if self.pending_edit() {
                            warn_note(ui, "先应用或放弃草稿，再调整优先级。");
                        }
                        if self.priority_rows.is_empty() {
                            warn_note(ui, "删除记录不参与候选排序，请先恢复。");
                        }
                        let ready = !self.pending_edit() && !self.priority_rows.is_empty();
                        let count = self.priority_rows.len();
                        let mut requested = None;
                        if count > 1 {
                            weak_note(ui, &format!("当前第 {} 位，共 {count} 位", self.priority_current));
                            ui.horizontal_wrapped(|ui| {
                                for (label, rank, enabled) in [
                                    ("设为首选", 0, self.priority_current > 1),
                                    ("上移", self.priority_current.saturating_sub(2), self.priority_current > 1),
                                    ("下移", self.priority_current, self.priority_current < count),
                                ] {
                                    if ui.add_enabled(ready && enabled, egui::Button::new(label)).clicked() {
                                        requested = Some(rank);
                                    }
                                }
                            });
                            egui::CollapsingHeader::new("指定名次").show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label("第");
                                    ui.add_enabled(
                                        ready,
                                        egui::DragValue::new(&mut self.priority_rank).range(1..=count),
                                    );
                                    ui.label("位");
                                    if ui.add_enabled(
                                        ready && self.priority_rank != self.priority_current,
                                        egui::Button::new("应用名次"),
                                    ).clicked() {
                                        requested = Some(self.priority_rank - 1);
                                    }
                                });
                            });
                        }
                        let mut picked = None;
                        egui::ScrollArea::vertical()
                            .id_salt("local_candidates")
                            .max_height(108.)
                            .show_rows(ui, 22., count, |ui, range| {
                                for row in range {
                                    let (id, word, code) = &self.priority_rows[row];
                                    let text = if flypy_draft {
                                        format!("{}. {} · {}", row + 1, word, code)
                                    } else {
                                        format!("{}. {}", row + 1, word)
                                    };
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), 22.],
                                            egui::Button::new(text)
                                                .truncate()
                                                .frame(false)
                                                .selected(self.selected == Some(*id)),
                                        )
                                        .on_hover_text(format!("{word}\n{code}"))
                                        .clicked()
                                    {
                                        picked = Some(*id);
                                    }
                                }
                            });
                        if let Some(rank) = requested
                            && let Err(e) = self.set_priority(rank)
                        {
                            self.error = format!("{e:#}");
                        }
                        if let Some(id) = picked {
                            self.request(Action::Select(id), ctx);
                        }
                        if flypy_draft {
                            egui::CollapsingHeader::new("移动原表行（高级）").show(ui, |ui| {
                                ui.label("这些操作移动原表中的行，和候选组内名次分开。");
                                for (label, mode) in [
                                    ("原表行上移", "up"),
                                    ("原表行下移", "down"),
                                    ("原表行移到顶部", "top"),
                                ] {
                                    if ui.add_enabled(ready, egui::Button::new(label)).clicked()
                                        && let Err(e) = self.reorder(mode)
                                    {
                                        self.error = format!("{e:#}");
                                    }
                                }
                            });
                        }
                    } else {
                        weak_note(ui, "选择词条后，可直接调整它在同组候选中的名次。");
                    }
                });
        });
    }

    fn results_ui(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).fill(WORKSPACE))
            .show(ctx, |ui| {
                ui.add_space(4.);
                let scroll_to = self.result_shortcut(ctx);
                self.query_tools(ui, ctx);
                if let Some(store)=&self.store{
                    self.candidates.prepare_positions(&store.project);
                    if !self.candidates.position_error.is_empty(){
                        warn_note(ui,&format!("暂时无法计算词序：{}",self.candidates.position_error));
                    }else if !self.code.trim().is_empty() && store.project.tables.iter().enumerate().any(|(i,t)|self.selected_table.is_none_or(|j|j==i)&&t.format=="flypy"){
                        weak_note(ui,"小鹤表内词序按前三码分组，同码名次只比较完整编码。点击数字可调序，合并权重不代表使用次数。");
                    }
                }
                ui.separator();
                if self.rows.is_empty() {
                    ui.add_space(12.);
                    ui.vertical_centered(|ui| {
                        weak_note(
                            ui,
                            if self
                                .store
                                .as_ref()
                                .is_some_and(|s| s.project.tables.is_empty())
                            {
                                "导入码表文件或把文件拖到窗口，即可开始查词。"
                            } else if self.code.is_empty()
                                && self.word.is_empty()
                                && self.filter_summary().is_empty()
                            {
                                "这张码表还没有词条。可点击「添加词条」。"
                            } else {
                                "没有匹配词条。可调整编码、词条或筛选条件。"
                            },
                        );
                    });
                    ui.add_space(6.);
                }
                self.result_grid(ui, ctx, scroll_to);
            });
    }
    fn show_notice(&mut self, ctx: &egui::Context) {
        let Some(n) = &self.notice else {
            return;
        };
        let mut dismiss = false;
        egui::Modal::new(egui::Id::new("operation_result")).show(ctx, |ui| {
            ui.set_width(465.);
            ui.add_space(6.);
            ui.label(
                RichText::new(n.title)
                    .size(21.)
                    .strong()
                    .color(if n.failure {
                        Color32::from_rgb(160, 42, 35)
                    } else {
                        ACCENT
                    }),
            );
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(230.)
                .show(ui, |ui| {
                    ui.add(egui::Label::new(&n.body).wrap());
                });
            if let Some(path) = &n.location {
                ui.add_space(5.);
                let raw = path.to_string_lossy();
                let display = raw.trim_start_matches(r"\\?\");
                ui.add(egui::Label::new(RichText::new(display).small().color(MUTED)).wrap());
                ui.horizontal(|ui| {
                    #[cfg(windows)]
                    if ui.button("打开所在文件夹").clicked() {
                        let dir = if path.is_dir() {
                            path.as_path()
                        } else {
                            path.parent().unwrap_or(&self.root)
                        };
                        let explorer = PathBuf::from(
                            std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()),
                        )
                        .join("explorer.exe");
                        if let Err(e) = std::process::Command::new(explorer)
                            .arg(dir.to_string_lossy().trim_start_matches(r"\\?\"))
                            .spawn()
                        {
                            self.error = e.to_string();
                        }
                    }
                    if ui.button("复制路径").clicked() {
                        ctx.copy_text(display.to_owned());
                    }
                });
            }
            ui.add_space(6.);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                dismiss = primary_button(ui, true, "知道了").clicked();
            });
        });
        if dismiss {
            self.notice = None;
            if self.close_after_job {
                self.close_after_job = false;
                self.request(Action::Close, ctx);
            }
        }
    }
    fn workspace_dialog_open(&self) -> bool {
        self.notice.is_some()
            || self.shortcut_plan.is_some()
            || self.library.dialog.is_some()
            || self.library.detach.is_some()
            || self.pending.is_some()
            || self.close_confirm
            || self.save_preview
            || self.split.is_some()
            || self.export_open
            || self.backups_open
            || self.new_entry_open
            || self.create_table_open
            || self.properties_table.is_some()
            || self.transfer_open
            || self.paste_list.is_some()
            || self.batch_action.is_some()
            || self.word_conversion.is_some()
            || self.preview_open
            || self.install_open
            || self.install_options_open
            || self.install_confirmation.is_some()
    }

    fn result_shortcut(&mut self, ctx: &egui::Context) -> Option<usize> {
        if self.rows.is_empty()
            || self.workspace_dialog_open()
            || egui::Popup::is_any_open(ctx)
            || ctx.memory(|m| m.focused().is_some_and(|id| id != results_focus_id()))
            || self.focus_query
        {
            return None;
        }
        let key = [
            egui::Key::ArrowUp,
            egui::Key::ArrowDown,
            egui::Key::Home,
            egui::Key::End,
            egui::Key::F2,
            egui::Key::Enter,
            egui::Key::Space,
        ]
        .into_iter()
        .find(|key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, *key)))?;
        let store = self.store.as_ref()?;
        let row_id = |(ti, ei): (usize, usize)| store.project.tables[ti].entries[ei].id;
        let current = self
            .rows
            .iter()
            .position(|&row| Some(row_id(row)) == self.selected);
        let last = self.rows.len() - 1;
        let index = match key {
            egui::Key::ArrowUp => current.map_or(last, |i| i.saturating_sub(1)),
            egui::Key::ArrowDown => current.map_or(0, |i| (i + 1).min(last)),
            egui::Key::Home => 0,
            egui::Key::End => last,
            _ => current?,
        };
        let id = row_id(self.rows[index]);
        ctx.memory_mut(|m| {
            m.move_focus(egui::FocusDirection::None);
            m.request_focus(results_focus_id());
        });
        match key {
            egui::Key::Enter | egui::Key::F2 => self.request(Action::Edit(id), ctx),
            egui::Key::Space => {
                if !self.marked.remove(&id) {
                    self.marked.insert(id);
                }
            }
            _ => {
                self.request(Action::Select(id), ctx);
                return Some(index);
            }
        }
        None
    }

    fn result_grid(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, scroll_to: Option<usize>) {
        let Some(store) = &self.store else { return };
        ui.interact(
            egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO),
            results_focus_id(),
            egui::Sense::focusable_noninteractive(),
        );
        let mut action = None;
        let mut rank_code = None;
        let mut sort = None;
        egui::ScrollArea::horizontal()
            .id_salt("result_grid_horizontal")
            .scroll_source(egui::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(if self.show_sources { 990. } else { 743. });
                ui.spacing_mut().item_spacing.x = 8.;
                ui.style_mut().interaction.selectable_labels = false;
                ui.visuals_mut().selection.bg_fill = Color32::from_rgb(221, 238, 235);
                ui.visuals_mut().selection.stroke.color = Color32::from_rgb(22, 69, 66);
                let ui_width = ui.available_width();
                let word_width=if self.show_sources{(ui_width-901.).clamp(135.,310.)}else{(ui_width-660.).clamp(112.,382.)};
                let mut table = TableBuilder::new(ui)
                    .id_salt((
                        "result_grid",
                        self.show_sources,
                        self.selected_table,
                        &self.root,
                    ))
                    .striped(true)
                    .resizable(true)
                    .drag_to_scroll(false)
                    .sense(egui::Sense::click())
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .auto_shrink([false, false])
                    .column(Column::exact(22.))
                    .column(Column::exact(52.))
                    .column(Column::initial(76.).at_least(55.).clip(true))
                    .column(Column::initial(word_width).at_least(85.).clip(true))
                    .column(
                        Column::initial(if self.show_sources {
                            105.
                        } else {
                            (ui_width * 0.14).max(90.)
                        })
                        .at_least(55.)
                        .clip(true),
                    )
                    .column(Column::exact(88.))
                    .column(Column::exact(92.))
                    .column(Column::exact(56.));
                table = if self.show_sources {
                    table
                        .column(Column::initial(124.).at_least(52.).clip(true))
                        .column(Column::exact(55.))
                        .column(Column::exact(88.))
                        .column(Column::remainder().at_least(100.).clip(true))
                } else {
                    table.column(Column::remainder().at_least(84.).clip(true))
                };
                if let Some(row) = scroll_to {
                    table = table.scroll_to_row(row, None);
                }
                table
                    .header(27., |mut header| {
                        header.col(|ui| {
                            ui.label("");
                        });
                        for (column,label) in [
                            (1,"序号"),(2,"编码"),(3,"词条"),(4,"表名"),(10,"表内词序"),(11,"同码名次"),
                            (5,"标记"),(6,"分类"),(7,"原行"),(8,"合并权重"),(9,"来源文件"),
                        ]{
                            if !self.show_sources && matches!(column, 6 | 7 | 9) {
                                continue;
                            }
                            header.col(|ui| {
                                let sorted =
                                    (self.sort_column == column).then_some(self.sort_descending);
                                let tooltip=match column{
                                    1=>"按当前码表顺序显示；原表行号见「原行」",
                                    10=>"当前分表的名次 / 组内总数。小鹤按前三码分组，微软词库按完整编码和权重排序。点击数字调整表内顺序。",
                                    11=>"整套方案合并后，完整编码相同的候选名次 / 总数。包含手动排序和固顶。点击名次打开候选排序。",
                                    8=>"整套方案合并为 lex 时计算的权重，非使用次数。分入用户短语的词按短语位置输出。",
                                    _=>"点击切换显示排序",
                                };
                                if header_cell(ui, label, sorted, tooltip).clicked() {
                                    sort = Some(column);
                                }
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(23., self.rows.len(), |mut row| {
                            let index = row.index();
                            let (ti, ei) = self.rows[index];
                            let t = &store.project.tables[ti];
                            let e = &t.entries[ei];
                            row.set_selected(self.selected == Some(e.id));
                            let mut toggled = false;
                            row.col(|ui| {
                                let mut marked = self.marked.contains(&e.id);
                                toggled = ui
                                    .checkbox(&mut marked, "")
                                    .on_hover_text("勾选以批量操作")
                                    .changed();
                                if toggled {
                                    if marked {
                                        self.marked.insert(e.id);
                                    } else {
                                        self.marked.remove(&e.id);
                                    }
                                }
                            });
                            row.col(|ui| {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new((index + 1).to_string()).monospace(),
                                        );
                                    },
                                );
                            });
                            row.col(|ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(&e.code).monospace()).truncate(),
                                )
                                .on_hover_text(&e.code);
                            });
                            row.col(|ui| {
                                let label = wubilex_rust::direct::Action::parse(&e.word)
                                    .map(|a| format!("打开{} · 直通", a.label()));
                                ui.add(
                                    egui::Label::new(label.as_deref().unwrap_or(&e.word))
                                        .truncate(),
                                )
                                .on_hover_text(&e.word);
                            });
                            row.col(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        t.alias.rsplit(" - ").next().unwrap_or(&t.alias),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&t.alias);
                            });
                            let pos=self.candidates.position(e.id);
                            row.col(|ui|{
                                if let Some((rank,total))=pos.local{
                                    let key=if t.format=="flypy"{flypy::candidate_key(&e.code)}else{e.code.clone()};
                                    if ui.link(format!("{rank} / {total}")).on_hover_text(format!("本表 {key} 组中第 {rank} 位，点击调整表内词序")).clicked(){
                                        toggled=true;
                                        action=Some(Action::Edit(e.id));
                                    }
                                }else{ui.label("—");}
                            });
                            row.col(|ui|{
                                if let Some((rank,total))=pos.exact{
                                    let text=if total==1{"唯一".to_owned()}else{format!("{rank} / {total}")};
                                    if ui.add_enabled(self.draft==self.original,egui::Link::new(RichText::new(text).color(if total==1{MUTED}else{ACCENT}))).on_hover_text(format!("完整编码 {}，整套方案第 {rank} 位，共 {total} 个候选。点击查看排序。",e.code)).on_disabled_hover_text("请先处理编辑草稿").clicked(){
                                        toggled=true;
                                        rank_code=Some(e.code.clone());
                                    }
                                }else{
                                    ui.small(if e.deleted || !self.candidates.position_error.is_empty(){"—"}else if wubilex_rust::direct::is_macro(&e.word){"直通"}else if !wubilex_rust::lex::valid_code(&e.code){"不导出"}else{"已去重"});
                                }
                            });
                            row.col(|ui| {
                                ui.label(match (e.fixed || pos.pinned, e.deleted) {
                                    (true, true) => "固 删",
                                    (true, false) => "固",
                                    (false, true) => "删",
                                    (false, false) => "",
                                });
                            });
                            if self.show_sources {
                                row.col(|ui| {
                                    ui.add(egui::Label::new(&t.category).truncate())
                                        .on_hover_text(&t.category);
                                });
                                row.col(|ui| {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(if e.source_line == 0 {
                                                "新建".into()
                                            } else {
                                                e.source_line.to_string()
                                            });
                                        },
                                    );
                                });
                            }
                            row.col(|ui| {
                                ui.with_layout(
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.label(pos.weight.map_or_else(||"—".into(),|w|w.to_string())).on_hover_text(format!("原表权重：{}。这里显示合并 lex 权重，短语库使用候选位置。",e.weight.map_or_else(||"自动".into(),|w|w.to_string())));
                                    },
                                );
                            });
                            if self.show_sources {
                                row.col(|ui| {
                                    let source = if e.source_path.is_empty() {
                                        &t.source_path
                                    } else {
                                        &e.source_path
                                    };
                                    let name = std::path::Path::new(source)
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("未记录");
                                    ui.add(egui::Label::new(name).truncate()).on_hover_text(
                                        format!(
                                            "原表来源：{source}\n工作文件：{}",
                                            t.relative_path
                                        ),
                                    );
                                });
                            }
                            let hit = row.response();
                            if !toggled && hit.clicked() && ctx.input(|i| i.modifiers.command) {
                                if !self.marked.remove(&e.id) {
                                    self.marked.insert(e.id);
                                }
                                ctx.memory_mut(|m| m.request_focus(results_focus_id()));
                            } else if !toggled && hit.double_clicked() {
                                action = Some(Action::Edit(e.id));
                            } else if !toggled && hit.clicked() {
                                action = Some(Action::Select(e.id));
                            }
                            hit.context_menu(|ui| {
                                if ui.button("编辑词条").clicked() {
                                    action = Some(Action::Edit(e.id));
                                    ui.close();
                                }
                                for (label, text) in [("复制词条", &e.word), ("复制编码", &e.code)]
                                {
                                    if ui.button(label).clicked() {
                                        ctx.copy_text(text.clone());
                                        ui.close();
                                    }
                                }
                            });
                        });
                    });
            });
        if let Some(code) = rank_code {
            self.candidates.focus(&code);
            self.tab = 4;
        }
        if let Some(column) = sort {
            self.sort_by_column(column);
        }
        if let Some(action) = action {
            ctx.memory_mut(|m| m.request_focus(results_focus_id()));
            self.request(action, ctx);
        }
    }

    fn reverse_ui(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("反查与智能造词");
            ui.horizontal(|ui| {
                ui.label("查找范围");
                let mut selected = self.selected_table;
                egui::ComboBox::from_id_salt("reverse_scope")
                    .selected_text(
                        selected
                            .and_then(|i| self.store.as_ref()?.project.tables.get(i))
                            .map_or("全部分表", |t| t.alias.as_str()),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut selected, None, "全部分表");
                        if let Some(s) = &self.store {
                            for (i, t) in s.project.tables.iter().enumerate() {
                                ui.selectable_value(&mut selected, Some(i), &t.alias);
                            }
                        }
                    });
                if self.selected_table != selected {
                    self.request(Action::Table(selected), ctx);
                    self.reverse_result.clear();
                }
            });
            let selected_table = self.selected_table;
            let entries = |store: &Option<Store>| {
                store
                    .as_ref()
                    .map(|s| {
                        s.project
                            .tables
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| selected_table.is_none_or(|j| j == *i))
                            .flat_map(|(_, t)| t.entries.clone())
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
            ui.label("每行一个词，仅补不存在的编码。先在上方选择要写入的分表。");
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
                    let start = s.project.tables[i].entries.len();
                    let mut next_id = s
                        .project
                        .tables
                        .iter()
                        .flat_map(|t| &t.entries)
                        .map(|e| e.id)
                        .max()
                        .unwrap_or(0)
                        + 1;
                    let n = algorithms::fill_empty(
                        &mut s.project.tables[i].entries,
                        &words,
                        &self.scheme,
                    );
                    let t = &mut s.project.tables[i];
                    let mut edits = Vec::new();
                    for (index, e) in t.entries.iter_mut().enumerate().skip(start) {
                        e.id = next_id;
                        next_id += 1;
                        edits.push(Edit::Entry {
                            table: t.relative_path.clone(),
                            index,
                            before: None,
                            after: Some(e.clone()),
                        });
                    }
                    if !edits.is_empty() {
                        self.history.record(Edit::Batch(edits));
                    }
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
        self.poll_job(ctx);
        #[cfg(windows)]
        self.hotkey.poll();
        if self.capture.is_none() || self.worker.is_none() {
            self.frames += 1;
        }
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
        if ctx.input(|i| i.viewport().close_requested())
            && (self.worker.is_some()
                || self.new_entry_open
                || self.properties_table.is_some()
                || self.create_table_open
                || self.transfer_open
                || self.install_confirmation.is_some()
                || self.install_options_open)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.worker.is_some() {
                self.close_after_job = true;
            } else {
                self.error = "请先完成或取消当前编辑窗口，再关闭程序".into();
            }
        }
        if ctx.input(|i| i.viewport().close_requested())
            && self.worker.is_none()
            && !self.new_entry_open
            && self.properties_table.is_none()
            && !self.create_table_open
            && !self.transfer_open
            && self.install_confirmation.is_none()
            && !self.install_options_open
            && (self.dirty || self.pending_edit())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.request(Action::Close, ctx);
        }
        if self.query_due.is_some_and(|t| Instant::now() >= t) {
            self.query_due = None;
            self.filter_rows();
        }
        if !self.workspace_dialog_open() && !egui::Popup::is_any_open(ctx) && self.worker.is_none()
        {
            if self.store.is_some()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::S))
            {
                self.save_preview = true;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::F)) {
                self.tab = 0;
                if self.selected_table.is_some() {
                    self.request(Action::Table(None), ctx);
                }
                self.focus_query = !self.pending_edit();
            }
            if self.tab == 0
                && self.editor_open
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                self.editor_open = false;
                ctx.memory_mut(|m| m.request_focus(results_focus_id()));
            }
        }
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect::<Vec<_>>()
        });
        if !dropped.is_empty() && !self.workspace_dialog_open() && self.worker.is_none() {
            self.request(Action::Import(dropped), ctx);
        }
        self.toolbar(ctx);
        if let Some(worker) = &self.worker {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading("任务进行中");
                ui.spinner();
                if let Ok(text) = worker.progress.lock() {
                    ui.label(text.as_str());
                }
                ui.label("数据作业在后台运行；提交阶段会完成校验与恢复保护后返回。");
                if ui.button("请求取消（安全阶段生效）").clicked() {
                    worker.cancel.store(true, Ordering::Relaxed);
                }
            });
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        if !self.workspace_dialog_open()
            && !egui::Popup::is_any_open(ctx)
            && (!ctx.wants_keyboard_input() || ctx.memory(|m| m.has_focus(results_focus_id())))
            && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z))
        {
            self.undo(false);
        }
        if !self.workspace_dialog_open()
            && !egui::Popup::is_any_open(ctx)
            && (!ctx.wants_keyboard_input() || ctx.memory(|m| m.has_focus(results_focus_id())))
            && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Y))
        {
            self.undo(true);
        }
        match self.tab {
            0 => self.tables_ui(ctx),
            1 => self.reverse_ui(ctx),
            4 => self.candidates_ui(ctx),
            5 => self.direct_ui(ctx),
            6 => self.sync_ui(ctx),
            _ => self.tables_ui(ctx),
        }
        self.dialogs(ctx);
        self.extra_dialogs(ctx);
        self.split_dialog(ctx);
        self.scheme_dialogs(ctx);
        self.shortcut_dialog(ctx);
        self.show_notice(ctx);
    }
}
pub fn launch(
    root: PathBuf,
    resources: PathBuf,
    capture: Option<PathBuf>,
    capture_selected: Option<u64>,
) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400., 850.])
            .with_min_inner_size([1080., 680.]),
        ..Default::default()
    };
    #[cfg(windows)]
    let options = {
        let mut opts = options;
        if std::env::args_os().any(|arg| arg == "--opengl") {
            opts.renderer = eframe::Renderer::Glow;
        } else {
            opts.renderer = eframe::Renderer::Wgpu;
            opts.wgpu_options.present_mode = wgpu::PresentMode::Fifo;
            if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) =
                &mut opts.wgpu_options.wgpu_setup
            {
                setup.instance_descriptor.backends = wgpu::Backends::DX12;
            }
        }
        opts
    };
    eframe::run_native(
        "WubiLex · 码表方案",
        options,
        Box::new(move |cc| {
            Ok(Box::new(App::new(
                cc,
                root,
                resources,
                capture,
                capture_selected,
            )))
        }),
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
    fn install_notice_persists_and_distinguishes_failed_verification() {
        for success in [true, false] {
            let tmp = tempfile::tempdir().unwrap();
            let mut a = app(tmp.path().into());
            let ctx = egui::Context::default();
            let (tx, receiver) = std::sync::mpsc::channel();
            a.worker = Some(Worker {
                receiver,
                cancel: Default::default(),
                progress: Default::default(),
                system_operation: Some(false),
            });
            a.close_after_job = true;
            let result = if success {
                Ok(Outcome::Installed(wubilex_rust::system_install::Receipt {
                    restored: false,
                    targets: 4,
                    report: "installation-sandbox/fixture/report.json".into(),
                }))
            } else {
                Err(anyhow::anyhow!("未通过校验"))
            };
            tx.send(jobs::Finished {
                store: a.store.take(),
                result,
            })
            .unwrap();
            for _ in 0..2 {
                let _ = ctx.run(Default::default(), |ctx| {
                    a.poll_job(ctx);
                    a.show_notice(ctx);
                });
            }
            assert!(a.close_after_job && a.workspace_dialog_open());
            let notice = a.notice.unwrap();
            assert_eq!(notice.failure, !success);
            assert_eq!(notice.location.is_some(), success);
            if success {
                assert_eq!(notice.title, "微软五笔安装成功");
                assert!(notice.body.contains("校验 4 个文件") && notice.body.contains("注销"));
            } else {
                assert_eq!(notice.title, "未能确认安装成功");
                assert!(notice.body.contains("未通过校验"));
            }
        }
    }
    #[test]
    fn library_filters_many_presets_and_searches_across_members() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = app(tmp.path().into());
        let s = a.store.as_mut().unwrap();
        s.copy_table(0).unwrap();
        s.project.tables[0].alias = "首选字词".into();
        s.project.tables[1].alias = "用户".into();
        s.save().unwrap();
        for i in 0..16 {
            let label = format!("方案{i:02}");
            wubilex_rust::schemes::switch(
                s,
                tmp.path(),
                Some(&label),
                wubilex_rust::schemes::Mode::New,
            )
            .unwrap();
        }
        let size = egui::vec2(1080., 680.);
        a.refresh();
        let text = run_ui(&mut a, size);
        assert!(text.iter().any(|s| s == "共 17 套"));
        a.library.filter = "15".into();
        let text = run_ui(&mut a, size);
        assert!(text.iter().any(|s| s == "方案15"));
        assert!(!text.iter().any(|s| s == "方案14"));
        let ctx = egui::Context::default();
        a.code = "aaaa".into();
        a.perform(Action::Table(Some(0)), &ctx);
        assert_eq!(a.rows.len(), 1);
        assert_eq!(a.suggested_table(), Some(0));
        a.perform(Action::Table(None), &ctx);
        assert_eq!(a.rows.len(), 2);
        assert_eq!(a.code, "aaaa");
        assert_eq!(a.suggested_table(), Some(1));
        a.new_target = a.suggested_table();
        a.new_entry = Entry::new("aaaa", "再见");
        a.add_entry().unwrap();
        assert_eq!(a.selected_table, None);
        assert_eq!(a.rows.len(), 3);
        assert_eq!(
            a.store.as_ref().unwrap().project.tables[1]
                .entries
                .last()
                .unwrap()
                .word,
            "再见"
        );
        a.show_sources = true;
        assert!(
            run_ui(&mut a, egui::vec2(1400., 850.))
                .iter()
                .any(|s| s == "来源文件")
        );
    }
    #[test]
    fn import_preset_through_picker_creates_a_new_scheme() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = app(tmp.path().into());
        a.store.as_mut().unwrap().save().unwrap();
        a.resources = tmp.path().to_owned();
        let path = tmp.path().join("demo.lex");
        fs::write(
            &path,
            wubilex_rust::lex::write(&[Entry::new("ab", "测试")]).unwrap(),
        )
        .unwrap();
        a.catalog =
            vec![serde_json::json!({"name":"预设词库","relative_path":"demo.lex","records":1})];
        let ctx = egui::Context::default();
        let size = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080., 680.));
        let frame = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(size),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    app.toolbar(ctx);
                    app.tables_ui(ctx);
                    app.scheme_dialogs(ctx);
                },
            )
        };
        let click = |app: &mut App, label: &str| {
            for _ in 0..3 {
                frame(app, vec![]);
            }
            let output = frame(app, vec![]);
            let pos = output
                .shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.rect.center().to_vec2())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("缺少 {label}"));
            assert!(size.contains(pos));
            frame(app, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    app,
                    vec![egui::Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
            }
        };
        a.library.dialog = Some(schemes::Dialog::Add);
        click(&mut a, "导入…");
        click(&mut a, "创建并打开");
        let end = Instant::now() + Duration::from_secs(5);
        while a.worker.is_some() && Instant::now() < end {
            a.poll_job(&ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(a.error.is_empty(), "{}", a.error);
        assert_eq!(a.library.active.as_deref(), Some("预设词库"));
        assert_eq!(a.tab, 0);
        assert_eq!(a.rows.len(), 1);
        assert_eq!(
            Store::open(tmp.path()).unwrap().project.tables[0]
                .entries
                .len(),
            3
        );
    }

    #[test]
    fn editor_ranks_survive_filter_and_follow_merged_pin_and_undo() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = app(tmp.path().into());
        let p = &mut a.store.as_mut().unwrap().project;
        p.tables[0].entries = vec![
            Entry::new("ubu", "是不是"),
            Entry::new("ubua", "傻不傻"),
            Entry::new("ubuu", "数不胜数"),
            Entry::new("ubux", "实报实销"),
        ];
        p.tables[0].entries[1].deleted = true;
        p.tables.push(Table {
            format: "flypy".into(),
            alias: "次选字词".into(),
            entries: vec![Entry::new("ubuu", "次选"), Entry::new("ubu", "是不是")],
            ..Default::default()
        });
        p.assign_ids();
        let size = egui::vec2(1080., 680.);
        a.code = "ubu".into();
        a.refresh();
        let text = run_ui(&mut a, size);
        for value in [
            "表内词序",
            "同码名次",
            "合并权重",
            "2 / 3",
            "已去重",
            "唯一",
        ] {
            assert!(text.iter().any(|s| s == value), "缺少 {value}");
        }
        assert_eq!(a.candidates.position(2).local, None);
        assert_eq!(a.candidates.position(3).exact, Some((1, 2)));
        assert_eq!(a.candidates.position(3).weight, Some(0));
        assert_eq!(a.candidates.position(4).weight, Some(1));
        a.word = "数".into();
        a.filter_rows();
        assert_eq!(a.rows.len(), 1);
        assert_eq!(a.candidates.position(3).local, Some((2, 3)));
        a.change_rule(
            "ubuu".into(),
            Some(wubilex_rust::ranking::Rule {
                pin: Some("次选".into()),
                ..Default::default()
            }),
        )
        .unwrap();
        run_ui(&mut a, size);
        assert!(a.candidates.position(5).pinned);
        assert_eq!(a.candidates.position(3).exact, Some((2, 2)));
        assert_eq!(a.candidates.position(3).weight, Some(1));
        a.undo(false);
        run_ui(&mut a, size);
        assert_eq!(a.candidates.position(3).exact, Some((1, 2)));
        a.select(3);
        a.set_priority(0).unwrap();
        run_ui(&mut a, size);
        assert_eq!(a.candidates.position(3).local, Some((1, 3)));
        assert_eq!(a.candidates.position(3).exact, Some((1, 2)));
    }
    #[test]
    fn clicking_rank_opens_the_correct_editor() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = app(tmp.path().into());
        let ctx = egui::Context::default();
        let frame = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1080., 680.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| app.tables_ui(ctx),
            )
        };
        for label in ["1 / 1", "唯一"] {
            frame(&mut a, vec![]);
            let out = frame(&mut a, vec![]);
            let pos = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.rect.center().to_vec2())
                    }
                    _ => None,
                })
                .unwrap();
            frame(&mut a, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    &mut a,
                    vec![egui::Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
            }
            if label == "唯一" {
                assert_eq!(a.tab, 4);
            } else {
                assert_eq!(a.selected, Some(1));
                assert!(a.editor_open);
                a.editor_open = false;
            }
            assert!(!a.dirty);
        }
    }

    #[test]
    fn lex_positions_match_editor_priority_including_automatic_and_equal_weights() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = app(tmp.path().into());
        let p = &mut a.store.as_mut().unwrap().project;
        let t = &mut p.tables[0];
        t.format = "lex".into();
        t.entries = vec![
            Entry::new("aa", "甲"),
            Entry::new("aa", "乙"),
            Entry::new("aa", "丙"),
            Entry::new("aa", "丁"),
        ];
        t.entries[0].weight = Some(5);
        t.entries[2].weight = Some(1);
        t.entries[3].weight = Some(1);
        p.assign_ids();
        a.refresh();
        a.sort_by_column(10);
        assert_eq!(a.rows, vec![(0, 2), (0, 3), (0, 0), (0, 1)]);
        assert_eq!(a.candidates.position(2).weight, Some(6));
        a.sort_by_column(11);
        assert_eq!(a.rows, vec![(0, 0), (0, 1), (0, 2), (0, 3)]);
        a.sort_by_column(8);
        assert_eq!(a.rows, vec![(0, 2), (0, 3), (0, 0), (0, 1)]);
    }
    #[test]
    fn compact_filter_reset_preserves_draft_selection_order_and_project() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        a.selected_table = Some(0);
        a.select(1);
        a.draft.as_mut().unwrap().word = "未应用草稿".into();
        let before = a.store.as_ref().unwrap().project.clone();
        a.marked.insert(2);
        a.code = "不存在".into();
        a.word = "不存在".into();
        a.fuzzy = true;
        a.fixed_only = true;
        a.deleted_only = true;
        a.category = "其他分类".into();
        a.duplicate_mode = 2;
        a.sort_column = 2;
        a.sort_descending = true;
        a.query_due = Some(Instant::now());
        a.refresh();
        assert!(a.rows.is_empty());
        assert_eq!(a.filter_summary().len(), 5);
        a.reset_query_filters();
        assert!(a.filter_summary().is_empty());
        assert!(a.code.is_empty() && a.word.is_empty() && a.query_due.is_none());
        assert_eq!(a.rows, vec![(0, 1), (0, 2), (0, 0)]);
        assert_eq!(a.selected_table, Some(0));
        assert_eq!(a.selected, Some(1));
        assert_eq!(a.marked, HashSet::from([2]));
        assert_eq!(a.draft.as_ref().unwrap().word, "未应用草稿");
        assert!(a.pending_edit() && !a.dirty);
        assert_eq!(a.store.as_ref().unwrap().project, before);
    }
    #[test]
    fn new_table_add_edit_transfer_save_reopen_and_undo_workflow() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        a.table_alias = "目标表".into();
        a.table_category = "主码".into();
        a.create_table().unwrap();
        let target = a.store.as_ref().unwrap().project.tables[1]
            .relative_path
            .clone();
        a.new_entry = Entry::new("ymyx", "有没有");
        a.add_entry().unwrap();
        let added = a.selected.unwrap();
        a.draft.as_mut().unwrap().fixed = true;
        a.apply().unwrap();
        a.undo(false);
        assert!(!a.original.as_ref().unwrap().fixed);
        a.undo(true);
        assert!(a.original.as_ref().unwrap().fixed);
        a.marked.insert(1);
        a.transfer_target = target;
        a.transfer_moving = true;
        a.transfer_selected().unwrap();
        assert_eq!(a.store.as_ref().unwrap().project.tables[0].entries.len(), 2);
        let ctx = egui::Context::default();
        a.queue_save(&ctx);
        for _ in 0..300 {
            a.poll_job(&ctx);
            if a.worker.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(a.worker.is_none() && !a.dirty, "{}", a.error);
        let reopened = Store::open(temp.path()).unwrap();
        assert_eq!(reopened.project.tables[1].entries.len(), 2);
        assert_eq!(reopened.project.tables[1].entries[0].id, added);
        a.undo(false);
        assert_eq!(a.store.as_ref().unwrap().project.tables[0].entries.len(), 3);
        assert!(a.dirty);
        a.undo(true);
        assert!(!a.dirty);
    }
    #[test]
    fn invalid_add_or_draft_does_not_change_history_or_project() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        let mut t = Table {
            format: "lex".into(),
            relative_path: "work/b.lex".into(),
            entries: vec![Entry::new("aa", "甲"), Entry::new("bb", "乙")],
            ..Default::default()
        };
        t.entries[0].id = 4;
        t.entries[0].weight = Some(u16::MAX);
        t.entries[1].id = 5;
        t.entries[1].weight = None;
        a.store.as_mut().unwrap().project.tables.push(t);
        a.selected_table = Some(1);
        a.new_entry = Entry::new("aa", "丙");
        let before = a.store.as_ref().unwrap().project.clone();
        assert!(a.add_entry().is_err());
        assert!(!a.history.can_undo());
        assert!(!a.dirty);
        assert_eq!(a.store.as_ref().unwrap().project, before);
        a.select(5);
        a.draft.as_mut().unwrap().code = "aa".into();
        assert!(a.apply().is_err());
        assert_eq!(a.store.as_ref().unwrap().project, before);
        assert!(a.pending_edit());
        assert!(!a.history.can_undo());
        a.select(1);
        a.draft.as_mut().unwrap().code = " aaaa ".into();
        assert!(a.apply().is_err());
        assert_eq!(a.store.as_ref().unwrap().project, before);
    }
    #[test]
    fn view_sort_keeps_draft_identity_and_disk_priority_deleted_rows_are_not_duplicates() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        a.select(1);
        a.draft.as_mut().unwrap().word = "草稿".into();
        let before = a.store.as_ref().unwrap().project.clone();
        a.sort_by_column(2);
        assert_eq!(a.rows, vec![(0, 0), (0, 2), (0, 1)]);
        a.sort_by_column(2);
        assert_eq!(a.rows, vec![(0, 1), (0, 2), (0, 0)]);
        a.sort_by_column(2);
        assert_eq!(a.rows, vec![(0, 0), (0, 1), (0, 2)]);
        assert!(a.pending_edit());
        assert_eq!(a.selected, Some(1));
        assert!(!a.dirty);
        assert_eq!(a.store.as_ref().unwrap().project, before);
        let t = &mut a.store.as_mut().unwrap().project.tables[0];
        let mut live = t.entries[0].clone();
        live.id = 4;
        let mut deleted = live.clone();
        deleted.id = 5;
        deleted.deleted = true;
        t.entries.extend([live, deleted]);
        a.duplicate_mode = 2;
        a.refresh();
        assert_eq!(a.rows, vec![(0, 0), (0, 3)]);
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

    #[test]
    fn batch_filter_and_undo_preserve_hidden_selection() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        a.select(1);
        a.marked.extend([1, 3]);
        a.code = "bb".into();
        a.refresh();
        a.batch("delete").unwrap();
        assert!(a.dirty);
        assert_eq!(a.selected, Some(1));
        assert!(a.store.as_ref().unwrap().project.tables[0].entries[2].deleted);
        a.undo(false);
        assert!(!a.dirty);
        assert!(!a.store.as_ref().unwrap().project.tables[0].entries[2].deleted);
        a.category = "不存在".into();
        a.refresh();
        assert!(a.rows.is_empty());
        a.category.clear();
        a.code.clear();
        a.duplicate_mode = 3;
        a.refresh();
        assert_eq!(a.rows.len(), 3);
    }
    #[test]
    fn priority_rank_cache_and_undo_keep_other_table_weights_and_hidden_selection() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        let t = &mut a.store.as_mut().unwrap().project.tables[0];
        t.format = "lex".into();
        t.entries[0].code = "aa".into();
        t.entries[1].code = "aa".into();
        t.entries[2].code = "ab".into();
        for (e, w) in t.entries.iter_mut().zip([50, 999, 555]) {
            e.weight = Some(w);
        }
        let mut other = t.clone();
        other.relative_path = "work/other.lex".into();
        for e in &mut other.entries {
            e.id += 3;
        }
        a.store.as_mut().unwrap().project.tables.push(other.clone());
        a.select(2);
        a.word = "长".into();
        a.refresh();
        assert_eq!(a.priority_current, 2);
        assert_eq!(a.priority_rows.len(), 2);
        a.set_priority(0).unwrap();
        assert_eq!(a.selected, Some(2));
        assert_eq!(a.priority_current, 1);
        assert_eq!(a.priority_rows[0].0, 2);
        assert_eq!(a.store.as_ref().unwrap().project.tables[1], other);
        assert_eq!(
            a.store.as_ref().unwrap().project.tables[0].entries[2].weight,
            Some(555)
        );
        a.undo(false);
        assert_eq!(a.priority_current, 2);
        assert!(!a.dirty);
        a.draft.as_mut().unwrap().code = "bb".into();
        assert!(a.set_priority(0).is_err());
        assert!(a.pending_edit());
    }
    #[test]
    fn ordinary_noop_and_reorder_undo_preserve_weights() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        let t = &mut a.store.as_mut().unwrap().project.tables[0];
        t.format = "lex".into();
        t.entries[0].code = "aa".into();
        t.entries[1].code = "aa".into();
        t.entries[2].code = "ab".into();
        for (e, w) in t.entries.iter_mut().zip([0, 999, 555]) {
            e.weight = Some(w);
        }
        a.select(1);
        a.reorder("up").unwrap();
        assert!(!a.dirty);
        assert!(!a.history.can_undo());
        a.select(2);
        a.reorder("preferred").unwrap();
        assert!(a.dirty);
        assert_eq!(
            a.store.as_ref().unwrap().project.tables[0].entries[2].weight,
            Some(555)
        );
        a.undo(false);
        let t = &a.store.as_ref().unwrap().project.tables[0];
        assert_eq!(
            t.entries.iter().map(|e| e.weight).collect::<Vec<_>>(),
            [Some(0), Some(999), Some(555)]
        );
        assert!(!a.dirty);
    }
    #[test]
    fn table_order_history_keeps_selection_bound_to_file() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        let mut copy = a.store.as_ref().unwrap().project.tables[0].clone();
        copy.relative_path = "work/copy.txt".into();
        for e in &mut copy.entries {
            e.id += 3;
        }
        let p = &mut a.store.as_mut().unwrap().project;
        p.tables.push(copy);
        let before = p.tables.iter().map(|t| t.relative_path.clone()).collect();
        p.tables.swap(0, 1);
        a.history.record(Edit::Tables {
            before,
            after: p.tables.iter().map(|t| t.relative_path.clone()).collect(),
        });
        a.selected_table = Some(1);
        a.dirty = true;
        a.undo(false);
        assert_eq!(a.selected_table, Some(0));
        assert!(!a.dirty);
        a.undo(true);
        assert_eq!(a.selected_table, Some(1));
    }
    #[test]
    #[ignore = "explicit release performance measurement; no machine-specific pass threshold"]
    fn measure_large_query() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        let t = &mut a.store.as_mut().unwrap().project.tables[0];
        t.entries.clear();
        for i in 0..160000 {
            let mut e = Entry::new(
                if i % 2 == 0 { "ymyx" } else { "hhhx" },
                &format!("合成词{i}"),
            );
            e.id = i + 1;
            t.entries.push(e);
        }
        a.code = "ymy".into();
        let begin = Instant::now();
        a.refresh();
        let prefix = begin.elapsed();
        assert_eq!(a.rows.len(), 80000);
        a.duplicate_mode = 1;
        let begin = Instant::now();
        a.refresh();
        let duplicate = begin.elapsed();
        assert_eq!(a.rows.len(), 80000);
        println!(
            "synthetic_records=160000 prefix_ms={:.3} duplicate_ms={:.3}",
            prefix.as_secs_f64() * 1000.,
            duplicate.as_secs_f64() * 1000.
        );
    }
    #[test]
    fn background_save_reports_success_and_preserves_external_conflicts() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        let ctx = egui::Context::default();
        a.dirty = true;
        a.queue_save(&ctx);
        assert!(a.worker.is_some());
        assert!(a.store.is_none());
        let finish = |a: &mut App| {
            let end = Instant::now() + Duration::from_secs(5);
            while a.worker.is_some() && Instant::now() < end {
                a.poll_job(&ctx);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(a.worker.is_none());
            assert!(a.store.is_some());
        };
        finish(&mut a);
        assert!(!a.dirty);
        assert!(Store::open(temp.path()).is_ok());
        a.select(1);
        a.draft.as_mut().unwrap().word = "修改".into();
        a.apply().unwrap();
        let target = a.store.as_ref().unwrap().resolve("work/a.txt").unwrap();
        fs::write(&target, b"external").unwrap();
        a.queue_save(&ctx);
        finish(&mut a);
        assert!(a.dirty);
        assert!(!a.error.is_empty());
        assert_eq!(fs::read(target).unwrap(), b"external");
    }
    #[test]
    fn word_conversion_job_waits_for_confirmation_and_save() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        let store = a.store.as_mut().unwrap();
        store.project.tables[0].entries[0].word = "头发".into();
        store.save().unwrap();
        let target = store.resolve("work/a.txt").unwrap();
        let original = fs::read(&target).unwrap();
        let ctx = egui::Context::default();
        a.select(1);
        a.start_job(Job::ConvertWords(0, OpenccConfig::S2t), &ctx);
        let deadline = Instant::now() + Duration::from_secs(10);
        while a.worker.is_some() && Instant::now() < deadline {
            a.poll_job(&ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(a.error.is_empty(), "{}", a.error);
        let (_, edits) = a.word_conversion.take().expect("应生成简繁预览");
        assert_eq!(a.draft.as_ref().unwrap().word, "头发");
        assert!(!a.dirty);
        a.apply_word_conversion(edits).unwrap();
        assert_eq!(a.draft.as_ref().unwrap().word, "頭髮");
        assert!(a.dirty);
        assert_eq!(fs::read(&target).unwrap(), original);
        a.undo(false);
        assert_eq!(a.draft.as_ref().unwrap().word, "头发");
        a.undo(true);
        a.store.as_mut().unwrap().save().unwrap();
        let reopened = Store::open(temp.path()).unwrap();
        assert_eq!(reopened.project.tables[0].entries[0].word, "頭髮");
    }

    fn run_ui(app: &mut App, size: egui::Vec2) -> Vec<String> {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut texts = Vec::new();
        // 面板高度在首帧测量，第二帧才是稳定布局；两帧都跑一遍再取文本。
        for _ in 0..2 {
            let output = ctx.run(input.clone(), |ctx| {
                app.toolbar(ctx);
                if app.tab == 0 {
                    app.tables_ui(ctx);
                } else if app.tab == 4 {
                    app.candidates_ui(ctx);
                } else if app.tab == 5 {
                    app.direct_ui(ctx);
                } else if app.tab == 6 {
                    app.sync_ui(ctx);
                }
            });
            texts = output
                .shapes
                .into_iter()
                .filter_map(|clipped| match clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
        }
        texts
    }
    #[test]
    fn result_grid_click_keyboard_and_editor_use_the_existing_draft_guard() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = app(temp.path().into());
        let ctx = egui::Context::default();
        let frame = |app: &mut App, time, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1400., 850.),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| app.tables_ui(ctx),
            )
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&mut app, 0., vec![]);
        let output = frame(&mut app, 0.1, vec![]);
        let table_header = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text() == "表名" => {
                        Some(text.pos + egui::vec2(-7., text.galley.rect.center().y))
                    }
                    _ => None,
                })
                .expect("表名应在表头中")
        };
        let divider = table_header(&output);
        let dragged = divider - egui::vec2(40., 0.);
        let mouse = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&mut app, 0.11, vec![egui::Event::PointerMoved(divider)]);
        frame(&mut app, 0.12, vec![mouse(divider, true)]);
        frame(&mut app, 0.13, vec![egui::Event::PointerMoved(dragged)]);
        frame(&mut app, 0.14, vec![mouse(dragged, false)]);
        let output = frame(&mut app, 0.15, vec![]);
        assert!(table_header(&output).x < divider.x - 20.);
        let pos = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == "甲" => {
                    Some(text.pos + text.galley.rect.center().to_vec2())
                }
                _ => None,
            })
            .expect("首条词条应在结果表中");
        frame(
            &mut app,
            0.2,
            vec![egui::Event::PointerMoved(pos), mouse(pos, true)],
        );
        frame(&mut app, 0.3, vec![mouse(pos, false)]);
        assert_eq!(app.selected, Some(1));
        assert!(!app.editor_open);

        frame(&mut app, 0.4, vec![key(egui::Key::ArrowDown)]);
        assert_eq!(app.selected, Some(2));
        frame(&mut app, 0.5, vec![key(egui::Key::Space)]);
        assert_eq!(app.marked, HashSet::from([2]));
        frame(&mut app, 0.6, vec![key(egui::Key::F2)]);
        assert!(app.editor_open);
        frame(&mut app, 0.7, vec![]);
        app.draft.as_mut().unwrap().word = "待应用".into();
        app.request(Action::Edit(1), &ctx);
        assert!(matches!(app.pending, Some(Action::Edit(1))));
        assert_eq!(app.selected, Some(2));
        assert_eq!(app.draft.as_ref().unwrap().word, "待应用");
    }

    #[test]
    fn sync_tab_preview_is_read_only_until_confirmed_and_saved() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        a.tab = 6;
        assert!(a.save());
        let ctx = egui::Context::default();
        let size = egui::vec2(1080., 680.);
        let main = run_ui(&mut a, size);
        assert!(main.iter().any(|t| t.contains("GitHub 私有同步")));
        assert!(main.iter().any(|t| t.contains("绑定并比较")));
        assert!(main.iter().any(|t| t.contains("生成手机词表")));
        let finish = |a: &mut App| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while a.worker.is_some() && Instant::now() < deadline {
                a.poll_job(&ctx);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(a.worker.is_none() && a.error.is_empty(), "{}", a.error);
        };
        let project = temp.path().join("project.json");
        let original = fs::read(&project).unwrap();
        fs::write(temp.path().join("flypy_top.txt"), "新词\txx\t8\n").unwrap();
        a.start_job(Job::SyncPreview(temp.path().into(), true), &ctx);
        finish(&mut a);
        let view = run_ui(&mut a, size);
        assert!(view.iter().any(|t| t.contains("合并预览")));
        assert!(view.iter().any(|t| t.contains("新词")));
        assert!(!a.dirty);
        assert_eq!(a.store.as_ref().unwrap().project.tables.len(), 1);
        let plan = a.sync.preview.clone().unwrap();
        a.start_job(Job::SyncApply(plan, Default::default()), &ctx);
        finish(&mut a);
        assert!(a.dirty);
        assert_eq!(a.store.as_ref().unwrap().project.tables.len(), 2);
        assert_eq!(fs::read(&project).unwrap(), original);
        a.queue_save(&ctx);
        finish(&mut a);
        let reopened = Store::open(temp.path()).unwrap();
        assert_eq!(reopened.project.rankings["xx"].pin.as_deref(), Some("新词"));
        assert_eq!(reopened.project.tables[1].entries[0].word, "新词");
    }

    #[test]
    fn whole_scheme_is_distinct_from_the_selected_member() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = app(tmp.path().into());
        a.store.as_mut().unwrap().project.tables[0].alias = "首选字词".into();
        a.store.as_mut().unwrap().copy_table(0).unwrap();
        a.selected_table = Some(1);
        a.tab = 0;
        a.refresh();
        let text = run_ui(&mut a, egui::vec2(1080., 680.));
        for expected in ["共 1 套", "小鹤音形", "2 张分表", "安装到微软五笔"] {
            assert!(text.iter().any(|s| s.contains(expected)), "{expected}");
        }
    }

    #[test]
    fn compact_toolbar_ui_renders_at_default_and_min_width() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        a.focus_query = true;
        for size in [egui::vec2(1400., 850.), egui::vec2(1080., 680.)] {
            let texts = run_ui(&mut a, size);
            for expected in [
                "WubiLex",
                "导入",
                "保存方案",
                "项目",
                "工具",
                "编码",
                "筛选",
                "匹配",
                "序号",
                "标记",
                "全部分表",
            ] {
                assert!(
                    texts.iter().any(|t| t.contains(expected)),
                    "缺少界面文字：{expected}（{size:?}）"
                );
            }
        }
        assert!(!a.focus_query);
        a.select(1);
        a.editor_open = true;
        let narrow = run_ui(&mut a, egui::vec2(1080., 680.));
        assert!(narrow.iter().any(|text| text == "应用修改"));
        assert!(narrow.iter().any(|text| text == "甲"));
    }

    #[test]
    fn ranking_pane_and_commands_render_and_undo() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        a.selected_table = Some(0);
        a.new_entry = Entry::new("aaaa", "丙");
        a.add_entry().unwrap();
        a.tab = 4;
        a.candidates.focus("aaaa");
        let size = egui::vec2(1080., 680.);
        let texts = run_ui(&mut a, size);
        for label in ["名次", "来源码表", "权重", "移到指定", "固顶", "甲", "丙"] {
            assert!(
                texts.iter().any(|t| t.contains(label)),
                "{label}: {texts:?}"
            );
        }
        a.change_rule(
            "aaaa".into(),
            Some(wubilex_rust::ranking::Rule {
                order: vec![],
                pin: Some("丙".into()),
            }),
        )
        .unwrap();
        let first = |a: &App| {
            delivery::preview(&a.store.as_ref().unwrap().project, None)
                .unwrap()
                .entries
                .into_iter()
                .find(|e| e.code == "aaaa")
                .unwrap()
                .word
        };
        assert_eq!(first(&a), "丙");
        a.undo(false);
        assert_eq!(first(&a), "甲");
        a.undo(true);
        assert_eq!(first(&a), "丙");
        a.tab = 5;
        let texts = run_ui(&mut a, size);
        for label in ["oju", "ojs", "打开记事本", "打开计算器"] {
            assert!(texts.iter().any(|t| t.contains(label)));
        }
    }
    #[test]
    fn exact_and_marked_history_are_independent() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        a.selected_table = Some(0);
        a.new_entry = Entry::new("a", "甲乙");
        a.update_suggestions();
        assert!(a.suggestions.iter().any(|t| t.contains("aabb")));
        a.add_entry().unwrap();
        a.code = "a".into();
        a.exact = true;
        a.refresh();
        assert_eq!(a.rows.len(), 1);
        a.marked.insert(a.selected.unwrap());
        a.undo(false);
        assert!(a.marked.is_empty());
        a.new_entry = Entry::new("a", "新");
        a.add_entry().unwrap();
        assert!(a.marked.is_empty());
    }

    #[test]
    fn bulk_selection_is_exact_visible_and_undoable() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        let ids = matching_rows(
            &a.store.as_ref().unwrap().project,
            &a.rows,
            "甲\n乙丙\n长码\n甲",
        );
        assert_eq!(ids, HashSet::from([1, 3]));
        a.marked = ids;
        a.batch("delete").unwrap();
        a.deleted_only = true;
        a.refresh();
        assert_eq!(a.rows.len(), 2);
        assert!(matching_rows(&a.store.as_ref().unwrap().project, &a.rows, "乙").is_empty());
        a.undo(false);
        assert!(a.rows.is_empty());
    }

    #[test]
    fn drag_second_candidate_to_first_and_reopen() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = app(temp.path().into());
        let t = flypy::parse(
            "---config@码表分类=主码\n---config@码表别名=次选字词\n丙\taaaa\n",
            "work/b.txt",
        )
        .unwrap();
        let s = a.store.as_mut().unwrap();
        s.project.tables.push(t);
        s.project.assign_ids();
        a.candidates.focus("aaaa");
        let ctx = egui::Context::default();
        let frame = |app: &mut App, time, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1080., 680.),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| app.candidates_ui(ctx),
            )
        };
        let mouse = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&mut a, 0., vec![]);
        let out = frame(&mut a, 0.1, vec![]);
        let center = |label: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.rect.center().to_vec2())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("缺少 {label}"))
        };
        let from = center("≡  2");
        let to = center("甲");
        frame(
            &mut a,
            0.2,
            vec![egui::Event::PointerMoved(from), mouse(from, true)],
        );
        frame(
            &mut a,
            0.3,
            vec![egui::Event::PointerMoved(from + egui::vec2(12., 0.))],
        );
        frame(&mut a, 0.4, vec![egui::Event::PointerMoved(to)]);
        frame(&mut a, 0.5, vec![mouse(to, false)]);
        let s = a.store.as_mut().unwrap();
        assert_eq!(s.project.rankings["aaaa"].order, ["丙", "甲"]);
        s.save().unwrap();
        let p = Store::open(temp.path()).unwrap().project;
        let rows = delivery::preview(&p, None).unwrap().entries;
        assert_eq!(rows[0].code, "aaa");
        assert_eq!(rows[0].word, "甲");
        assert_eq!(rows[1].word, "丙");
    }

    #[cfg(windows)]
    #[test]
    fn direct_is_off_by_default_and_counts_only_normal_active_words() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = app(tmp.path().into());
        let p = &mut a.store.as_mut().unwrap().project;
        let mut deleted = Entry::new("oju", "已删除");
        deleted.deleted = true;
        p.tables[0].entries.extend([
            Entry::new("oju", "同码词"),
            Entry::new("oju", "$ddcmd(run(notepad.exe),[记事本])"),
            deleted,
        ]);
        p.assign_ids();
        a.refresh();
        a.tab = 5;
        let size = egui::vec2(1080., 680.);
        let labels = run_ui(&mut a, size);
        for label in [
            "启用快捷键",
            "Ctrl + Alt + O",
            "同码普通词条 1 条",
            "打开记事本",
            "打开计算器",
        ] {
            assert!(labels.iter().any(|s| s == label), "{label}: {labels:?}");
        }
        assert!(a.hotkey.active().is_none());
        a.store.as_mut().unwrap().project.tables[0]
            .entries
            .retain(|e| e.word != "同码词");
        a.refresh();
        assert!(
            !run_ui(&mut a, size)
                .iter()
                .any(|s| s.contains("同码普通词条"))
        );
    }
}
