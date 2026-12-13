use super::*;
use wubilex_rust::schemes;

#[derive(Default)]
pub(super) struct Pane {
    pub home: PathBuf,
    pub active: Option<String>,
    pub main_label: String,
    pub names: Option<Vec<String>>,
    pub name: String,
    pub(super) detach: Option<String>,
}
impl Pane {
    pub fn label(&self) -> &str {
        self.active.as_deref().unwrap_or(&self.main_label)
    }
    pub fn update_label(&mut self, store: Option<&Store>) {
        if self.active.is_none() {
            self.main_label = if store.is_some_and(|s| {
                s.project.tables.iter().any(|t| {
                    t.format == "flypy"
                        && (t.alias.contains("首选字词") || t.category.starts_with("主码"))
                })
            }) {
                "小鹤音形"
            } else {
                "默认方案"
            }
            .into();
        }
    }
}
impl App {
    pub(super) fn schemes_ui(&mut self, ctx: &egui::Context) {
        if self.library.names.is_none() {
            match schemes::list(&self.library.home) {
                Ok(names) => self.library.names = Some(names),
                Err(e) => {
                    self.error = format!("{e:#}");
                    self.library.names = Some(vec![]);
                }
            }
        }
        let mut job = None;
        let mut edit = None;
        let unsaved = self.dirty || self.pending_edit();
        let render = |ui: &mut egui::Ui| {
            ui.add_space(6.);
            ui.horizontal_wrapped(|ui| {
                ui.heading("我的方案");
                ui.label(format!(
                    "共 {} 套",
                    1 + self.library.names.as_ref().map_or(0, Vec::len)
                ));
                if ui.small_button("刷新").clicked() {
                    self.library.names = None;
                }
                if unsaved {
                    warn_note(ui, "当前方案有未保存的修改");
                    if ui.button("检查并保存").clicked() {
                        self.save_preview = true;
                    }
                }
            });
            weak_note(
                ui,
                "每套方案包含一组分表、个人词条和排序。切换方案只打开工作副本，安装需要单独确认。",
            );
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let names = self.library.names.as_deref().unwrap_or_default();
                for name in std::iter::once(None).chain(names.iter().map(Some)) {
                    let current = self.library.active.as_ref() == name;
                    let title = name.unwrap_or(&self.library.main_label);
                    if ui
                        .add_enabled(
                            !unsaved,
                            egui::Button::selectable(
                                current,
                                if current {
                                    format!("{title}  ·  当前")
                                } else {
                                    title.clone()
                                },
                            ),
                        )
                        .clicked()
                        && !current
                    {
                        job = Some(Job::Scheme(
                            self.library.home.clone(),
                            name.cloned(),
                            schemes::Mode::Open,
                        ));
                    }
                }
            });
            ui.add_space(6.);
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.library.name)
                        .desired_width(210.)
                        .hint_text("输入新方案名称"),
                );
                let valid = !unsaved
                    && !self.library.name.trim().is_empty()
                    && self.library.name.trim() != self.library.main_label;
                for (title, mode) in [
                    ("新建空白方案", schemes::Mode::New),
                    ("复制当前方案", schemes::Mode::Copy),
                ] {
                    if ui.add_enabled(valid, egui::Button::new(title)).clicked() {
                        job = Some(Job::Scheme(
                            self.library.home.clone(),
                            Some(self.library.name.trim().into()),
                            mode,
                        ));
                    }
                }
            });
            ui.add_space(12.);
            let Some(s) = &self.store else { return };
            let tables = &s.project.tables;
            let total: usize = tables.iter().map(|t| t.entries.len()).sum();
            ui.group(|ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.heading(self.library.label());
                    ui.label(format!("{} 张分表   ·   {total} 条记录", tables.len()));
                    if ui.button("编辑全部分表").clicked() {
                        edit = Some(None);
                    }
                    if primary_button(ui, !unsaved && total > 0, "预览整套安装到微软五笔").clicked()
                    {
                        job = Some(Job::SchemePreview);
                    }
                });
                weak_note(
                    ui,
                    "先合并所有分表和现有用户短语，检查不兼容项并备份原件。预览不会更改 Windows。",
                );
                if tables.is_empty() {
                    ui.label("通过上方「导入」添加这套方案的分表。");
                }
            });
            ui.add_space(6.);
            TableBuilder::new(ui)
                .id_salt("scheme_members")
                .striped(true)
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::exact(50.))
                .column(Column::remainder().clip(true))
                .column(Column::initial(178.).clip(true))
                .column(Column::exact(106.))
                .column(Column::exact(160.))
                .header(27., |mut row| {
                    for h in ["顺序", "分表", "分类", "记录数", "操作"] {
                        row.col(|ui| {
                            ui.strong(h);
                        });
                    }
                })
                .body(|body| {
                    body.rows(31., tables.len(), |mut row| {
                        let i = row.index();
                        let t = &tables[i];
                        row.col(|ui| {
                            ui.label((i + 1).to_string());
                        });
                        row.col(|ui| {
                            ui.label(t.alias.rsplit(" - ").next().unwrap_or(&t.alias))
                                .on_hover_text(&t.alias);
                        });
                        row.col(|ui| {
                            ui.label(&t.category);
                        });
                        row.col(|ui| {
                            ui.label(t.entries.len().to_string());
                        });
                        row.col(|ui| {
                            ui.horizontal(|ui| {
                                if ui.button("编辑分表").clicked() {
                                    edit = Some(Some(i));
                                }
                                if ui
                                    .add_enabled(!unsaved, egui::Button::new("移出"))
                                    .on_disabled_hover_text("请先保存方案")
                                    .clicked()
                                {
                                    self.library.detach = Some(t.relative_path.clone());
                                }
                            });
                        });
                    })
                });
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).fill(WORKSPACE))
            .show(ctx, render);
        if let Some(path) = self.library.detach.clone() {
            if let Some(t) = self
                .store
                .as_ref()
                .and_then(|s| s.project.tables.iter().find(|t| t.relative_path == path))
            {
                egui::Modal::new(egui::Id::new("detach_table")).show(ctx, |ui| {
                    ui.heading("移出分表");
                    ui.label(format!(
                        "从「{}」移出「{}」的 {} 条记录？",
                        self.library.label(),
                        t.alias,
                        t.entries.len()
                    ));
                    ui.label("保存前会备份完整方案。源文件和已安装的词库都保持不变。");
                    ui.horizontal(|ui| {
                        if ui.button("取消").clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Escape))
                        {
                            self.library.detach = None;
                        }
                        if ui
                            .add_enabled(!unsaved, egui::Button::new("备份并移出"))
                            .clicked()
                        {
                            job = Some(Job::Detach(path));
                            self.library.detach = None;
                        }
                    });
                });
            } else {
                self.library.detach = None;
            }
        }
        if let Some(index) = edit {
            self.tab = 0;
            self.reset_query_filters();
            self.request(Action::Table(index), ctx);
        }
        if let Some(job) = job {
            self.start_job(job, ctx);
        }
    }
}
