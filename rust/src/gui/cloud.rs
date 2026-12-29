use super::*;
use wubilex_rust::github::{Request, Review, Status};
#[derive(Default)]
pub(super) struct Cloud {
    pub repo: String,
    pub bound: bool,
    pub review: Option<Box<Review>>,
    confirm: Option<Confirm>,
    details: bool,
}
#[derive(Clone, Copy)]
enum Confirm {
    Upload,
    Pull,
    Merge,
    Unbind,
}
impl Cloud {
    pub fn invalidate(&mut self) {
        self.review = None;
        self.confirm = None;
        self.details = false;
    }
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Request> {
        let mut request = None;
        ui.horizontal_wrapped(|ui| {
            ui.heading("GitHub 私有同步");
            if self.bound {
                ui.strong(&self.repo);
                weak_note(ui, "main");
            } else {
                ui.add(
                    egui::TextEdit::singleline(&mut self.repo)
                        .hint_text("用户名/私有仓库名")
                        .desired_width(220.),
                );
            }
            if primary_button(
                ui,
                !self.repo.trim().is_empty(),
                if self.bound {
                    "比较更新"
                } else {
                    "绑定并比较"
                },
            )
            .clicked()
            {
                self.confirm = None;
                request = Some(Request::Compare(self.repo.clone()));
            }
            if self.bound && self.review.is_none() {
                ui.add_enabled(false, egui::Button::new("拉取整套…"));
                ui.add_enabled(false, egui::Button::new("上传本机…"));
            }
            if self.bound && ui.small_button("解除绑定…").clicked() {
                self.confirm = Some(Confirm::Unbind);
            }
            weak_note(ui, "仅手动上传");
        });
        if let Some(v) = &self.review {
            ui.horizontal_wrapped(|ui| {
                let label = match v.status {
                    Status::Same => "本机与云端一致",
                    Status::Local => "本机有更新",
                    Status::Cloud => "云端有更新",
                    Status::Both => "两端内容不同，已阻止上传",
                    Status::Historical => "正在查看历史版本",
                };
                ui.colored_label(ACCENT, format!("{} · {}", label, &v.selected[..8]));
                if ui.button("查看差异").clicked() {
                    self.details = true;
                }
                match v.status {
                    Status::Local => {
                        if primary_button(ui, true, "上传本机…").clicked() {
                            self.confirm = Some(Confirm::Upload);
                        }
                    }
                    Status::Cloud | Status::Both | Status::Historical => {
                        if primary_button(
                            ui,
                            true,
                            if v.status == Status::Historical {
                                "恢复此版本…"
                            } else {
                                "拉取整套…"
                            },
                        )
                        .clicked()
                        {
                            self.confirm = Some(Confirm::Pull);
                        }
                        if v.status == Status::Both && ui.button("拉取并预览本机改动…").clicked()
                        {
                            self.confirm = Some(Confirm::Merge);
                        }
                    }
                    Status::Same => {
                        ui.add_enabled(false, egui::Button::new("拉取整套…"));
                        ui.add_enabled(false, egui::Button::new("上传本机…"));
                    }
                }
                if !v.history.is_empty() {
                    ui.menu_button("历史版本", |ui| {
                        for (sha, date) in &v.history {
                            if ui.button(format!("{}   {}", date, &sha[..8])).clicked() {
                                request = Some(Request::History(v.clone(), sha.clone()));
                                self.confirm = None;
                                ui.close();
                            }
                        }
                    });
                }
            });
            if self.details {
                egui::Window::new("整套方案对比 · 云端 → 本机")
                    .open(&mut self.details)
                    .default_width(560.)
                    .show(ui.ctx(), |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(330.)
                            .show(ui, |ui| {
                                ui.label(&v.details);
                            });
                    });
            }
        } else if self.bound {
            weak_note(
                ui,
                "点击「比较更新」检查云端版本，再选择拉取、上传或恢复历史。",
            );
        } else {
            weak_note(
                ui,
                "需要 Git 和已登录的 GitHub CLI。绑定只比较，不会上传或覆盖方案。",
            );
        }
        if let Some(confirm) = self.confirm {
            let (desc, action) = match confirm {
                Confirm::Upload => (
                    "将整套方案（包含直通原文）、个人改动和两份完整 iRime 词表提交到上方私有仓库的 main 分支。",
                    "确认上传",
                ),
                Confirm::Pull => (
                    "先备份当前方案，再用所选版本替换本机全部分表和个人改动。不会修改云端或微软五笔。",
                    "备份并恢复",
                ),
                Confirm::Merge => (
                    "备份后切换为云端方案，再逐项预览原本机的个人改动。表内顺序和分表结构以云端为准。",
                    "备份并拉取",
                ),
                Confirm::Unbind => ("解除当前方案的绑定，保留两端文件和备份。", "确认解除"),
            };
            warn_note(ui, desc);
            ui.horizontal(|ui| {
                if ui.button("取消").clicked() {
                    self.confirm = None;
                }
                if primary_button(ui, true, action).clicked() {
                    self.confirm = None;
                    request = match confirm {
                        Confirm::Unbind => Some(Request::Unbind),
                        Confirm::Upload => self.review.clone().map(Request::Upload),
                        _ => self
                            .review
                            .clone()
                            .map(|v| Request::Pull(v, matches!(confirm, Confirm::Merge))),
                    };
                }
            });
        }
        request
    }
}
