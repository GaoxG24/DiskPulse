use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};

use egui::{CornerRadius, Margin, RichText, Stroke};

use crate::i18n::{Lang, Tr};
use crate::platform::actions;
use crate::scanner::empty::{EmptyScanResult, run_empty_scan};
use crate::theme::{CasillaIcon, Palette, draw_casilla, draw_tarjeta_hero, heading_font, outline_button, solid_button};
use crate::ui::AppCommand;
use crate::utils::{format_count, format_duration};

pub struct EmptyFoldersState {
    pub target_path: String,
    pub skip_hidden: bool,
    pub scanning: bool,
    pub cancel_flag: Option<Arc<AtomicBool>>,
    pub scanned_dirs: Arc<AtomicU64>,
    rx: Option<Receiver<EmptyScanResult>>,
    pub result: Option<EmptyScanResult>,
}

impl EmptyFoldersState {
    pub fn new(default_path: PathBuf) -> Self {
        Self {
            target_path: default_path.to_string_lossy().to_string(),
            skip_hidden: true,
            scanning: false,
            cancel_flag: None,
            scanned_dirs: Arc::new(AtomicU64::new(0)),
            rx: None,
            result: None,
        }
    }

    pub fn start_scan(&mut self, ctx: &egui::Context) {
        if self.scanning
            && let Some(c) = &self.cancel_flag
        {
            c.store(true, Ordering::Relaxed);
        }
        let root = PathBuf::from(self.target_path.trim());
        let cancel = Arc::new(AtomicBool::new(false));
        let scanned_dirs = Arc::new(AtomicU64::new(0));
        let (tx, rx) = mpsc::channel();

        self.scanning = true;
        self.cancel_flag = Some(cancel.clone());
        self.scanned_dirs = scanned_dirs.clone();
        self.rx = Some(rx);

        let skip_hidden = self.skip_hidden;
        let ctx_clone = ctx.clone();
        std::thread::spawn(move || {
            let res = run_empty_scan(root, skip_hidden, cancel, scanned_dirs);
            let _ = tx.send(res);
            ctx_clone.request_repaint();
        });
    }

    pub fn stop_scan(&self) {
        if let Some(c) = &self.cancel_flag {
            c.store(true, Ordering::Relaxed);
        }
    }

    pub fn poll(&mut self) -> Option<String> {
        if let Some(rx) = &self.rx
            && let Ok(res) = rx.try_recv()
        {
            let msg = format!(
                "{} carpetas vacías en {}",
                format_count(res.folders.len() as u64),
                format_duration(res.elapsed)
            );
            self.scanning = false;
            self.rx = None;
            self.cancel_flag = None;
            self.result = Some(res);
            return Some(msg);
        }
        None
    }

    pub fn remove_deleted_paths(&mut self, deleted: &[PathBuf]) {
        let Some(res) = &mut self.result else { return };
        let set: std::collections::HashSet<&PathBuf> = deleted.iter().collect();
        res.folders.retain(|f| !set.contains(&f.path));
    }

    pub fn show(&mut self, ui: &mut egui::Ui, tr: &Tr, palette: Palette, cmds: &mut Vec<AppCommand>) {
        draw_tarjeta_hero(ui, palette, 14, |ui| {
            ui.horizontal(|ui| {
                draw_casilla(ui, 42.0, palette.warning, CasillaIcon::Trash);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr.tab_empty())
                            .font(heading_font(18.0))
                            .strong()
                            .color(palette.text),
                    );
                    ui.label(
                        RichText::new(match tr.lang {
                            Lang::Es => "Detecta y limpia directorios completamente vacíos de forma segura",
                            Lang::En => "Safely find and remove completely empty directories",
                        })
                        .size(12.5)
                        .color(palette.text_muted),
                    );
                });
            });
        });
        ui.add_space(6.0);

        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let path_w = (ui.available_width() - 280.0).clamp(150.0, 460.0);
                    ui.add(egui::TextEdit::singleline(&mut self.target_path).desired_width(path_w));
                    if ui.add(outline_button(tr.browse())).clicked()
                        && let Some(folder) = actions::pick_folder()
                    {
                        self.target_path = folder.to_string_lossy().to_string();
                    }

                    if self.scanning {
                        if ui
                            .add(solid_button(
                                RichText::new(tr.stop()).strong().color(egui::Color32::WHITE),
                                palette.danger,
                            ))
                            .clicked()
                        {
                            self.stop_scan();
                        }
                        ui.spinner();
                        ui.label(
                            RichText::new(format!(
                                "{} ({} dirs)",
                                tr.scanning(),
                                format_count(self.scanned_dirs.load(Ordering::Relaxed))
                            ))
                            .color(palette.accent),
                        );
                        ui.ctx().request_repaint();
                    } else if ui
                        .add(solid_button(
                            RichText::new(tr.scan()).strong().color(egui::Color32::WHITE),
                            palette.accent,
                        ))
                        .clicked()
                    {
                        self.start_scan(ui.ctx());
                    }

                    ui.checkbox(
                        &mut self.skip_hidden,
                        match tr.lang {
                            Lang::Es => "Omitir ocultas",
                            Lang::En => "Skip hidden",
                        },
                    );
                });
            });

        ui.add_space(6.0);

        let Some(res) = &mut self.result else {
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(24))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(match tr.lang {
                                Lang::Es => {
                                    "Encuentra y limpia carpetas completamente vacías en cualquier directorio."
                                }
                                Lang::En => "Find and remove empty directories cleanly.",
                            })
                            .size(14.0)
                            .color(palette.text_muted),
                        );
                    });
                });
            return;
        };

        let sel_count = res.folders.iter().filter(|f| f.selected).count();

        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            tr.tab_empty(),
                            format_count(res.folders.len() as u64)
                        ))
                        .strong(),
                    );
                    if ui.add(outline_button(tr.select_all())).clicked() {
                        for f in &mut res.folders {
                            f.selected = true;
                        }
                    }
                    if ui.add(outline_button(tr.select_none())).clicked() {
                        for f in &mut res.folders {
                            f.selected = false;
                        }
                    }
                    if ui
                        .add_enabled(
                            sel_count > 0,
                            solid_button(
                                RichText::new(format!("{} ({sel_count})", tr.delete_perm()))
                                    .strong()
                                    .color(egui::Color32::WHITE),
                                if sel_count > 0 {
                                    palette.danger
                                } else {
                                    palette.surface_alt
                                },
                            ),
                        )
                        .clicked()
                    {
                        let paths: Vec<PathBuf> = res
                            .folders
                            .iter()
                            .filter(|f| f.selected)
                            .map(|f| f.path.clone())
                            .collect();
                        cmds.push(AppCommand::PromptDelete {
                            paths,
                            total_bytes: 0,
                            to_trash: false,
                            description: format!("{sel_count} carpetas vacías"),
                        });
                    }
                });
            });

        ui.add_space(6.0);

        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                if res.folders.is_empty() {
                    ui.label(
                        RichText::new(match tr.lang {
                            Lang::Es => "No hay carpetas vacías.",
                            Lang::En => "No empty folders found.",
                        })
                        .color(palette.success)
                        .strong(),
                    );
                    return;
                }

                let avail = ui.available_width().max(220.0);
                let open_w = 52.0;
                let path_w = (avail - 32.0 - open_w - 22.0).max(110.0);

                let len = res.folders.len();
                egui::ScrollArea::vertical()
                    .id_salt("empty_scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, 26.0, len, |ui, range| {
                        for idx in range {
                            let item = &mut res.folders[idx];
                            let bg = if idx % 2 == 1 {
                                palette.surface_alt
                            } else {
                                palette.surface
                            };
                            egui::Frame::new()
                                .fill(bg)
                                .inner_margin(Margin::symmetric(2, 2))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.checkbox(&mut item.selected, "");
                                        let p_str = item.path.to_string_lossy().to_string();
                                        ui.add_sized(
                                            [path_w, 20.0],
                                            egui::Label::new(RichText::new(&p_str).size(12.0))
                                                .truncate(),
                                        );
                                        if ui.small_button(tr.open()).clicked()
                                            && let Err(e) = actions::open_location(&item.path)
                                        {
                                            cmds.push(AppCommand::SetStatus(e));
                                        }
                                    });
                                });
                        }
                    });
            });
    }
}
