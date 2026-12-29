use super::*;
use wubilex_rust::schemes;

#[derive(Default)]
pub(super) struct Pane {
    pub home: PathBuf,
    pub active: Option<String>,
    pub main_label: String,
    pub names: Option<Vec<String>>,
    pub archived: Vec<String>,
    pub filter: String,
    pub dialog: Option<Dialog>,
    pub sources: Vec<(String, PathBuf)>,
    pub search: String,
    pub name: String,
    pub reveal: bool,
    pub(super) detach: Option<String>,
}
pub(super) enum Dialog {
    Add,
    Name(schemes::Mode),
    Manage,
    Archive(String),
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
    pub(super) fn show_library(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.library.names.is_none() {
            let (names, archive) = schemes::catalog(&self.library.home).unwrap_or_else(|e| {
                self.error = e.to_string();
                Default::default()
            });
            self.library.names = Some(names);
            self.library.archived = archive;
        }
        let names = self.library.names.as_deref().unwrap_or_default();
        let clean = !self.dirty && !self.pending_edit();
        let mut change = None;
        ui.horizontal(|ui| {
            ui.strong("我的方案");
            weak_note(ui, &format!("共 {} 套", names.len() + 1));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button("管理")
                    .on_hover_text("归档或恢复方案")
                    .clicked()
                {
                    self.library.dialog = Some(Dialog::Manage);
                }
            });
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.library.filter)
                .hint_text("搜索方案名称")
                .desired_width(f32::INFINITY),
        );
        let query = self.library.filter.trim().to_lowercase();
        let height = (ui.available_height() * 0.35).clamp(102., 240.);
        egui::ScrollArea::vertical()
            .id_salt("scheme_names")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                ui.spacing_mut().button_padding.y = 3.;
                let mut found = false;
                for name in std::iter::once(None).chain(names.iter().map(Some)) {
                    let label = name.unwrap_or(&self.library.main_label);
                    if !label.to_lowercase().contains(&query) {
                        continue;
                    }
                    found = true;
                    let active = name == self.library.active.as_ref();
                    let row = ui
                        .add_enabled_ui(active || clean, |ui| {
                            ui.add_sized(
                                [ui.available_width(), 26.],
                                egui::Button::selectable(
                                    active,
                                    RichText::new(label).color(if active {
                                        ACCENT
                                    } else {
                                        Color32::from_rgb(43, 58, 69)
                                    }),
                                )
                                .right_text(if active { "当前" } else { "" })
                                .truncate(),
                            )
                        })
                        .inner;
                    if active && self.library.reveal {
                        row.scroll_to_me(None);
                        self.library.reveal = false;
                    }
                    if row.clicked() && !active {
                        change = Some(name.cloned());
                    }
                    row.on_hover_text(if active {
                        format!("{label} · 当前方案")
                    } else if clean {
                        format!("打开 {label}，不会改变系统词库")
                    } else {
                        "请先保存当前修改再切换方案".to_owned()
                    });
                }
                if !found {
                    weak_note(ui, "没有匹配的方案");
                }
            });
        if ui
            .add_enabled(
                clean,
                egui::Button::new("＋  添加方案").min_size(egui::vec2(ui.available_width(), 31.)),
            )
            .on_hover_text("从 WubiLex 导入、复制当前方案或新建")
            .on_disabled_hover_text("请先保存当前方案")
            .clicked()
        {
            self.add_scheme();
        }
        if let Some(name) = change {
            self.start_job(
                Job::Scheme(self.library.home.clone(), name, schemes::Mode::Open),
                ctx,
            );
        }
    }
    pub(super) fn add_scheme(&mut self) {
        self.library.sources = std::env::var_os("LOCALAPPDATA")
            .map(|base| schemes::local_sources(&PathBuf::from(base).join("aardio/std/wubi")))
            .unwrap_or_default();
        self.library.search.clear();
        self.library.dialog = Some(Dialog::Add);
    }
    pub(super) fn scheme_dialogs(&mut self, ctx: &egui::Context) {
        let mut job = None;
        let unsaved = self.dirty || self.pending_edit();
        if let Some(dialog) = self.library.dialog.take() {
            let mut next = None;
            let mut close = false;
            let response = egui::Modal::new(egui::Id::new("manage_scheme")).show(ctx, |ui| {
                ui.set_width(if matches!(dialog, Dialog::Add) {
                    560.
                } else {
                    420.
                });
                ui.horizontal(|ui| {
                    ui.heading(match &dialog {
                        Dialog::Add => "添加方案",
                        Dialog::Name(schemes::Mode::Copy) => "复制当前方案",
                        Dialog::Name(schemes::Mode::Import(_)) => "导入为独立方案",
                        Dialog::Name(_) => "新建空白方案",
                        Dialog::Manage => "管理方案",
                        Dialog::Archive(_) => "归档方案",
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button("关闭").clicked();
                    });
                });
                ui.separator();
                match &dialog {
                    Dialog::Add => {
                        ui.horizontal(|ui| {
                            if ui.button("从文件导入…").clicked()
                                && let Some(path) = rfd::FileDialog::new()
                                    .add_filter(
                                        "词库或项目",
                                        &["lex", "lzma", "json", "txt", "csv", "yaml", "ini"],
                                    )
                                    .pick_file()
                            {
                                self.library.name = path
                                    .file_stem()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .trim_end_matches(".lex")
                                    .to_owned();
                                next = Some(Dialog::Name(schemes::Mode::Import(path)));
                            }
                            if ui.button("新建空白方案").clicked() {
                                self.library.name.clear();
                                next = Some(Dialog::Name(schemes::Mode::New));
                            }
                            if ui.button("复制当前方案").clicked() {
                                self.library.name = format!("{} - 副本", self.library.label());
                                next = Some(Dialog::Name(schemes::Mode::Copy));
                            }
                        });
                        ui.add_space(6.);
                        ui.strong("从 WubiLex 导入");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.library.search)
                                .desired_width(f32::INFINITY)
                                .hint_text("查找本机词库或预设，如 五笔86、小鹤音形"),
                        );
                        let q = self.library.search.trim().to_lowercase();
                        let mut picked = None;
                        egui::ScrollArea::vertical()
                            .id_salt(("wubi_sources", &q))
                            .max_height((ctx.content_rect().height() - 280.).clamp(140., 415.))
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 3.;
                                let mut line =
                                    |ui: &mut egui::Ui,
                                     name: &str,
                                     path: &PathBuf,
                                     info: String, preset:Option<&str>| {
                                        if !name.to_lowercase().contains(&q) {
                                            return;
                                        }
                                        ui.horizontal(|ui| {
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(282., 28.),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.set_min_width(282.);
                                                    ui.add(egui::Label::new(name).truncate())
                                                        .on_hover_text(path.display().to_string());
                                                },
                                            );
                                            weak_note(ui, &info);
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let used = self
                                                        .library
                                                        .names
                                                        .iter()
                                                        .flatten()
                                                        .any(|n| n == name);
                                                    let download = preset.is_some_and(|rel|!wubilex_rust::presets::available(&self.library.home,&self.resources,rel));
                                                    if ui
                                                        .add_enabled(
                                                            path.is_file()||preset.is_some(),
                                                            egui::Button::new(if download {"下载…"} else if used {
                                                                "另存为…"
                                                            } else {
                                                                "导入…"
                                                            }),
                                                        )
                                                        .clicked()
                                                    {
                                                        picked = Some((
                                                            if used {
                                                                format!("{name} - 副本")
                                                            } else {
                                                                name.to_owned()
                                                            },
                                                            path.clone(),preset.map(str::to_owned),
                                                        ));
                                                    }
                                                },
                                            );
                                        });
                                    };
                                ui.strong(format!(
                                    "本机 WubiLex  ·  {}",
                                    self.library.sources.len()
                                ));
                                for (name, path) in &self.library.sources {
                                    line(
                                        ui,
                                        name,
                                        path,
                                        if path.extension().is_some_and(|x| x == "json") {
                                            "完整项目"
                                        } else {
                                            "本地码表"
                                        }
                                        .into(),None,
                                    );
                                }
                                if self.library.sources.is_empty() {
                                    weak_note(ui, "未发现本地词库，可从文件导入。");
                                }
                                ui.separator();
                                ui.strong(format!("WubiLex 预设  ·  {}", self.catalog.len()));
                                weak_note(ui,"点击「下载」从 wubi.aardio.com 获取所选词库，校验后保存在本机。");
                                for item in &self.catalog {
                                    if let (Some(name), Some(relative)) =
                                        (item["name"].as_str(), item["relative_path"].as_str())
                                    {
                                        let rel = std::path::Path::new(relative);
                                        if rel
                                            .components()
                                            .all(|c| matches!(c, std::path::Component::Normal(_)))
                                        {
                                            line(
                                                ui,
                                                name,
                                                &self.resources.join(rel),
                                                format!(
                                                    "{} 条",
                                                    item["records"].as_u64().unwrap_or(0)
                                                ),wubilex_rust::presets::known(relative).map(|_|relative),
                                            );
                                        }
                                    }
                                }
                                if self.catalog.is_empty() {
                                    weak_note(ui, "尚未加载预设资源，可选择本机词库或文件。");
                                }
                            });
                        if let Some((name,_,Some(relative))) = picked {
                            close=true;
                            job=Some(Job::Preset(self.library.home.clone(),self.resources.clone(),relative,name));
                        } else if let Some((name, path,None)) = picked {
                            self.library.name = name;
                            next = Some(Dialog::Name(schemes::Mode::Import(path)));
                        }
                        weak_note(ui, "每次导入创建一套独立方案，原文件和当前方案保持不变。");
                    }
                    Dialog::Name(mode) => {
                        if let schemes::Mode::Import(path) = mode {
                            ui.add(egui::Label::new(path.display().to_string()).wrap());
                        }
                        ui.label("方案名称");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.library.name)
                                .desired_width(f32::INFINITY),
                        );
                        let name = self.library.name.trim();
                        let duplicate = name == self.library.main_label
                            || self
                                .library
                                .names
                                .iter()
                                .flatten()
                                .chain(&self.library.archived)
                                .any(|s| s.eq_ignore_ascii_case(name));
                        if duplicate {
                            warn_note(ui, "已有同名方案，请换一个名称或从归档恢复。");
                        }
                        ui.horizontal(|ui| {
                            if ui.button("返回").clicked() {
                                next = Some(Dialog::Add);
                            }
                            if primary_button(
                                ui,
                                !name.is_empty() && !unsaved && !duplicate,
                                "创建并打开",
                            )
                            .clicked()
                            {
                                job = Some(Job::Scheme(
                                    self.library.home.clone(),
                                    Some(name.into()),
                                    mode.clone(),
                                ));
                                close = true;
                            }
                        });
                    }
                    Dialog::Manage => {
                        weak_note(
                            ui,
                            "默认方案和当前方案受保护。归档只隐藏方案，词库和备份都会保留。",
                        );
                        let mut restore = None;
                        egui::ScrollArea::vertical()
                            .max_height(360.)
                            .show(ui, |ui| {
                                ui.label(format!("{}    ·    默认方案", self.library.main_label));
                                for name in self.library.names.iter().flatten() {
                                    ui.horizontal(|ui| {
                                        let active = self.library.active.as_ref() == Some(name);
                                        if ui
                                            .add_enabled(
                                                !active,
                                                egui::Button::new(if active {
                                                    "当前"
                                                } else {
                                                    "归档"
                                                }),
                                            )
                                            .clicked()
                                        {
                                            next = Some(Dialog::Archive(name.clone()));
                                        }
                                        ui.label(name);
                                    });
                                }
                                ui.separator();
                                ui.strong(format!("已归档  ·  {}", self.library.archived.len()));
                                for name in &self.library.archived {
                                    ui.horizontal(|ui| {
                                        if ui.button("恢复").clicked() {
                                            restore = Some(name.clone());
                                        }
                                        ui.label(name);
                                    });
                                }
                            });
                        if let Some(name) = restore {
                            self.set_archive(&name, false);
                            close = true;
                        }
                        if ui.button("刷新方案列表").clicked() {
                            self.library.names = None;
                            close = true;
                        }
                    }
                    Dialog::Archive(name) => {
                        ui.label(format!("确认将「{name}」移出方案列表？"));
                        weak_note(ui, "你随时可以在「管理 → 已归档」恢复它。");
                        ui.horizontal(|ui| {
                            if ui.button("取消").clicked() {
                                next = Some(Dialog::Manage);
                            }
                            if ui.button("确认归档").clicked() {
                                self.set_archive(name, true);
                                close = true;
                            }
                        });
                    }
                }
            });
            if !close && !response.should_close() {
                self.library.dialog = next.or(Some(dialog));
            }
        }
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
        if let Some(job) = job {
            self.start_job(job, ctx);
        }
    }

    fn set_archive(&mut self, name: &str, hide: bool) {
        if let Some(store) = &self.store {
            match schemes::archive(&self.library.home, store, name, hide) {
                Ok(()) => {
                    self.library.names = None;
                    self.message = format!("{}「{name}」", if hide { "已归档" } else { "已恢复" });
                }
                Err(e) => self.error = e.to_string(),
            }
        }
    }
}
