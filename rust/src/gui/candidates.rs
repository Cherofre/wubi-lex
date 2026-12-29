use super::*;
use wubilex_rust::{
    direct,
    model::Project,
    ranking::{self, Rule},
};

#[derive(Default)]
pub(super) struct Pane {
    query: String,
    code: String,
    group: Option<Index>,
    positions: Option<HashMap<u64, Position>>,
    pub(super) position_error: String,
    error: String,
    rank: usize,
    edited_only: bool,
    macros: Option<Vec<(usize, usize)>>,
    direct_counts: [usize; 2],
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Position {
    pub local: Option<(usize, usize)>,
    pub exact: Option<(usize, usize)>,
    pub weight: Option<u16>,
    pub pinned: bool,
}

/// Full-table positions stay stable while a view is filtered or sorted. ID 0
/// belongs to generated short codes and must never claim a source row.
fn positions(p: &Project) -> Result<HashMap<u64, Position>> {
    let mut ranks =
        HashMap::<u64, Position>::with_capacity(p.tables.iter().map(|t| t.entries.len()).sum());
    for t in &p.tables {
        for group in operations::candidate_groups(t)? {
            for (idx, &row) in group.iter().enumerate() {
                ranks.entry(t.entries[row].id).or_default().local = Some((idx + 1, group.len()));
            }
        }
    }
    let output = ranking::build(p, None)?;
    for group in output.entries.chunk_by(|a, b| a.code == b.code) {
        let pinned = p.rankings.get(&group[0].code).and_then(|r| r.pin.as_ref());
        for (idx, e) in group.iter().enumerate() {
            if e.id == 0 {
                continue;
            }
            if let Some(pos) = ranks.get_mut(&e.id) {
                pos.exact = Some((idx + 1, group.len()));
                pos.weight = e.weight;
                pos.pinned = idx == 0 && pinned == Some(&e.word);
            }
        }
    }
    Ok(ranks)
}
struct Index {
    rows: Vec<Entry>,
    groups: Vec<std::ops::Range<usize>>,
    sources: HashMap<u64, usize>,
    fixed: HashSet<(String, String)>,
    excluded: usize,
    commands: usize,
}
impl Index {
    fn build(p: &Project) -> Result<Self> {
        let output = ranking::base(p, None)?;
        let mut start = 0;
        let groups = output
            .entries
            .chunk_by(|a, b| a.code == b.code)
            .map(|r| {
                let range = start..start + r.len();
                start = range.end;
                range
            })
            .collect();
        let sources = p
            .tables
            .iter()
            .enumerate()
            .flat_map(|(ti, t)| t.entries.iter().map(move |e| (e.id, ti)))
            .collect();
        Ok(Self {
            rows: output.entries,
            groups,
            sources,
            fixed: p
                .tables
                .iter()
                .filter(|t| t.format == "flypy")
                .flat_map(|t| &t.entries)
                .filter(|e| !e.deleted && e.fixed)
                .map(|e| (e.code.clone(), e.word.clone()))
                .collect(),
            excluded: output.excluded.len(),
            commands: output
                .excluded
                .iter()
                .filter(|e| direct::is_macro(&e.word))
                .count(),
        })
    }
    fn key(&self, i: usize) -> &str {
        &self.rows[self.groups[i].start].code
    }
}
impl Pane {
    pub(super) fn prepare_positions(&mut self, p: &Project) {
        if self.positions.is_none() && self.position_error.is_empty() {
            match positions(p) {
                Ok(ranks) => self.positions = Some(ranks),
                Err(e) => self.position_error = e.to_string(),
            }
        }
    }
    pub(super) fn position(&self, id: u64) -> Position {
        self.positions
            .as_ref()
            .and_then(|m| m.get(&id))
            .copied()
            .unwrap_or_default()
    }
    pub(super) fn invalidate(&mut self) {
        self.positions = None;
        self.position_error.clear();
        self.group = None;
        self.macros = None;
        self.error.clear();
    }
    pub(super) fn focus(&mut self, code: &str) {
        self.query = code.into();
        self.code = code.into();
        self.rank = 1;
        self.edited_only = false;
    }
}
impl App {
    pub(super) fn change_rule(&mut self, code: String, after: Option<Rule>) -> Result<()> {
        ensure!(!self.pending_edit(), "请先处理编辑草稿");
        let p = &mut self.store.as_mut().context("项目不可用")?.project;
        let before = p.rankings.get(&code).cloned();
        if before == after {
            return Ok(());
        }
        let edit = Edit::Ranking {
            code: code.clone(),
            before,
            after,
        };
        edit.apply_forward(p)?;
        self.history.record(edit);
        self.candidates.positions = None;
        self.candidates.position_error.clear();
        self.dirty = true;
        if matches!(self.sort_column, 8 | 11) {
            self.sort_rows();
        }
        self.message = format!("已更新 {code} 的跨表排序，保存方案后保留");
        Ok(())
    }
    pub(super) fn candidates_ui(&mut self, ctx: &egui::Context) {
        let can_correct = !self.pending_edit() && !self.workspace_dialog_open();
        let mut preview_shortcuts = false;
        let Some(store) = &self.store else {
            return;
        };
        let p = &store.project;
        let pane = &mut self.candidates;
        if pane.group.is_none() && pane.error.is_empty() {
            match Index::build(p) {
                Ok(g) => pane.group = Some(g),
                Err(e) => pane.error = e.to_string(),
            }
        }
        let Some(index) = &pane.group else {
            egui::CentralPanel::default().show(ctx, |ui| warn_note(ui, &pane.error));
            return;
        };
        egui::SidePanel::left("codes")
            .default_width(230.)
            .show(ctx, |ui| {
                ui.heading("完整编码");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut pane.query)
                            .hint_text("按编码前缀筛选")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    pane.code.clear();
                    pane.rank = 1;
                }
                if ui
                    .checkbox(
                        &mut pane.edited_only,
                        format!("仅已调整 · {}", p.rankings.len()),
                    )
                    .changed()
                {
                    pane.code.clear();
                }
                let prefix = pane.query.trim().to_ascii_lowercase();
                let lo = index
                    .groups
                    .partition_point(|r| index.rows[r.start].code < prefix);
                let count = index.groups[lo..]
                    .partition_point(|r| index.rows[r.start].code.starts_with(&prefix));
                let filtered: Vec<usize> = if pane.edited_only {
                    (lo..lo + count)
                        .filter(|i| p.rankings.contains_key(index.key(*i)))
                        .collect()
                } else {
                    vec![]
                };
                let n = if pane.edited_only {
                    filtered.len()
                } else {
                    count
                };
                let at = |i: usize| {
                    if pane.edited_only {
                        filtered[i]
                    } else {
                        lo + i
                    }
                };
                if n == 0 {
                    pane.code.clear();
                } else if pane.code.is_empty()
                    || (pane.edited_only && !p.rankings.contains_key(&pane.code))
                    || index
                        .groups
                        .binary_search_by(|r| index.rows[r.start].code.cmp(&pane.code))
                        .is_err()
                {
                    pane.code = index.key(at(0)).to_string();
                }
                weak_note(ui, &format!("{n} 组 · 右侧数字为候选数"));
                egui::ScrollArea::vertical()
                    .id_salt(&prefix)
                    .show_rows(ui, 24., n, |ui, range| {
                        for i in range {
                            let j = at(i);
                            let code = index.key(j);
                            let star = if p.rankings.contains_key(code) {
                                "  •"
                            } else {
                                ""
                            };
                            if ui
                                .selectable_label(
                                    code == pane.code,
                                    RichText::new(format!(
                                        "{code:6}  {:>5}{star}",
                                        index.groups[j].len()
                                    ))
                                    .monospace(),
                                )
                                .clicked()
                            {
                                pane.code = code.to_owned();
                                pane.rank = 1;
                            }
                        }
                    });
            });
        let code = pane.code.clone();
        let mut change = None;
        let mut edit_id = None;
        let mut move_item = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("微软五笔 · 合并候选");
                if p.tables.iter().any(|t| t.format=="flypy" && t.alias.contains("首选字词")) {
                    let cached=wubilex_rust::presets::available(&self.library.home,&self.resources,wubilex_rust::presets::FLYPY);
                    preview_shortcuts = ui.add_enabled(can_correct,egui::Button::new(if cached {"校正三码首选…"} else {"下载小鹤预设并校正三码…"}))
                        .on_hover_text("首次使用可从 wubi.aardio.com 下载小鹤音形小词库，校验后逐组预览差异").clicked();
                }
                ui.label(format!("{} 条可导出", index.rows.len()));
                weak_note(ui, &format!("排除 {} 条，含 {} 条宏", index.excluded, index.commands));
            });
            weak_note(
                ui,
                "同码默认优先小鹤 #固，手动调序和固顶优先。权重不代表打字次数。单表导出不应用这里的调整。",
            );
            ui.separator();
            let Ok(i) = index.groups.binary_search_by(|r| index.rows[r.start].code.cmp(&code)) else {
                ui.label("没有匹配的候选。直通请到「工具 → 查看直通原文」查看，长码和快符保留在码表编辑中。");
                return;
            };
            let mut rows = index.rows[index.groups[i].clone()].to_vec();
            if rows[0].id == 0 && code.len() == 3 {
                weak_note(ui, "自动简码取自同前三码的四码词。可点「校正三码首选」核对，也可在码表编辑里调整表内词序。");
            }
            let old = p.rankings.get(&code);
            let mut rule = old.cloned().unwrap_or_default();
            if let Err(e) = rule.apply(&mut rows) {
                warn_note(ui, &e.to_string());
                return;
            }
            if wubilex_rust::phrase::needs_phrase(&code, rows.iter().map(|e| e.word.as_str())) {
                warn_note(ui, "微软分库时此组进入短语库，按当前名次导出。");
            }
            let locked = rule.pin.as_ref().is_some_and(|w| w == &rows[0].word);
            let n = rows.len();
            pane.rank = pane.rank.clamp(1, n);
            ui.horizontal_wrapped(|ui| {
                ui.heading(RichText::new(&code).monospace());
                ui.label(format!("{n} 个候选"));
                if let Some(w) = &rule.pin {
                    ui.label(if locked {
                        format!("固顶 · {w}")
                    } else {
                        format!("固顶词已缺失 · {w}")
                    });
                    if ui.button("取消固顶").clicked() {
                        rule.pin = None;
                        change = Some((!rule.order.is_empty()).then(|| rule.clone()));
                    }
                }
                if ui.add_enabled(old.is_some(), egui::Button::new("恢复默认顺序")).clicked() {
                    change = Some(None);
                }
            });
            ui.horizontal(|ui| {
                weak_note(ui, "拖动左侧手柄，或指定目标名次");
                ui.add(egui::DragValue::new(&mut pane.rank).range(1..=n).prefix("第 ").suffix(" 位"));
            });
            ui.separator();
            if rows.windows(2).any(|pair| pair[0].weight > pair[1].weight) {
                ui.horizontal_wrapped(|ui| {
                    warn_note(ui, "文件顺序和权重顺序不同，当前显示文件顺序。");
                    if ui.button("按权重从小到大重排").clicked() {
                        rows.sort_by_key(|e| e.weight);
                        rule.order = rows.iter().map(|e| e.word.clone()).collect();
                        change = Some(Some(rule.clone()));
                    }
                });
            }
            let mut drags = None;
            TableBuilder::new(ui)
                .id_salt(("candidate_rows", &code))
                .striped(true)
                .column(Column::exact(52.))
                .column(Column::remainder().at_least(90.).clip(true))
                .column(Column::initial(132.).clip(true))
                .column(Column::exact(54.))
                .column(Column::exact(316.))
                .header(25., |mut row| {
                    for label in ["名次", "候选", "来源码表", "权重", "调整当前完整编码"] {
                        row.col(|ui| {
                            ui.strong(label);
                        });
                    }
                })
                .body(|body| {
                    body.rows(34., n, |mut row| {
                        let j = row.index();
                        let e = &rows[j];
                        let frozen = locked && j == 0;
                        row.col(|ui| {
                            ui.dnd_drag_source(egui::Id::new(("order", &code, j)), (code.clone(), j), |ui| {
                                ui.label(format!("≡  {}", j + 1));
                            });
                        });
                        row.col(|ui| {
                            let word = if frozen { format!("{} · 固顶", e.word) }
                            else if !index.fixed.is_empty() && index.fixed.contains(&(e.code.clone(),e.word.clone())) {format!("{} · #固",e.word)}
                            else { e.word.clone() };
                            ui.add(egui::Label::new(RichText::new(word).strong()).truncate()).on_hover_text(&e.word);
                        });
                        row.col(|ui| {
                            if let Some(t) = index.sources.get(&e.id).map(|t| &p.tables[*t]) {
                                if ui
                                    .add(egui::Button::new(&t.alias).truncate())
                                    .on_hover_text(format!("{} · 打开源词条", t.alias))
                                    .clicked()
                                {
                                    edit_id = Some(e.id);
                                }
                            } else {
                                ui.label("自动简码");
                            }
                        });
                        row.col(|ui| {
                            ui.monospace(e.weight.unwrap_or_default().to_string());
                        });
                        row.col(|ui| {
                            ui.horizontal(|ui| {
                                for (label, to) in [
                                    ("上移", j.checked_sub(1)),
                                    ("下移", (j + 1 < n).then_some(j + 1)),
                                    ("首选", Some(0)),
                                    ("移到指定", Some(pane.rank - 1)),
                                ] {
                                    if ui
                                        .add_enabled(!frozen && to.is_some_and(|k| k != j && (!locked || k > 0)), egui::Button::new(label))
                                        .clicked()
                                    {
                                        move_item = Some((j, to.unwrap()));
                                    }
                                }
                                if ui
                                    .add_enabled(!frozen, egui::Button::new("固顶"))
                                    .on_hover_text("锁定合并首位，替换已有固顶。小鹤 #固 标记保持原样")
                                    .clicked()
                                {
                                    rule.pin = Some(e.word.clone());
                                    change = Some(Some(rule.clone()));
                                }
                            });
                        });
                        let response = row.response();
                        if response.dnd_hover_payload::<(String, usize)>().is_some() {
                            ui_paint_line(ctx, &response);
                        }
                        if let Some(from) = response.dnd_release_payload::<(String, usize)>()
                            && from.0 == code
                        {
                            drags = Some((from.1, j));
                        }
                    })
                });
            if let Some((a, b)) = move_item.or(drags)
                && a < n
                && b < n
                && a != b
            {
                if locked && (a == 0 || b == 0) {
                    self.error = "请先取消固顶，再移动首位".into();
                } else {
                    let e = rows.remove(a);
                    rows.insert(b, e);
                    rule.order = rows.into_iter().map(|e| e.word).collect();
                    change = Some(Some(rule));
                }
            }
        });
        if preview_shortcuts {
            self.start_job(
                Job::Shortcuts(self.library.home.clone(), self.resources.clone()),
                ctx,
            );
            return;
        }
        if let Some(rule) = change
            && let Err(e) = self.change_rule(code.clone(), rule)
        {
            self.error = e.to_string();
        }
        if let Some(id) = edit_id {
            self.open_source(id, code, ctx);
        }
    }
}
fn ui_paint_line(ctx: &egui::Context, r: &egui::Response) {
    let rect = r.rect;
    ctx.layer_painter(r.layer_id).hline(
        rect.x_range(),
        rect.bottom(),
        (2., Color32::from_rgb(40, 125, 210)),
    );
}

impl App {
    fn open_source(&mut self, id: u64, code: String, ctx: &egui::Context) {
        self.tab = 0;
        self.selected_table = None;
        self.clear_query();
        self.code = code;
        self.exact = true;
        self.filter_rows();
        self.request(Action::Edit(id), ctx);
    }
    pub(super) fn update_suggestions(&mut self) {
        self.suggestions.clear();
        let Some(s) = &self.store else {
            return;
        };
        let word = self.new_entry.word.trim();
        let code = self.new_entry.code.trim();
        if word.is_empty() && code.is_empty() {
            return;
        }
        let mut matches = BTreeSet::new();
        let mut collisions = 0;
        let mut duplicate = false;
        let mut chars = HashMap::<char, String>::new();
        for t in &s.project.tables {
            for e in t.entries.iter().filter(|e| !e.deleted) {
                if e.code == code {
                    collisions += 1;
                    duplicate |= e.word == word;
                }
                if e.word == word {
                    matches.insert(e.code.as_str());
                }
                if e.code.len() == 4
                    && wubilex_rust::lex::valid_code(&e.code)
                    && e.word.chars().count() == 1
                {
                    let c = e.word.chars().next().unwrap();
                    if word.contains(c) {
                        chars.entry(c).or_insert_with(|| e.code.clone());
                    }
                }
            }
        }
        if !matches.is_empty() {
            self.suggestions.push(format!(
                "已有编码  {}",
                matches.into_iter().take(10).collect::<Vec<_>>().join("  ")
            ));
        }
        if let Some(c) = algorithms::combine(&chars, word, &self.scheme) {
            self.suggestions
                .push(format!("按单字全码推算（{}）  {c}", self.scheme));
        }
        if collisions > 0 {
            self.suggestions.push(format!(
                "项目同码 {collisions} 条{}",
                if duplicate { " · 此词已存在" } else { "" }
            ));
        }
    }
    pub(super) fn direct_ui(&mut self, ctx: &egui::Context) {
        let mut jump = None;
        let mut source = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("小鹤直通");
            ui.add_space(6.);
            #[cfg(windows)]
            self.hotkey.show(ui);
            ui.separator();
            if let Some(store) = &self.store
                && self.candidates.macros.is_none()
            {
                let mut list = Vec::new();
                self.candidates.direct_counts = [0; 2];
                for (ti, table) in store.project.tables.iter().enumerate() {
                    for (ei, row) in table.entries.iter().enumerate().filter(|(_, e)| !e.deleted) {
                        if direct::is_macro(&row.word) {
                            list.push((ti, ei));
                        } else if let Some(action) = direct::Action::lookup(&row.code) {
                            let slot = match action {
                                direct::Action::Notepad => 0,
                                direct::Action::Calculator => 1,
                            };
                            self.candidates.direct_counts[slot] += 1;
                        }
                    }
                }
                self.candidates.macros = Some(list);
            }
            ui.strong("窗口内试用");
            weak_note(ui, "微软五笔码表不执行直通命令。原始命令保留在方案里，安装时会跳过。下方按钮仅供管理器内试用。");
            ui.horizontal(|ui| {
                ui.label("试输");
                ui.add(egui::TextEdit::singleline(&mut self.direct_code).hint_text("oju 或 ojs").desired_width(150.));
                if ui.button("清空").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.direct_code.clear();
                }
            });
            let query = self.direct_code.trim().to_ascii_lowercase();
            for (i, a) in direct::Action::ALL.into_iter().enumerate() {
                let code = a.code();
                ui.horizontal(|ui| {
                    if ui.selectable_label(query == code, RichText::new(code).monospace().size(18.)).clicked() {
                        jump = Some(code);
                    }
                    ui.label(format!("打开{}", a.label()));
                    let n = self.candidates.direct_counts[i];
                    if n > 0 {
                        ui.label(format!("同码普通词条 {n} 条")).on_hover_text("直通与词库分开，普通词条仍按原顺序输入");
                    }
                    #[cfg(windows)]
                    if ui.add_enabled(query == code, egui::Button::new("确认打开")).clicked() {
                        match a.launch() {
                            Ok(()) => {
                                self.message = format!("已请求打开{}", a.label());
                                self.direct_code.clear();
                            }
                            Err(e) => self.error = e.to_string(),
                        }
                    }
                });
            }
            ui.separator();
            ui.heading("导入的宏");
            weak_note(ui, "保留小鹤原文，可在码表编辑编辑。导入内容不会自动执行，也不会作为普通候选写入微软词库。");
            if let (Some(s), Some(macros)) = (&self.store, &self.candidates.macros) {
                let matches: Vec<_> = macros
                    .iter()
                    .copied()
                    .filter(|&(ti, ei)| s.project.tables[ti].entries[ei].code.starts_with(&query))
                    .collect();
                if matches.is_empty() {
                    weak_note(ui, "当前没有匹配的宏。上方两条内置直通可独立试用。");
                }
                egui::ScrollArea::vertical().id_salt(&query).show_rows(ui, 25., matches.len(), |ui, range| {
                    for j in range {
                        let (ti, ei) = matches[j];
                        let t = &s.project.tables[ti];
                        let e = &t.entries[ei];
                        ui.horizontal(|ui| {
                            ui.monospace(&e.code);
                            if ui.small_button("编辑原文").clicked() {
                                source = Some((e.id, e.code.clone()));
                            }
                            ui.label(&t.alias);
                            ui.label(direct::Action::parse(&e.word).map(|a| a.label()).unwrap_or("仅保留"));
                            ui.add(egui::Label::new(&e.word).truncate()).on_hover_text(&e.word);
                        });
                    }
                });
            }
        });
        if let Some((id, code)) = source {
            self.open_source(id, code, ctx);
        }
        if let Some(code) = jump {
            self.direct_code = code.into();
        }
    }
}

impl App {
    pub(super) fn shortcut_dialog(&mut self, ctx: &egui::Context) {
        let Some(plan) = &mut self.shortcut_plan else {
            return;
        };
        let (apply, close) = egui::Modal::new(egui::Id::new("flypy_shortcut_review"))
            .show(ctx, |ui| {
                shortcut_review(ui, plan, &mut self.shortcut_filter)
            })
            .inner;
        if apply {
            let count = plan.rows.iter().filter(|s| s.selected).count();
            let result = plan.edit().and_then(|edit| {
                edit.apply_forward(&mut self.store.as_mut().context("项目不可用")?.project)?;
                self.history.record(edit);
                Ok(())
            });
            match result {
                Ok(()) => {
                    self.dirty = true;
                    self.refresh();
                    self.message =
                        format!("已校正 {count} 组三码首选，可撤销。请保存方案后重新安装。");
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        if apply || close {
            self.shortcut_plan = None;
        }
    }
}

fn shortcut_review(
    ui: &mut egui::Ui,
    plan: &mut wubilex_rust::shortcuts::Plan,
    filter: &mut String,
) -> (bool, bool) {
    ui.set_width(690.);
    ui.heading("校正三码首选");
    weak_note(
        ui,
        "对照「小鹤音形（小词库）」，仅调整「首选字词」中的四码行序。已有三码、个人设置和非字母顺序的组会跳过。",
    );
    ui.add_space(6.);
    if plan.rows.is_empty() {
        ui.label("没有发现可安全校正的三码首选。");
        return (false, ui.button("关闭").clicked());
    }
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(filter)
                .hint_text("查三码、全码或词条")
                .desired_width(200.),
        );
        for (label, value) in [("全部勾选", true), ("全部取消", false)] {
            if ui.button(label).clicked() {
                for row in &mut plan.rows {
                    row.selected = value;
                }
            }
        }
    });
    let query = filter.trim().to_ascii_lowercase();
    let shown: Vec<usize> = plan
        .rows
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            (s.full_code.starts_with(&query)
                || s.current.contains(&query)
                || s.preferred.contains(&query))
            .then_some(i)
        })
        .collect();
    ui.horizontal(|ui| {
        ui.label(format!("匹配 {} / {} 组", shown.len(), plan.rows.len()));
        if ui.button("只勾选匹配项").clicked() {
            for row in &mut plan.rows {
                row.selected = false;
            }
            for &i in &shown {
                plan.rows[i].selected = true;
            }
        }
        weak_note(ui, "搜索不会自动取消其他勾选。");
    });
    let height = (ui.ctx().content_rect().height() * 0.46).min(425.);
    TableBuilder::new(ui)
        .id_salt(("shortcuts", &query))
        .striped(true)
        .min_scrolled_height(height)
        .max_scroll_height(height)
        .column(Column::exact(42.))
        .column(Column::exact(70.))
        .column(Column::remainder().clip(true))
        .column(Column::remainder().clip(true))
        .column(Column::exact(92.))
        .header(26., |mut row| {
            for label in ["应用", "三码", "当前首选", "建议首选", "建议词全码"] {
                row.col(|ui| {
                    ui.strong(label);
                });
            }
        })
        .body(|body| {
            body.rows(28., shown.len(), |mut row| {
                let s = &mut plan.rows[shown[row.index()]];
                row.col(|ui| {
                    ui.checkbox(&mut s.selected, "");
                });
                row.col(|ui| {
                    ui.monospace(&s.code);
                });
                row.col(|ui| {
                    ui.add(egui::Label::new(&s.current).truncate())
                        .on_hover_text(&s.current);
                });
                row.col(|ui| {
                    ui.add(egui::Label::new(RichText::new(&s.preferred).strong()).truncate())
                        .on_hover_text(&s.preferred);
                });
                row.col(|ui| {
                    ui.monospace(&s.full_code);
                });
            });
        });
    ui.separator();
    let count = plan.rows.iter().filter(|s| s.selected).count();
    let mut apply = false;
    let mut close = false;
    ui.horizontal(|ui| {
        apply = primary_button(ui, count > 0, &format!("应用勾选的 {count} 组")).clicked();
        close = ui.button("取消").clicked();
        weak_note(ui, "可撤销。保存方案并重新安装后在微软五笔生效。");
    });

    (apply, close)
}
