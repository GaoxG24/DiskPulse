use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver};

use egui::RichText;

use crate::core::format_bytes;
use crate::core::rutas::Rutas;
use crate::core::scanner::{CleanScanOutcome, scan_clean_and_duplicates};
use crate::core::trash::TrashStore;
use crate::i18n::Tr;
use crate::models::{Arch, CleanCat, CleanGroup, CleanSafety, DuplicateGroup, PermissionsState};
use crate::platform::android_bridge;
use crate::theme::{
    CasillaIcon, Palette, draw_archivador, draw_badge, draw_card_box, draw_casilla,
    draw_tarjeta_hero, heading_font, outline_pill_btn, pill_btn,
};
use crate::ui::preview::{AsyncImageCache, PreviewAction, draw_item_thumb, show_preview_modal};
use crate::ui::{Route, UiNav};

pub struct CleanerState {
    pub scanning: bool,
    pub scanned: bool,
    pub groups: Vec<CleanGroup>,
    pub selected: HashSet<PathBuf>,
    pub expanded: HashSet<usize>,
    pub outcome: Option<CleanScanOutcome>,
    pub preview_item: Option<Arch>,
    cancel: Arc<AtomicBool>,
    phase_code: Arc<AtomicU8>,
    rx: Option<Receiver<CleanScanOutcome>>,
}

impl Default for CleanerState {
    fn default() -> Self {
        Self {
            scanning: false,
            scanned: false,
            groups: Vec::new(),
            selected: HashSet::new(),
            expanded: HashSet::new(),
            outcome: None,
            preview_item: None,
            cancel: Arc::new(AtomicBool::new(false)),
            phase_code: Arc::new(AtomicU8::new(0)),
            rx: None,
        }
    }
}

impl CleanerState {
    pub fn has_modal_open(&self) -> bool {
        self.preview_item.is_some()
    }

    pub fn close_top_modal(&mut self) -> bool {
        if self.preview_item.take().is_some() {
            return true;
        }
        false
    }

    pub fn start_scan(&mut self, ctx: &egui::Context, rutas: Rutas) {
        self.cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        let phase = Arc::new(AtomicU8::new(0));
        self.cancel = cancel.clone();
        self.phase_code = phase.clone();
        self.scanning = true;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let dl_dir = android_bridge::downloads_dir();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let res = scan_clean_and_duplicates(&rutas, &dl_dir, &cancel, |p, _| {
                phase.store(if p >= 0.5 { 1 } else { 0 }, Ordering::Relaxed);
            });
            let _ = tx.send(res);
            ctx_c.request_repaint();
        });
    }

    pub fn poll(&mut self) -> Option<Vec<DuplicateGroup>> {
        if let Some(rx) = &self.rx
            && let Ok(res) = rx.try_recv()
        {
            self.scanning = false;
            let was_cancelled = self.cancel.load(Ordering::Relaxed);
            self.rx = None;
            if was_cancelled {
                return None;
            }
            self.scanned = true;
            self.selected.clear();
            for g in &res.groups {
                if g.safety == CleanSafety::Safe {
                    for it in &g.items {
                        self.selected.insert(it.path.clone());
                    }
                }
            }
            self.groups = res.groups.clone();
            let dups = res.duplicates.clone();
            self.outcome = Some(res);
            return Some(dups);
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        perms: PermissionsState,
        rutas: &Rutas,
        trash: &TrashStore,
        cache: &mut AsyncImageCache,
        nav: &mut Vec<UiNav>,
    ) {
        let _ = self.poll();

        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr.clean_title())
                        .font(heading_font(22.0))
                        .strong()
                        .color(pal.text),
                );
                ui.add_space(8.0);

                if !perms.all_files {
                    draw_card_box(ui, pal, Some(pal.tertiary), 14, |ui| {
                        ui.label(
                            RichText::new(tr.limited_access_title())
                                .font(heading_font(15.0))
                                .strong()
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new(tr.limited_access_body())
                                .size(12.5)
                                .color(pal.text_muted),
                        );
                        ui.add_space(6.0);
                        if ui
                            .add(pill_btn(
                                RichText::new(tr.grant_access())
                                    .strong()
                                    .color(pal.on_primary),
                                pal.primary,
                            ))
                            .clicked()
                        {
                            nav.push(UiNav::Go(Route::Permissions));
                        }
                    });
                    ui.add_space(10.0);
                }

                let total_found: u64 = self.groups.iter().map(|g| g.total_bytes()).sum();
                let selected_bytes: u64 = self
                    .groups
                    .iter()
                    .flat_map(|g| g.items.iter())
                    .filter(|it| self.selected.contains(&it.path))
                    .map(|it| it.size)
                    .sum();

                draw_tarjeta_hero(ui, pal, 18, |ui| {
                    if !self.scanned {
                        let t = ui.input(|i| i.time as f32);
                        let sway = (t * 2.0).sin() * 0.45 + 0.50;
                        ui.vertical_centered(|ui| {
                            let (ar, _) = ui.allocate_exact_size(egui::Vec2::splat(146.0), egui::Sense::hover());
                            draw_archivador(ui.painter(), ar, [0.35, sway * 0.7, sway], 0.0, 0.0);
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(tr.clean_hero_title())
                                    .font(heading_font(20.0))
                                    .strong()
                                    .color(pal.text),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(tr.clean_hero_sub())
                                    .size(13.0)
                                    .color(pal.text_muted),
                            );
                        });
                        if self.scanning {
                            ui.ctx().request_repaint();
                        }
                    } else {
                        ui.label(
                            RichText::new(tr.reclaimable())
                                .size(12.5)
                                .color(pal.text_muted),
                        );
                        ui.label(
                            RichText::new(format_bytes(selected_bytes))
                                .font(heading_font(28.0))
                                .strong()
                                .color(pal.primary),
                        );
                        ui.label(
                            RichText::new(format!("{} {}", format_bytes(total_found), tr.total()))
                                .size(12.0)
                                .color(pal.text_muted),
                        );
                    }
                    ui.add_space(12.0);
                    if self.scanning {
                        let phase_txt = if self.phase_code.load(Ordering::Relaxed) == 0 {
                            tr.t("Buscando archivos innecesarios…", "Scanning unnecessary files…")
                        } else {
                            tr.t("Buscando copias duplicadas…", "Checking duplicate files…")
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.spinner();
                            ui.label(RichText::new(phase_txt).color(pal.primary));
                            if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                                self.cancel.store(true, Ordering::Relaxed);
                                self.scanning = false;
                            }
                        });
                    } else if !self.scanned {
                        if ui
                            .add_sized(
                                [ui.available_width(), 50.0],
                                pill_btn(
                                    RichText::new(tr.analyze())
                                        .font(heading_font(15.5))
                                        .strong()
                                        .color(pal.on_primary),
                                    pal.primary,
                                ),
                            )
                            .clicked()
                        {
                            self.start_scan(ui.ctx(), rutas.clone());
                        }
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add(pill_btn(
                                    RichText::new(tr.analyze_again()).strong().color(pal.on_primary),
                                    pal.primary,
                                ))
                                .clicked()
                            {
                                self.start_scan(ui.ctx(), rutas.clone());
                            }
                            if !self.selected.is_empty()
                                && ui
                                    .add(pill_btn(
                                        RichText::new(tr.clean_now())
                                            .strong()
                                            .color(pal.on_secondary_container),
                                        pal.secondary_container,
                                    ))
                                    .clicked()
                            {
                                let mut removed_paths = HashSet::new();
                                for p in &self.selected {
                                    if trash.send_to_trash(p, rutas).is_ok() {
                                        removed_paths.insert(p.clone());
                                    }
                                }
                                let removed = removed_paths.len();
                                for g in &mut self.groups {
                                    g.items.retain(|it| !removed_paths.contains(&it.path));
                                }
                                self.groups.retain(|g| !g.items.is_empty());
                                self.selected.clear();
                                nav.push(UiNav::RefreshStorage);
                                nav.push(UiNav::Toast(format!("{removed} elemento(s) limpiados")));
                            }
                        });
                    }
                });

                if !self.scanned {
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(tr.t("¿Qué se analiza?", "What gets scanned?"))
                            .font(heading_font(16.0))
                            .strong()
                            .color(pal.text),
                    );
                    ui.add_space(6.0);
                    draw_card_box(ui, pal, None, 12, |ui| {
                        for cat in [
                            CleanCat::Temp,
                            CleanCat::Empty,
                            CleanCat::Apks,
                            CleanCat::Downloads,
                            CleanCat::Duplicates,
                        ] {
                            let (bb, bf) = match cat {
                                CleanCat::Temp | CleanCat::Empty => {
                                    (pal.secondary_container, pal.on_secondary_container)
                                }
                                _ => (pal.tertiary_container, pal.on_tertiary_container),
                            };
                            let safety = match cat {
                                CleanCat::Temp | CleanCat::Empty => CleanSafety::Safe,
                                _ => CleanSafety::Review,
                            };
                            ui.horizontal(|ui| {
                                draw_casilla(ui, 38.0, pal.primary, CasillaIcon::Clean);
                                ui.add_space(8.0);
                                let tw = (ui.available_width() - 8.0).max(120.0);
                                ui.vertical(|ui| {
                                    ui.set_width(tw);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(tr.clean_cat_name(cat))
                                                .font(heading_font(13.5))
                                                .strong()
                                                .color(pal.text),
                                        );
                                        draw_badge(ui, tr.safety_label(safety), bb, bf);
                                    });
                                    ui.label(
                                        RichText::new(tr.clean_cat_desc(cat))
                                            .size(11.5)
                                            .color(pal.text_muted),
                                    );
                                });
                            });
                            ui.add_space(6.0);
                        }
                    });
                }

                ui.add_space(12.0);

                // Caché del sistema Android
                draw_card_box(ui, pal, None, 14, |ui| {
                    ui.horizontal(|ui| {
                        draw_casilla(ui, 42.0, pal.primary, CasillaIcon::Clean);
                        ui.add_space(8.0);
                        let tw = ui.available_width().max(120.0);
                        ui.vertical(|ui| {
                            ui.set_width(tw);
                            ui.label(
                                RichText::new(tr.app_cache())
                                    .font(heading_font(14.5))
                                    .strong()
                                    .color(pal.text),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(tr.app_cache_sub())
                                        .size(12.0)
                                        .color(pal.text_muted),
                                )
                                .wrap(),
                            );
                            ui.add_space(6.0);
                            if ui
                                .add(outline_pill_btn(tr.clear_cache_btn(), pal))
                                .clicked()
                            {
                                let ok = android_bridge::launch_clear_app_cache();
                                if !ok {
                                    nav.push(UiNav::Toast(
                                        tr.t(
                                            "Android no expone diálogo automático de caché en este equipo.",
                                            "System cache dialog unavailable on this device.",
                                        )
                                        .to_string(),
                                    ));
                                }
                            }
                        });
                    });
                });

                // Grupos escaneados (SEGURO / REVISAR)
                if self.scanned {
                    ui.add_space(12.0);
                    for (idx, g) in self.groups.iter().enumerate() {
                        if g.items.is_empty() {
                            continue;
                        }
                        let (badge_bg, badge_fg) = match g.safety {
                            CleanSafety::Safe => (pal.secondary_container, pal.on_secondary_container),
                            CleanSafety::Review => (pal.tertiary_container, pal.on_tertiary_container),
                        };
                        let sel_in_group = g
                            .items
                            .iter()
                            .filter(|it| self.selected.contains(&it.path))
                            .count();
                        let mut all_checked = sel_in_group == g.items.len();

                        draw_card_box(ui, pal, None, 14, |ui| {
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut all_checked, "").changed() {
                                    for it in &g.items {
                                        if all_checked {
                                            self.selected.insert(it.path.clone());
                                        } else {
                                            self.selected.remove(&it.path);
                                        }
                                    }
                                }
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(tr.clean_cat_name(g.cat))
                                                .font(heading_font(14.5))
                                                .strong()
                                                .color(pal.text),
                                        );
                                        draw_badge(
                                            ui,
                                            tr.safety_label(g.safety),
                                            badge_bg,
                                            badge_fg,
                                        );
                                    });
                                    ui.label(
                                        RichText::new(format!(
                                            "{} elementos · {}",
                                            g.items.len(),
                                            format_bytes(g.total_bytes())
                                        ))
                                        .size(12.0)
                                        .color(pal.text_muted),
                                    );
                                    ui.label(
                                        RichText::new(tr.clean_cat_desc(g.cat))
                                            .size(11.5)
                                            .color(pal.text_muted),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let is_exp = self.expanded.contains(&idx);
                                        if ui
                                            .add(outline_pill_btn(
                                                if is_exp { "-" } else { "+" },
                                                pal,
                                            ))
                                            .clicked()
                                        {
                                            if is_exp {
                                                self.expanded.remove(&idx);
                                            } else {
                                                self.expanded.insert(idx);
                                            }
                                        }
                                    },
                                );
                            });

                            if self.expanded.contains(&idx) {
                                ui.add_space(6.0);
                                for item in g.items.iter().take(250) {
                                    let mut checked = self.selected.contains(&item.path);
                                    ui.horizontal(|ui| {
                                        if ui.checkbox(&mut checked, "").changed() {
                                            if checked {
                                                self.selected.insert(item.path.clone());
                                            } else {
                                                self.selected.remove(&item.path);
                                            }
                                        }
                                        if draw_item_thumb(ui, cache, pal, item, 36.0).clicked() {
                                            self.preview_item = Some(item.clone());
                                        }
                                        let tw = ui.available_width().max(80.0);
                                        ui.vertical(|ui| {
                                            ui.set_width(tw);
                                            let r1 = ui.add(
                                                egui::Label::new(
                                                    RichText::new(&item.name)
                                                        .size(12.5)
                                                        .strong()
                                                        .color(pal.text),
                                                )
                                                .truncate()
                                                .sense(egui::Sense::click()),
                                            );
                                            if r1.clicked() {
                                                self.preview_item = Some(item.clone());
                                            }
                                            ui.label(
                                                RichText::new(format_bytes(item.size))
                                                    .size(11.0)
                                                    .color(pal.text_muted),
                                            );
                                        });
                                    });
                                    ui.add_space(3.0);
                                }
                            }
                        });
                        ui.add_space(8.0);
                    }
                }

                // Herramientas especializadas (enlaces idénticos a Limpieza.kt)
                ui.add_space(12.0);
                ui.label(
                    RichText::new(tr.tools())
                        .font(heading_font(16.0))
                        .strong()
                        .color(pal.text),
                );
                ui.add_space(8.0);

                let tools: Vec<(CasillaIcon, egui::Color32, &str, &str, Route)> = vec![
                    (
                        CasillaIcon::Duplicates,
                        pal.primary,
                        tr.duplicates(),
                        tr.duplicates_sub(),
                        Route::Duplicates,
                    ),
                    (
                        CasillaIcon::Doc,
                        pal.cat_color(crate::models::Category::Docs),
                        tr.large_files(),
                        tr.large_files_sub(),
                        Route::LargeFiles(None),
                    ),
                    (
                        CasillaIcon::Image,
                        pal.cat_color(crate::models::Category::Images),
                        tr.similar_photos(),
                        tr.similar_photos_sub(),
                        Route::SimilarPhotos,
                    ),
                    (
                        CasillaIcon::Whatsapp,
                        pal.cat_color(crate::models::Category::Apps),
                        tr.whatsapp_clean(),
                        tr.whatsapp_sub(),
                        Route::Whatsapp,
                    ),
                    (
                        CasillaIcon::Apps,
                        pal.cat_color(crate::models::Category::Downloads),
                        tr.app_usage(),
                        tr.app_usage_sub(),
                        Route::Apps,
                    ),
                    (
                        CasillaIcon::Trash,
                        pal.text_muted,
                        tr.trash(),
                        tr.trash_sub(),
                        Route::Trash,
                    ),
                    (
                        CasillaIcon::Recover,
                        pal.secondary,
                        tr.recover(),
                        tr.recover_sub(),
                        Route::Recover,
                    ),
                    (
                        CasillaIcon::Shred,
                        pal.danger,
                        tr.shred(),
                        tr.shred_sub(),
                        Route::Shredder,
                    ),
                ];

                for (icon, col, title, sub, route) in tools {
                    let resp = draw_card_box(ui, pal, Some(col), 12, |ui| {
                        ui.horizontal(|ui| {
                            draw_casilla(ui, 42.0, col, icon);
                            ui.add_space(10.0);
                            let tw = (ui.available_width() - 28.0).max(120.0);
                            ui.vertical(|ui| {
                                ui.set_width(tw);
                                ui.label(
                                    RichText::new(title)
                                        .font(heading_font(14.5))
                                        .strong()
                                        .color(pal.text),
                                );
                                ui.label(RichText::new(sub).size(12.0).color(pal.text_muted));
                            });
                            ui.label(
                                RichText::new("›")
                                    .font(heading_font(20.0))
                                    .color(pal.text_muted),
                            );
                        });
                    });
                    if resp.interact(egui::Sense::click()).clicked() {
                        nav.push(UiNav::Go(route));
                    }
                    ui.add_space(8.0);
                }
                ui.add_space(16.0);
            });

        if let Some(prev) = self.preview_item.clone() {
            let is_sel = self.selected.contains(&prev.path);
            match show_preview_modal(ui.ctx(), cache, pal, tr, &prev, Some(is_sel)) {
                PreviewAction::ToggleSelect => {
                    if is_sel {
                        self.selected.remove(&prev.path);
                    } else {
                        self.selected.insert(prev.path);
                    }
                }
                PreviewAction::Close => self.preview_item = None,
                PreviewAction::None => {}
            }
        }
    }
}
