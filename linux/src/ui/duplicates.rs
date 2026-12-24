use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

use egui::{CornerRadius, Margin, RichText, Stroke};

use crate::i18n::{Lang, Tr};
use crate::platform::actions;
use crate::scanner::duplicates::{DuplicateProgress, DuplicateScanResult, run_duplicate_scan};
use crate::theme::{CasillaIcon, Palette, draw_casilla, draw_pill, draw_tarjeta_hero, heading_font, outline_button, solid_button};
use crate::ui::AppCommand;
use crate::ui::preview::{
    AsyncImageCache, PreviewAction, PreviewItem, draw_desktop_thumb, show_preview_modal,
    supports_preview,
};
use crate::utils::{FileCategory, format_bytes, format_count, format_duration, format_unix_date};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinSizePreset {
    Kb100,
    Mb1,
    Mb10,
    Mb50,
}

impl MinSizePreset {
    pub fn bytes(self) -> u64 {
        match self {
            Self::Kb100 => 100 * 1024,
            Self::Mb1 => 1024 * 1024,
            Self::Mb10 => 10 * 1024 * 1024,
            Self::Mb50 => 50 * 1024 * 1024,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Kb100 => ">= 100 KB",
            Self::Mb1 => ">= 1 MB",
            Self::Mb10 => ">= 10 MB",
            Self::Mb50 => ">= 50 MB",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlatRow {
    GroupHeader(usize),
    File(usize, usize),
}

pub struct DuplicatesState {
    pub target_path: String,
    pub min_size: MinSizePreset,
    pub stay_on_fs: bool,
    pub skip_hidden: bool,
    pub scanning: bool,
    pub cancel_flag: Option<Arc<AtomicBool>>,
    pub progress: DuplicateProgress,
    rx: Option<Receiver<DuplicateScanResult>>,
    pub result: Option<DuplicateScanResult>,
    pub preview_item: Option<PreviewItem>,
}

impl DuplicatesState {
    pub fn new(default_path: PathBuf) -> Self {
        Self {
            target_path: default_path.to_string_lossy().to_string(),
            min_size: MinSizePreset::Mb1,
            stay_on_fs: true,
            skip_hidden: true,
            scanning: false,
            cancel_flag: None,
            progress: DuplicateProgress::default(),
            rx: None,
            result: None,
            preview_item: None,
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
        let progress = DuplicateProgress::default();
        let (tx, rx) = mpsc::channel();

        self.scanning = true;
        self.cancel_flag = Some(cancel.clone());
        self.progress = progress.clone();
        self.rx = Some(rx);

        let min_bytes = self.min_size.bytes();
        let stay_on_fs = self.stay_on_fs;
        let skip_hidden = self.skip_hidden;
        let ctx_clone = ctx.clone();

        std::thread::spawn(move || {
            let res =
                run_duplicate_scan(root, min_bytes, stay_on_fs, skip_hidden, cancel, progress);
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
                "{} grupos, {} recuperables en {}",
                res.groups.len(),
                format_bytes(res.total_wasted_bytes),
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
        for g in &mut res.groups {
            g.files.retain(|f| !set.contains(&f.path));
        }
        res.groups.retain(|g| g.files.len() >= 2);
        res.total_wasted_bytes = res.groups.iter().map(|g| g.wasted_bytes()).sum();
    }

    fn apply_smart_select(&mut self, keep_newest: bool) {
        let Some(res) = &mut self.result else { return };
        for g in &mut res.groups {
            let best_idx = if keep_newest {
                g.files
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, f)| f.modified_unix)
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            } else {
                g.files
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, f)| f.modified_unix)
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            };
            for (i, f) in g.files.iter_mut().enumerate() {
                f.selected = i != best_idx;
            }
        }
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
                draw_casilla(ui, 42.0, palette.accent_bright, CasillaIcon::Duplicates);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr.tab_duplicates())
                            .font(heading_font(18.0))
                            .strong()
                            .color(palette.text),
                    );
                    ui.label(
                        RichText::new(match tr.lang {
                            Lang::Es => "Compara archivos en 3 fases (tamaño, hash parcial y BLAKE3 completo)",
                            Lang::En => "Finds identical files in 3 stages (size, partial hash, full BLAKE3)",
                        })
                        .size(12.5)
                        .color(palette.text_muted),
                    );
                });
            });
        });
        ui.add_space(6.0);

        // Config toolbar
        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let path_w = (ui.available_width() - 320.0).clamp(150.0, 420.0);
                    ui.add(egui::TextEdit::singleline(&mut self.target_path).desired_width(path_w));
                    if ui.add(outline_button(tr.browse())).clicked()
                        && let Some(folder) = actions::pick_folder()
                    {
                        self.target_path = folder.to_string_lossy().to_string();
                    }

                    egui::ComboBox::from_id_salt("dup_min_size")
                        .selected_text(format!("{}: {}", tr.min_size(), self.min_size.label()))
                        .show_ui(ui, |ui| {
                            for p in [
                                MinSizePreset::Kb100,
                                MinSizePreset::Mb1,
                                MinSizePreset::Mb10,
                                MinSizePreset::Mb50,
                            ] {
                                ui.selectable_value(&mut self.min_size, p, p.label());
                            }
                        });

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
                    } else if ui
                        .add(solid_button(
                            RichText::new(tr.scan()).strong().color(egui::Color32::WHITE),
                            palette.accent,
                        ))
                        .clicked()
                    {
                        self.start_scan(ui.ctx());
                    }

                    ui.checkbox(&mut self.stay_on_fs, tr.stay_on_fs());
                    ui.checkbox(
                        &mut self.skip_hidden,
                        match tr.lang {
                            Lang::Es => "Omitir ocultos",
                            Lang::En => "Skip hidden",
                        },
                    );
                });

                if self.scanning {
                    ui.add_space(4.0);
                    let st = self.progress.stage.load(Ordering::Relaxed);
                    let proc_n = self.progress.processed.load(Ordering::Relaxed);
                    let cand_n = self.progress.candidates.load(Ordering::Relaxed);
                    let stage_txt = match (st, tr.lang) {
                        (1, Lang::Es) => format!("Fase 1/3: Indexando tamaños ({proc_n} archivos)..."),
                        (1, Lang::En) => format!("Stage 1/3: Indexing sizes ({proc_n} files)..."),
                        (2, Lang::Es) => format!("Fase 2/3: Hash rápido parcial ({proc_n}/{cand_n})..."),
                        (2, Lang::En) => format!("Stage 2/3: Fast partial hash ({proc_n}/{cand_n})..."),
                        (_, Lang::Es) => format!("Fase 3/3: Hash completo BLAKE3 ({proc_n}/{cand_n})..."),
                        (_, Lang::En) => format!("Stage 3/3: Full BLAKE3 hash ({proc_n}/{cand_n})..."),
                    };
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(stage_txt).color(palette.accent));
                    });
                    ui.ctx().request_repaint();
                }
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
                                    "Compara archivos por tamaño + hash parcial + BLAKE3 completo sin consumir RAM extra."
                                }
                                Lang::En => {
                                    "Finds exact duplicates via Size + Partial Hash + Full BLAKE3 with minimal RAM."
                                }
                            })
                            .size(14.0)
                            .color(palette.text_muted),
                        );
                    });
                });
            return;
        }

        let (sel_count, sel_bytes, group_count, wasted) = {
            let res = self.result.as_ref().unwrap();
            let (sc, sb) = res
                .groups
                .iter()
                .flat_map(|g| g.files.iter().map(move |f| (g.file_size, f)))
                .filter(|(_, f)| f.selected)
                .fold((0usize, 0u64), |(c, b), (sz, _)| (c + 1, b + sz));
            (sc, sb, res.groups.len(), res.total_wasted_bytes)
        };

        let mut smart_action: Option<bool> = None;
        let mut deselect_all = false;

        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}: {}  |  {}: {}",
                            tr.dup_groups(),
                            format_count(group_count as u64),
                            tr.wasted_space(),
                            format_bytes(wasted)
                        ))
                        .strong()
                        .color(palette.text),
                    );
                    ui.separator();
                    if ui
                        .add(outline_button(match tr.lang {
                            Lang::Es => "Conservar más antiguo",
                            Lang::En => "Keep oldest",
                        }))
                        .clicked()
                    {
                        smart_action = Some(false);
                    }
                    if ui
                        .add(outline_button(match tr.lang {
                            Lang::Es => "Conservar más reciente",
                            Lang::En => "Keep newest",
                        }))
                        .clicked()
                    {
                        smart_action = Some(true);
                    }
                    if ui.add(outline_button(tr.select_none())).clicked() {
                        deselect_all = true;
                    }

                    let paths_fn = || -> Vec<PathBuf> {
                        self.result
                            .as_ref()
                            .unwrap()
                            .groups
                            .iter()
                            .flat_map(|g| g.files.iter())
                            .filter(|f| f.selected)
                            .map(|f| f.path.clone())
                            .collect()
                    };

                    if ui
                            .add_enabled(
                                sel_count > 0,
                                solid_button(
                                    RichText::new(format!(
                                        "{} ({}, {})",
                                        tr.move_to_trash(),
                                        sel_count,
                                        format_bytes(sel_bytes)
                                    ))
                                    .strong()
                                    .color(egui::Color32::WHITE),
                                    if sel_count > 0 {
                                        palette.warning
                                    } else {
                                        palette.surface_alt
                                    },
                                ),
                            )
                            .clicked()
                    {
                        cmds.push(AppCommand::PromptDelete {
                            paths: paths_fn(),
                            total_bytes: sel_bytes,
                            to_trash: true,
                            description: format!("{sel_count} copias duplicadas"),
                        });
                    }

                    if ui
                        .add_enabled(
                            sel_count > 0,
                            solid_button(
                                RichText::new(format!(
                                    "{} ({}, {})",
                                    tr.delete_perm(),
                                    sel_count,
                                    format_bytes(sel_bytes)
                                ))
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
                        cmds.push(AppCommand::PromptDelete {
                            paths: paths_fn(),
                            total_bytes: sel_bytes,
                            to_trash: false,
                            description: format!("{sel_count} copias duplicadas"),
                        });
                    }
                });
            });

        if let Some(keep_newest) = smart_action {
            self.apply_smart_select(keep_newest);
        }
        if deselect_all && let Some(res) = &mut self.result {
            for g in &mut res.groups {
                for f in &mut g.files {
                    f.selected = false;
                }
            }
        }

        ui.add_space(6.0);

        let res = self.result.as_mut().unwrap();
        if res.groups.is_empty() {
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(24))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(match tr.lang {
                                Lang::Es => "No se encontraron archivos duplicados con este criterio.",
                                Lang::En => "No duplicate files found with these settings.",
                            })
                            .color(palette.success)
                            .strong(),
                        );
                    });
                });
            return;
        }

        let mut flat: Vec<FlatRow> = Vec::new();
        for (gi, g) in res.groups.iter().enumerate() {
            flat.push(FlatRow::GroupHeader(gi));
            for fi in 0..g.files.len() {
                flat.push(FlatRow::File(gi, fi));
            }
        }

        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                let avail = ui.available_width().max(220.0);
                let show_date = avail >= 560.0;
                let date_w = if show_date { 110.0 } else { 0.0 };
                let open_w = 52.0;
                let path_w = (avail - 64.0 - date_w - open_w - 28.0).max(100.0);

                let mut open_preview: Option<PreviewItem> = None;
                egui::ScrollArea::vertical()
                    .id_salt("dups_scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, 26.0, flat.len(), |ui, range| {
                        for idx in range {
                            match flat[idx] {
                                FlatRow::GroupHeader(gi) => {
                                    let g = &res.groups[gi];
                                    egui::Frame::new()
                                        .fill(palette.surface_alt)
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(Margin::symmetric(8, 3))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                draw_pill(
                                                    ui,
                                                    &format!("{}x", g.files.len()),
                                                    palette.accent_soft,
                                                    palette.accent,
                                                );
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} c/u — {}: {}",
                                                        format_bytes(g.file_size),
                                                        tr.wasted_space(),
                                                        format_bytes(g.wasted_bytes())
                                                    ))
                                                    .strong()
                                                    .color(palette.text),
                                                );
                                                if avail >= 540.0 {
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "BLAKE3: {}...",
                                                                    g.hash_hex
                                                                ))
                                                                .size(11.0)
                                                                .color(palette.text_muted),
                                                            );
                                                        },
                                                    );
                                                }
                                            });
                                        });
                                }
                                FlatRow::File(gi, fi) => {
                                    let f_sz = res.groups[gi].file_size;
                                    let f = &mut res.groups[gi].files[fi];
                                    egui::Frame::new()
                                        .fill(palette.surface)
                                        .inner_margin(Margin::symmetric(10, 2))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                ui.checkbox(&mut f.selected, "");
                                                let cat_kind = FileCategory::from_path(&f.path);
                                                if draw_desktop_thumb(
                                                    ui,
                                                    cache,
                                                    palette,
                                                    &f.path,
                                                    false,
                                                    cat_kind,
                                                    18.0,
                                                )
                                                .clicked()
                                                    && supports_preview(&f.path, false)
                                                {
                                                    let name = f
                                                        .path
                                                        .file_name()
                                                        .map(|n| n.to_string_lossy().to_string())
                                                        .unwrap_or_default();
                                                    open_preview = Some(PreviewItem {
                                                        path: f.path.clone(),
                                                        name,
                                                        size: f_sz,
                                                        modified_unix: f.modified_unix,
                                                        category: cat_kind,
                                                    });
                                                }
                                                let path_str = f.path.to_string_lossy().to_string();
                                                ui.add_sized(
                                                    [path_w, 20.0],
                                                    egui::Label::new(
                                                        RichText::new(&path_str).size(12.0),
                                                    )
                                                    .truncate(),
                                                );
                                                if show_date {
                                                    ui.add_sized(
                                                        [date_w, 20.0],
                                                        egui::Label::new(
                                                            RichText::new(format_unix_date(
                                                                f.modified_unix,
                                                            ))
                                                            .size(11.0)
                                                            .color(palette.text_muted),
                                                        ),
                                                    );
                                                }
                                                if ui.small_button(tr.open()).clicked()
                                                    && let Err(e) = actions::open_location(&f.path)
                                                {
                                                    cmds.push(AppCommand::SetStatus(e));
                                                }
                                            });
                                        });
                                }
                            }
                        }
                    });
                if let Some(p) = open_preview {
                    self.preview_item = Some(p);
                }
            });

        if let Some(prev) = self.preview_item.clone() {
            let cur_sel = self.result.as_ref().and_then(|r| {
                r.groups
                    .iter()
                    .flat_map(|g| g.files.iter())
                    .find(|f| f.path == prev.path)
                    .map(|f| f.selected)
            });
            match show_preview_modal(ui.ctx(), cache, palette, tr, &prev, cur_sel) {
                PreviewAction::None => {}
                PreviewAction::ToggleSelect => {
                    if let Some(res) = &mut self.result {
                        for g in &mut res.groups {
                            if let Some(f) = g.files.iter_mut().find(|f| f.path == prev.path) {
                                f.selected = !f.selected;
                                break;
                            }
                        }
                    }
                }
                PreviewAction::Close => self.preview_item = None,
            }
        }
    }
}
