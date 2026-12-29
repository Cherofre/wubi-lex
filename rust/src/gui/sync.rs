use super::*;
use std::{collections::BTreeMap, sync::Arc};
use wubilex_rust::personal::{Plan, Profile, Value};

#[derive(Default)]
pub(super) struct Pane {
    pub from_backup: bool,
    pub cloud: super::cloud::Cloud,
    pub preview: Option<Arc<Plan>>,
    pub choices: BTreeMap<String, bool>,
    filter: String,
    full: bool,
    conflicts_only: bool,
}
impl Pane {
    pub fn new(store: Option<&Store>) -> Self {
        let mut pane = Self::default();
        if let Some(s) = store
            && let Ok(b) = wubilex_rust::github::binding(s)
        {
            pane.cloud.bound = b.id != 0;
            pane.cloud.repo = b.repo;
        }
        pane
    }
    pub fn reset(&mut self, plan: Option<Arc<Plan>>) {
        self.from_backup = false;
        self.preview = plan;
        self.choices.clear();
        self.filter.clear();
        self.conflicts_only = false;
    }
    fn grid(&mut self, ui: &mut egui::Ui, profile: &Profile) {
        let plan = self.preview.as_deref();
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .desired_width(186.)
                    .hint_text("筛选编码或词条"),
            );
            if let Some(plan) = plan {
                ui.label(format!(
                    "更新 {}   冲突 {}   相同或较旧 {}",
                    plan.accepted.len(),
                    plan.conflicts.len(),
                    plan.incoming.len() - plan.accepted.len() - plan.conflicts.len()
                ));
                if !plan.conflicts.is_empty() {
                    ui.checkbox(&mut self.conflicts_only, "只看冲突");
                }
            } else {
                let deleted = profile
                    .values()
                    .filter(|r| matches!(r.value, Value::Word { deleted: true, .. }))
                    .count();
                let rules = profile
                    .values()
                    .filter(|r| matches!(r.value, Value::Ranking(_)))
                    .count();
                ui.label(format!(
                    "保留 {}    删除 {}    排序设置 {}",
                    profile.len() - deleted - rules,
                    deleted,
                    rules
                ));
            }
        });
        let rows: Vec<_> = plan
            .map_or(profile, |p| &p.incoming)
            .keys()
            .filter(|k| {
                k.contains(self.filter.trim())
                    && (!self.conflicts_only || plan.is_some_and(|p| p.conflicts.contains(*k)))
            })
            .collect();
        let mut grid = TableBuilder::new(ui)
            .id_salt(("personal", plan.is_some()))
            .striped(true)
            .column(Column::initial(92.).clip(true))
            .column(Column::initial(145.).clip(true))
            .column(Column::remainder().clip(true));
        if plan.is_some() {
            grid = grid
                .column(Column::remainder().clip(true))
                .column(Column::exact(163.));
        }
        grid.header(26., |mut row| {
            let (base, source) = if self.from_backup {
                ("云端", "原本机")
            } else {
                ("本机", "导入文件")
            };
            for label in ["编码", "词条", base, source, "采用"]
                .iter()
                .take(if plan.is_some() { 5 } else { 3 })
            {
                row.col(|ui| {
                    ui.strong(*label);
                });
            }
        })
        .body(|body| {
            body.rows(31., rows.len(), |mut row| {
                let key = rows[row.index()];
                let (code, word) = key.split_once('\t').unwrap_or((key, "整组排序"));
                row.col(|ui| {
                    ui.label(code).on_hover_text(code);
                });
                row.col(|ui| {
                    ui.label(word).on_hover_text(word);
                });
                row.col(|ui| {
                    let text = profile
                        .get(key)
                        .map(|r| r.value.describe())
                        .unwrap_or_else(|| "无个人设置".into());
                    ui.add(egui::Label::new(&text).truncate())
                        .on_hover_text(text);
                });
                if let Some(plan) = plan {
                    row.col(|ui| {
                        let text = plan.incoming[key].value.describe();
                        ui.add(egui::Label::new(&text).truncate())
                            .on_hover_text(text);
                    });
                    row.col(|ui| {
                        if plan.conflicts.contains(key) {
                            ui.horizontal(|ui| {
                                let names = if self.from_backup {
                                    ["云端", "原本机"]
                                } else {
                                    ["本机", "导入"]
                                };
                                for (remote, name) in [(false, names[0]), (true, names[1])] {
                                    if ui
                                        .selectable_label(
                                            self.choices.get(key) == Some(&remote),
                                            name,
                                        )
                                        .clicked()
                                    {
                                        self.choices.insert(key.clone(), remote);
                                    }
                                }
                            });
                        } else if plan.accepted.contains(key) {
                            ui.colored_label(
                                ACCENT,
                                if self.from_backup {
                                    "用原本机"
                                } else {
                                    "导入"
                                },
                            );
                        } else {
                            weak_note(
                                ui,
                                if self.from_backup {
                                    "保留云端"
                                } else {
                                    "保留本机"
                                },
                            );
                        }
                    });
                }
            })
        });
    }
}
impl App {
    pub(super) fn sync_ui(&mut self, ctx: &egui::Context) {
        let mut job = None;
        let mut reload = false;
        let content = |ui: &mut egui::Ui| {
            let Some(store) = &self.store else { return };
            let profile = &store.project.personal;
            if self.dirty || self.pending_edit() {
                self.sync.cloud.invalidate();
                self.sync.preview = None;
                self.sync.conflicts_only = false;
                ui.horizontal_wrapped(|ui| {
                    warn_note(ui, "当前有未保存的修改。保存后才能同步或生成手机词表。");
                    if primary_button(ui, true, "检查并保存").clicked() {
                        self.save_preview = true;
                    }
                    if ui.button("重新加载…").clicked() {
                        reload = true;
                    }
                });
                ui.separator();
                ui.strong("已记录的个人改动（编辑将在保存时更新）");
            } else if let Some(plan) = self.sync.preview.clone() {
                if self.sync.from_backup {
                    weak_note(
                        ui,
                        "云端方案已保存到本机。下方为拉取前的本机改动，取消将保留刚拉取的版本。",
                    );
                }
                let remaining = plan.conflicts.len() - self.sync.choices.len();
                ui.horizontal_wrapped(|ui| {
                    ui.heading("合并预览");
                    if plan.incoming.is_empty() {
                        weak_note(ui, "文件中没有可迁入的记录");
                    } else if plan.conflicts.is_empty() && plan.accepted.is_empty() {
                        weak_note(ui, "本机已是最新");
                    }
                    if primary_button(
                        ui,
                        remaining == 0 && (!plan.accepted.is_empty() || !plan.conflicts.is_empty()),
                        "应用到工作副本",
                    )
                    .clicked()
                    {
                        job = Some(Job::SyncApply(plan.clone(), self.sync.choices.clone()));
                    }
                    if ui.button("取消").clicked() {
                        self.sync.reset(None);
                    }
                    if remaining > 0 {
                        warn_note(ui, &format!("还有 {remaining} 项冲突，请逐项选择"));
                    }
                });
                weak_note(
                    ui,
                    "同码同词一起更新，缺少的词加入「个人用户」。应用会清空撤销记录，保存前可重新加载放弃。",
                );
            } else {
                if let Some(request) = self.sync.cloud.show(ui) {
                    job = Some(Job::Github(request));
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.heading("文件换机");
                    if primary_button(ui, !store.project.tables.is_empty(), "导出整套方案")
                        .clicked()
                    {
                        job = Some(Job::SchemeExport);
                    }
                });
                weak_note(
                    ui,
                    "把 scheme-…json 传到新电脑，点「码表编辑 → 添加方案 → 从文件导入」。包含全部分表、顺序和个人设置。",
                );
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.heading("个人改动文件");
                    if primary_button(ui, !profile.is_empty(), "导出个人改动").clicked() {
                        job = Some(Job::PersonalExport);
                    }
                    if ui.button("预览合并…").clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("个人改动", &["json"])
                            .pick_file()
                    {
                        job = Some(Job::SyncPreview(path, false));
                    }
                });
                weak_note(
                    ui,
                    "把 personal-…json 传到另一台电脑，在同一方案里预览合并并保存。换分表或调整表内词序后请重新导出整套方案。",
                );
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.heading("电脑 → 手机 iRime");
                    if ui.button("迁入旧手机词表…").clicked()
                        && let Some(path) = rfd::FileDialog::new().pick_folder()
                    {
                        job = Some(Job::SyncPreview(path, true));
                    }
                    ui.checkbox(&mut self.sync.full, "包含基础词库");
                    if ui.button("生成手机词表").clicked() {
                        job = Some(Job::MobileExport(self.sync.full));
                    }
                });
                weak_note(
                    ui,
                    "先备份手机旧词表。将生成的 flypy_top.txt 和 flypy_user.txt 传到手机，替换同名文件后重新部署。",
                );
                weak_note(
                    ui,
                    "默认导出个人词和已调序的同码组。勾选「包含基础词库」可生成完整词表。两种输出单独保存。",
                );
                ui.separator();
                weak_note(
                    ui,
                    "同步不会更改系统输入法。需要生效时请单独预览并安装到微软五笔。",
                );
                ui.strong("本机个人改动");
            }
            self.sync.grid(ui, profile);
        };
        egui::CentralPanel::default().show(ctx, content);
        if reload {
            self.request(Action::Reload, ctx);
        }
        if let Some(job) = job {
            self.start_job(job, ctx);
        }
    }
}
