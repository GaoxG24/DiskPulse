use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

use egui::{CornerRadius, Margin, RichText, Stroke};

use crate::i18n::{Lang, Tr};
use crate::platform::actions;
use crate::scanner::cleaner::{JunkProgress, JunkScanResult, SafetyLevel, run_junk_scan};
use crate::theme::{CasillaIcon, Palette, draw_casilla, draw_pill, draw_tarjeta_hero, heading_font, solid_button};
use crate::ui::AppCommand;
use crate::ui::preview::{
    AsyncImageCache, PreviewAction, PreviewItem, draw_desktop_thumb, show_preview_modal,
    supports_preview,
};
use crate::utils::{FileCategory, format_bytes, format_count, format_duration, format_unix_date};

pub struct CleanerState {
    pub scanning: bool,
    pub cancel_flag: Option<Arc<AtomicBool>>,
    pub progress: JunkProgress,
    rx: Option<Receiver<JunkScanResult>>,
    pub result: Option<JunkScanResult>,
    pub active_category: usize,
    pub preview_item: Option<PreviewItem>,
}

impl Default for CleanerState {
    fn default() -> Self {
        Self {
            scanning: false,
            cancel_flag: None,
            progress: JunkProgress::default(),
            rx: None,
            result: None,
            active_category: 0,
            preview_item: None,
        }
    }
}

impl CleanerState {
    pub fn start_scan(&mut self, ctx: &egui::Context) {
        if self.scanning
            && let Some(c) = &self.cancel_flag
        {
            c.store(true, Ordering::Relaxed);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = JunkProgress::default();
        let (tx, rx) = mpsc::channel();

        self.scanning = true;
        self.cancel_flag = Some(cancel.clone());
        self.progress = progress.clone();
        self.rx = Some(rx);

        let ctx_clone = ctx.clone();
        std::thread::spawn(move || {
            let res = run_junk_scan(cancel, progress);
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
                "{} ({}) en {}",
                format_bytes(res.total_bytes),
                format_count(res.total_items as u64),
                format_duration(res.elapsed)
            );
            self.scanning = false;
            self.rx = None;
            self.cancel_flag = None;
            self.active_category = 0;
            self.result = Some(res);
            return Some(msg);
        }
        None
    }

    pub fn remove_deleted_paths(&mut self, deleted: &[PathBuf]) {
        let Some(res) = &mut self.result else { return };
        let set: std::collections::HashSet<&PathBuf> = deleted.iter().collect();
        let mut total_bytes = 0u64;
        let mut total_items = 0usize;
        for cat in &mut res.categories {
            cat.items.retain(|it| !set.contains(&it.path));
            cat.total_size = cat.items.iter().map(|i| i.size).sum();
            total_bytes = total_bytes.saturating_add(cat.total_size);
            total_items += cat.items.len();
        }
        res.total_bytes = total_bytes;
        res.total_items = total_items;
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        cache: &mut AsyncImageCache,
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        draw_tarjeta_hero(ui, palette, 14, |ui| {
            ui.horizontal(|ui| {
                draw_casilla(ui, 42.0, palette.success, CasillaIcon::Clean);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr.tab_cleaner())
                            .font(heading_font(18.0))
                            .strong()
                            .color(palette.text),
                    );
                    ui.label(
                        RichText::new(match tr.lang {
                            Lang::Es => "Temporales, cachés de navegadores, miniaturas y registros seguros",
                            Lang::En => "Temp files, browser caches, thumbnails and safe system logs",
                        })
                        .size(12.5)
                        .color(palette.text_muted),
                    );
                });
            });
        });
        ui.add_space(6.0);

        // Top toolbar (strictly wrapped so it never clips)
        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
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
                                "{}  {} items | {}",
                                tr.scanning(),
                                format_count(self.progress.scanned_items.load(Ordering::Relaxed)),
                                format_bytes(self.progress.scanned_bytes.load(Ordering::Relaxed))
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

                    if let Some(res) = &self.result {
                        let (sel_count, sel_bytes): (usize, u64) = res
                            .categories
                            .iter()
                            .flat_map(|c| c.items.iter())
                            .filter(|i| i.selected)
                            .fold((0, 0), |(cnt, b), i| (cnt + 1, b + i.size));

                        ui.separator();
                        ui.label(
                            RichText::new(format!(
                                "{}: {} ({} items)",
                                match tr.lang {
                                    Lang::Es => "Seleccionado",
                                    Lang::En => "Selected",
                                },
                                format_bytes(sel_bytes),
                                format_count(sel_count as u64)
                            ))
                            .strong()
                            .color(palette.success),
                        );

                        if ui
                            .add_enabled(
                                sel_count > 0,
                                solid_button(
                                    RichText::new(tr.clean_selected())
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
                                .categories
                                .iter()
                                .flat_map(|c| c.items.iter())
                                .filter(|i| i.selected)
                                .map(|i| i.path.clone())
                                .collect();
                            cmds.push(AppCommand::PromptDelete {
                                paths,
                                total_bytes: sel_bytes,
                                to_trash: false,
                                description: format!("{sel_count} temporales / cachés"),
                            });
                        }
                    }
                });
            });

        ui.add_space(6.0);

        if self.result.is_none() {
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(24))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(match tr.lang {
                                Lang::Es => {
                                    "Pulsa «Analizar» para detectar temporales, cachés de navegadores, logs y basura segura."
                                }
                                Lang::En => {
                                    "Click «Scan» to detect temp files, browser caches, logs, and safe-to-remove junk."
                                }
                            })
                            .size(14.0)
                            .color(palette.text_muted),
                        );
                    });
                });
            return;
        }

        let avail_w = ui.available_width().max(240.0);
        let narrow = avail_w < 720.0;
        if narrow {
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.set_max_height(210.0);
                    self.show_categories_pane(ui, tr, palette);
                });
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    self.show_items_pane(ui, cache, tr, palette, cmds);
                });
        } else {
            let total_h = ui.available_height().max(260.0);
            let left_w = (avail_w * 0.34).clamp(240.0, 360.0);
            let right_w = (avail_w - left_w - 38.0).max(240.0);
            ui.horizontal_top(|ui| {
                egui::Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(left_w);
                            ui.set_height(total_h);
                            self.show_categories_pane(ui, tr, palette);
                        });
                    });

                egui::Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(right_w);
                            ui.set_height(total_h);
                            self.show_items_pane(ui, cache, tr, palette, cmds);
                        });
                    });
            });
        }

        if let Some(prev) = self.preview_item.clone() {
            let cur_sel = self
                .result
                .as_ref()
                .and_then(|r| r.categories.get(self.active_category))
                .and_then(|c| c.items.iter().find(|it| it.path == prev.path))
                .map(|it| it.selected);
            match show_preview_modal(ui.ctx(), cache, palette, tr, &prev, cur_sel) {
                PreviewAction::None => {}
                PreviewAction::ToggleSelect => {
                    if let Some(res) = &mut self.result
                        && let Some(cat) = res.categories.get_mut(self.active_category)
                        && let Some(it) = cat.items.iter_mut().find(|i| i.path == prev.path)
                    {
                        it.selected = !it.selected;
                    }
                }
                PreviewAction::Close => self.preview_item = None,
            }
        }
    }

    fn show_categories_pane(&mut self, ui: &mut egui::Ui, tr: &Tr, palette: Palette) {
        ui.label(
            RichText::new(tr.junk_categories())
                .strong()
                .color(palette.text),
        );
        ui.separator();

        let Some(res) = &mut self.result else { return };

        egui::ScrollArea::vertical()
            .id_salt("cleaner_cats_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let card_w = (ui.available_width() - 18.0).max(160.0);
                for (idx, cat) in res.categories.iter_mut().enumerate() {
                    let is_active = self.active_category == idx;
                    let bg = if is_active {
                        palette.row_selected
                    } else {
                        palette.surface_alt
                    };
                    egui::Frame::new()
                        .fill(bg)
                        .stroke(Stroke::new(
                            1.0,
                            if is_active {
                                palette.accent
                            } else {
                                palette.border
                            },
                        ))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(card_w);
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut cat.checked, "").changed() {
                                        for item in &mut cat.items {
                                            item.selected = cat.checked;
                                        }
                                        self.active_category = idx;
                                    }
                                    let title = match tr.lang {
                                        Lang::Es => cat.title_es,
                                        Lang::En => cat.title_en,
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new(title).strong())
                                                .frame(false)
                                                .truncate(),
                                        )
                                        .clicked()
                                    {
                                        self.active_category = idx;
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    let (badge_txt, badge_fg) = match cat.safety {
                                        SafetyLevel::Safe => (tr.safety_safe(), palette.success),
                                        SafetyLevel::Recache => {
                                            (tr.safety_recache(), palette.warning)
                                        }
                                        SafetyLevel::Review => (tr.safety_review(), palette.danger),
                                    };
                                    draw_pill(ui, badge_txt, palette.surface, badge_fg);
                                    ui.label(
                                        RichText::new(format!(
                                            "{} ({} items)",
                                            format_bytes(cat.total_size),
                                            cat.items.len()
                                        ))
                                        .size(12.0)
                                        .strong()
                                        .color(palette.text),
                                    );
                                });
                                let desc = match tr.lang {
                                    Lang::Es => cat.desc_es,
                                    Lang::En => cat.desc_en,
                                };
                                ui.label(RichText::new(desc).size(11.0).color(palette.text_muted));
                            });
                        });
                    ui.add_space(4.0);
                }
            });
    }

    fn show_items_pane(
        &mut self,
        ui: &mut egui::Ui,
        cache: &mut AsyncImageCache,
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        let Some(res) = &mut self.result else { return };
        let Some(cat) = res.categories.get_mut(self.active_category) else {
            return;
        };

        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(tr.junk_detected())
                    .strong()
                    .color(palette.text),
            );
            if ui.small_button(tr.select_all()).clicked() {
                cat.checked = true;
                for it in &mut cat.items {
                    it.selected = true;
                }
            }
            if ui.small_button(tr.select_none()).clicked() {
                cat.checked = false;
                for it in &mut cat.items {
                    it.selected = false;
                }
            }
        });
        ui.separator();

        if cat.items.is_empty() {
            ui.label(
                RichText::new(match tr.lang {
                    Lang::Es => "No se encontraron archivos en esta categoría.",
                    Lang::En => "No files detected in this category.",
                })
                .color(palette.text_muted),
            );
            return;
        }

        let avail = ui.available_width().max(220.0);
        let show_date = avail >= 520.0;
        let date_w = if show_date { 110.0 } else { 0.0 };
        let open_w = 52.0;
        let path_w = (avail - 48.0 - 78.0 - date_w - open_w - 28.0).max(90.0);

        let mut open_preview: Option<PreviewItem> = None;
        let count = cat.items.len();
        egui::ScrollArea::vertical()
            .id_salt("cleaner_items_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, 26.0, count, |ui, range| {
                for idx in range {
                    let item = &mut cat.items[idx];
                    let row_bg = if idx % 2 == 1 {
                        palette.surface_alt
                    } else {
                        palette.surface
                    };
                    egui::Frame::new()
                        .fill(row_bg)
                        .inner_margin(Margin::symmetric(2, 2))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut item.selected, "");
                                let cat_kind = FileCategory::from_path(&item.path);
                                if draw_desktop_thumb(
                                    ui,
                                    cache,
                                    palette,
                                    &item.path,
                                    item.is_dir,
                                    cat_kind,
                                    18.0,
                                )
                                .clicked()
                                    && supports_preview(&item.path, item.is_dir)
                                {
                                    let name = item
                                        .path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_default();
                                    open_preview = Some(PreviewItem {
                                        path: item.path.clone(),
                                        name,
                                        size: item.size,
                                        modified_unix: item.modified_unix,
                                        category: cat_kind,
                                    });
                                }
                                ui.add_sized(
                                    [78.0, 20.0],
                                    egui::Label::new(
                                        RichText::new(format_bytes(item.size))
                                            .strong()
                                            .color(palette.accent),
                                    ),
                                );
                                let path_str = item.path.to_string_lossy().to_string();
                                ui.add_sized(
                                    [path_w, 20.0],
                                    egui::Label::new(RichText::new(&path_str).size(12.0)).truncate(),
                                );
                                if show_date {
                                    ui.add_sized(
                                        [date_w, 20.0],
                                        egui::Label::new(
                                            RichText::new(format_unix_date(item.modified_unix))
                                                .size(11.0)
                                                .color(palette.text_muted),
                                        ),
                                    );
                                }
                                if ui.small_button(tr.open()).clicked()
                                    && let Err(e) = actions::open_location(&item.path)
                                {
                                    cmds.push(AppCommand::SetStatus(e));
                                }
                            });
                        });
                }
            });
        if let Some(p) = open_preview {
            self.preview_item = Some(p);
        }
    }
}
