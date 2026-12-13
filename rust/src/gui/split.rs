use super::*;
use std::sync::Arc;
use wubilex_rust::phrase::Split;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    Main,
    Phrases,
    Conflicts,
    Excluded,
}

pub(super) struct Dialog {
    data: Arc<Split>,
    selected: Option<usize>,
    view: View,
    code: String,
    rows: Vec<usize>,
    name: String,
    skip: bool,
}
impl Dialog {
    pub(super) fn new(data: Arc<Split>, selected: Option<usize>) -> Self {
        let view = if !data.report.collisions.is_empty() {
            View::Conflicts
        } else if !data.phrases.is_empty() {
            View::Phrases
        } else {
            View::Main
        };
        let mut state = Self {
            data,
            selected,
            view,
            code: String::new(),
            rows: vec![],
            name: "微软五笔分库".into(),
            skip: false,
        };
        state.filter();
        state
    }
    pub(super) fn keep_name(&mut self, other: Self) {
        self.name = other.name;
    }
    fn filter(&mut self) {
        self.rows.clear();
        let prefix = self.code.trim();
        let data = &self.data;
        match self.view {
            View::Main | View::Excluded => {
                let entries = if self.view == View::Main {
                    &data.main
                } else {
                    &data.excluded
                };
                self.rows.extend(
                    entries
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| r.code.starts_with(prefix))
                        .map(|(i, _)| i),
                );
            }
            View::Phrases | View::Conflicts => {
                self.rows.extend(
                    data.phrases
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| {
                            r.code.starts_with(prefix)
                                && (self.view != View::Conflicts
                                    || data.report.collisions.contains(&r.code))
                        })
                        .map(|(i, _)| i),
                );
            }
        }
    }
    fn table(&self, ui: &mut egui::Ui) {
        let col = match self.view {
            View::Main => "主库权重",
            View::Excluded => "排除原因",
            _ => "短语名次",
        };
        TableBuilder::new(ui)
            .id_salt(("split", self.view as u8, &self.code))
            .striped(true)
            .column(Column::exact(115.))
            .column(Column::exact(128.))
            .column(Column::exact(110.))
            .column(Column::remainder().clip(true))
            .max_scroll_height(228.)
            .auto_shrink([false, false])
            .header(24., |mut header| {
                for label in ["编码", col, "来源", "候选内容"] {
                    header.col(|ui| {
                        ui.strong(label);
                    });
                }
            })
            .body(|body| {
                body.rows(24., self.rows.len(), |mut row| {
                    let i = self.rows[row.index()];
                    let (code, word, detail) = match self.view {
                        View::Main => {
                            let e = &self.data.main[i];
                            (&e.code, &e.word, e.weight.unwrap_or_default().to_string())
                        }
                        View::Excluded => {
                            let e = &self.data.excluded[i];
                            let reason = if wubilex_rust::direct::is_macro(&e.word) {
                                "小鹤宏"
                            } else if e.code.len() > 4 {
                                "长码"
                            } else {
                                "特殊编码"
                            };
                            (&e.code, &e.word, reason.to_owned())
                        }
                        _ => {
                            let p = &self.data.phrases[i];
                            (&p.code, &p.word, format!("第 {} 位", p.position))
                        }
                    };
                    row.col(|ui| {
                        ui.add(egui::Label::new(RichText::new(code).monospace()).truncate())
                            .on_hover_text(code);
                    });
                    row.col(|ui| {
                        ui.label(detail);
                    });
                    row.col(|ui| {
                        let old = matches!(self.view, View::Phrases | View::Conflicts)
                            && !self.data.is_project_phrase(&self.data.phrases[i]);
                        ui.label(if old { "旧短语" } else { "当前项目" });
                    });
                    row.col(|ui| {
                        ui.add(egui::Label::new(word.replace(['\r', '\n'], " ")).truncate())
                            .on_hover_text(word);
                    });
                })
            });
    }
}
impl App {
    pub(super) fn split_dialog(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.split else {
            return;
        };
        let mut job = None;
        let mut close = false;
        egui::Modal::new(egui::Id::new("split_preview")).show(ctx, |ui| {
            ui.set_width(800.);
            ui.horizontal(|ui| {
                ui.heading("微软五笔分库预览");
                let scope = d
                    .selected
                    .and_then(|i| self.store.as_ref()?.project.tables.get(i))
                    .map_or("全部码表", |t| t.alias.as_str());
                ui.add(egui::Label::new(scope).truncate());
            });
            weak_note(ui, "含 z 的编码和部分四连键编码进入短语库。仅导出到工作目录，系统文件保持原样。");
            ui.horizontal(|ui| {
                if ui
                    .button("合并旧短语…")
                    .on_hover_text("选择旧版 mschxudp 短语库或 UTF-8 短语文本，仅本次导出使用")
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new().add_filter("微软短语或短语文本", &["lex", "txt"]).pick_file()
                {
                    job = Some(Job::Split(d.selected, Some(path)));
                }
                if let Some(source) = &d.data.source {
                    if ui.button("移除旧短语").clicked() {
                        job = Some(Job::Split(d.selected, None));
                    }
                    ui.add(egui::Label::new(source.file_name().unwrap_or_default().to_string_lossy()).truncate())
                        .on_hover_text(source.display().to_string());
                } else {
                    weak_note(ui, "当前只使用项目候选");
                }
            });
            let r = &d.data.report;
            if d.data.source.is_some() {
                ui.label(format!(
                    "同码时项目在先，旧短语按原名次接续。跳过重复 {} 条、旧库已删除 {} 条、项目标删 {} 条。",
                    r.duplicate_existing, r.existing_deleted, r.suppressed
                ));
            }
            let old = d.view;
            ui.horizontal(|ui| {
                for (v, label, count) in [
                    (View::Main, "主词库", r.main),
                    (View::Phrases, "短语", r.phrases),
                    (View::Conflicts, "同码组", r.collisions.len()),
                    (View::Excluded, "排除", r.incompatible),
                ] {
                    ui.selectable_value(&mut d.view, v, format!("{label}  {count}"));
                }
            });
            ui.horizontal(|ui| {
                ui.label("编码前缀");
                if ui.add(egui::TextEdit::singleline(&mut d.code).desired_width(130.)).changed() || old != d.view {
                    d.filter();
                }
                weak_note(ui, &format!("匹配 {} 条，筛选仅影响预览", d.rows.len()));
            });
            d.table(ui);
            ui.horizontal(|ui| {
                ui.label("导出到  exports /");
                ui.text_edit_singleline(&mut d.name);
                weak_note(ui, "同名文件先备份再替换");
            });
            if d.data.report.incompatible > 0 {
                ui.checkbox(&mut d.skip, "确认排除小鹤宏、长码和特殊编码，另存完整报告");
            }
            if !self.error.is_empty() {
                warn_note(ui, &self.error);
            }
            ui.horizontal(|ui| {
                let ready = !d.name.trim().is_empty() && (d.skip || d.data.excluded.is_empty());
                if primary_button(ui, ready, "导出主词库和短语").clicked() {
                    job = Some(Job::WriteSplit(d.data.clone(), d.name.clone(), d.skip));
                }
                if ui.button("关闭").clicked() {
                    close = true;
                }
            });
        });
        if close {
            self.split = None;
        }
        if let Some(j) = job {
            self.start_job(j, ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wubilex_rust::model::{Entry, Table};
    #[test]
    fn render_filter_and_export_preview_snapshot() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::load(tmp.path().into(), PathBuf::new(), None);
        app.store.as_mut().unwrap().project.tables.push(Table {
            format: "flypy".into(),
            entries: vec![
                Entry::new("ab", "甲"),
                Entry::new("az", "乙"),
                Entry::new("zz", "丙"),
                Entry::new("lllll", "长码"),
            ],
            ..Default::default()
        });
        let ctx = egui::Context::default();
        let finish = |a: &mut App| {
            let end = Instant::now() + Duration::from_secs(5);
            while a.worker.is_some() && Instant::now() < end {
                a.poll_job(&ctx);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(a.worker.is_none());
            assert!(a.error.is_empty(), "{}", a.error);
        };
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080., 680.));
        let frame = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    app.toolbar(ctx);
                    if app.worker.is_none() {
                        app.split_dialog(ctx);
                    }
                },
            )
        };
        let locate = |app: &mut App, label: &str| {
            frame(app, vec![]);
            frame(app, vec![]);
            let output = frame(app, vec![]);
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.rect.center().to_vec2())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("缺少 {label}"))
        };
        let click = |app: &mut App, label: &str| {
            let pos = locate(app, label);
            assert!(screen.contains(pos), "控件超出窗口 {label}");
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
        click(&mut app, "工具");
        click(&mut app, "分开导出主词库与短语…");
        finish(&mut app);
        for label in [
            "微软五笔分库预览",
            "乙",
            "丙",
            "第 1 位",
            "导出主词库和短语",
        ] {
            assert!(screen.contains(locate(&mut app, label)));
        }
        click(&mut app, "导出主词库和短语");
        assert!(app.worker.is_none(), "未确认排除时不得开始导出");
        click(&mut app, "确认排除小鹤宏、长码和特殊编码，另存完整报告");
        let d = app.split.as_mut().unwrap();
        d.code = "z".into();
        d.filter();
        assert_eq!(d.rows.len(), 1);
        d.name = "preview".into();
        click(&mut app, "导出主词库和短语");
        assert!(app.worker.is_some());
        finish(&mut app);
        assert!(app.split.is_none());
        let output = fs::read(tmp.path().join("exports/preview/phrases.lex")).unwrap();
        assert_eq!(wubilex_rust::phrase::read(&output).unwrap().rows.len(), 2);
    }
}
