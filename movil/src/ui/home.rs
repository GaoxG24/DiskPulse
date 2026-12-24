use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver};

use egui::{CornerRadius, Margin, RichText, Sense, Stroke, Vec2};

use crate::core::format_bytes;
use crate::i18n::Tr;
use crate::models::{Category, PermissionsState, RamStats, StorageStats, VolumeInfo};
use crate::platform::android_bridge;
use crate::theme::{
    CasillaIcon, Palette, alpha, draw_anillo, draw_archivador, draw_barra, draw_card_box,
    draw_casilla, draw_esqueleto, draw_tarjeta_hero, draw_vector_icon, heading_font, pill_btn,
};
use crate::ui::{Route, TopTab, UiNav};

pub struct HomeState {
    pub storage: StorageStats,
    pub ram: RamStats,
    pub categories: HashMap<Category, Option<u64>>,
    pub volumes: Vec<VolumeInfo>,
    pub loading: bool,
    anim_start: Option<f64>,
    rx: Option<Receiver<HomeSnapshot>>,
}

struct HomeSnapshot {
    storage: StorageStats,
    ram: RamStats,
    categories: Vec<(Category, Option<u64>)>,
    volumes: Vec<VolumeInfo>,
}

impl Default for HomeState {
    fn default() -> Self {
        Self {
            storage: StorageStats::default(),
            ram: RamStats::default(),
            categories: HashMap::new(),
            volumes: Vec::new(),
            loading: false,
            anim_start: None,
            rx: None,
        }
    }
}

impl HomeState {
    pub fn refresh(&mut self, ctx: &egui::Context) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.anim_start = None;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let storage = android_bridge::internal_storage_stats();
            let ram = android_bridge::ram_stats();
            let categories = android_bridge::category_sizes();
            let volumes = android_bridge::list_extra_volumes();
            let _ = tx.send(HomeSnapshot {
                storage,
                ram,
                categories,
                volumes,
            });
            ctx_c.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        if let Some(rx) = &self.rx
            && let Ok(snap) = rx.try_recv()
        {
            self.storage = snap.storage;
            self.ram = snap.ram;
            self.categories = snap.categories.into_iter().collect();
            self.volumes = snap.volumes;
            self.loading = false;
            self.rx = None;
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        perms: PermissionsState,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll();

        egui::ScrollArea::vertical()
            .id_salt("home_scroll")
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let (logo_r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                    draw_archivador(ui.painter(), logo_r, [0.45, 0.90, 0.30], 0.0, 0.0);
                    ui.label(
                        RichText::new("Disk")
                            .font(heading_font(23.0))
                            .strong()
                            .color(pal.text),
                    );
                    ui.label(
                        RichText::new("Pulse")
                            .font(heading_font(23.0))
                            .strong()
                            .color(pal.primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if refresh_circle_btn(ui, pal) {
                            self.refresh(ui.ctx());
                        }
                    });
                });
                ui.add_space(8.0);

                // Tarjeta Hero con Anillo de almacenamiento y desglose por categorías
                let total = self.storage.total.max(1) as f32;
                let used = self.storage.used();
                let pct = ((used as f32 / total) * 100.0).round() as u32;

                let order = [
                    Category::Images,
                    Category::Videos,
                    Category::Audio,
                    Category::Docs,
                    Category::Apps,
                ];
                let mut known: Vec<(Category, u64)> = Vec::new();
                for cat in order {
                    if let Some(Some(b)) = self.categories.get(&cat)
                        && *b > 0
                    {
                        known.push((cat, *b));
                    }
                }
                let known_sum: u64 = known.iter().map(|(_, v)| *v).sum();
                let scale = if known_sum > used && known_sum > 0 {
                    used as f32 / known_sum as f32
                } else {
                    1.0
                };
                let other_bytes = used.saturating_sub(known_sum);

                let mut segments: Vec<(f32, egui::Color32)> = Vec::new();
                if known.is_empty() {
                    segments.push((used as f32 / total, pal.primary));
                } else {
                    for (cat, b) in &known {
                        segments.push(((*b as f32 * scale) / total, pal.cat_color(*cat)));
                    }
                    if other_bytes > 0 {
                        segments.push((other_bytes as f32 / total, pal.other_ring_color()));
                    }
                }

                let now = ui.input(|i| i.time);
                let anim_t = *self.anim_start.get_or_insert(now);
                let anim_p = ((now - anim_t) as f32 / 0.65).clamp(0.0, 1.0);
                if anim_p < 1.0 {
                    ui.ctx().request_repaint();
                }

                draw_tarjeta_hero(ui, pal, 18, |ui| {
                    if self.loading && self.storage.total == 0 {
                        draw_esqueleto(ui, pal, 160.0, 16.0);
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            draw_esqueleto(ui, pal, 132.0, 132.0);
                            ui.add_space(12.0);
                            let sw = ui.available_width().max(100.0);
                            ui.vertical(|ui| {
                                ui.set_width(sw);
                                draw_esqueleto(ui, pal, sw * 0.85, 16.0);
                                ui.add_space(10.0);
                                draw_esqueleto(ui, pal, sw * 0.72, 16.0);
                                ui.add_space(10.0);
                                draw_esqueleto(ui, pal, sw * 0.65, 16.0);
                            });
                        });
                    } else {
                        ui.label(
                            RichText::new(tr.internal_storage())
                                .font(heading_font(16.0))
                                .strong()
                                .color(pal.text),
                        );
                        ui.add_space(12.0);
                        let hero_w = ui.available_width();
                        if hero_w >= 300.0 {
                            ui.horizontal(|ui| {
                                draw_anillo(
                                    ui,
                                    &segments,
                                    134.0,
                                    15.0,
                                    anim_p,
                                    pal,
                                    &format!("{pct}%"),
                                    tr.used(),
                                );
                                ui.add_space(12.0);
                                let sw = ui.available_width().max(110.0);
                                ui.vertical(|ui| {
                                    ui.set_width(sw);
                                    stat_row(ui, tr.used(), &format_bytes(used), pal);
                                    ui.add_space(6.0);
                                    stat_row(ui, tr.free(), &format_bytes(self.storage.free), pal);
                                    ui.add_space(6.0);
                                    stat_row(ui, tr.total(), &format_bytes(self.storage.total), pal);
                                });
                            });
                        } else {
                            ui.vertical_centered(|ui| {
                                draw_anillo(
                                    ui,
                                    &segments,
                                    128.0,
                                    14.0,
                                    anim_p,
                                    pal,
                                    &format!("{pct}%"),
                                    tr.used(),
                                );
                            });
                            ui.add_space(10.0);
                            stat_row(ui, tr.used(), &format_bytes(used), pal);
                            ui.add_space(4.0);
                            stat_row(ui, tr.free(), &format_bytes(self.storage.free), pal);
                            ui.add_space(4.0);
                            stat_row(ui, tr.total(), &format_bytes(self.storage.total), pal);
                        }
                        if !known.is_empty() {
                            ui.add_space(12.0);
                            let mut items: Vec<(String, egui::Color32)> = known
                                .iter()
                                .map(|(cat, _)| (tr.cat_name(*cat).to_string(), pal.cat_color(*cat)))
                                .collect();
                            items.push((tr.others().to_string(), pal.other_ring_color()));
                            draw_legend_wrapped(ui, &items, pal);
                        }
                    }
                });

                // Memoria RAM del dispositivo y consumo de DiskPulse
                if self.ram.total > 0 || self.ram.app_rss > 0 {
                    ui.add_space(10.0);
                    let ram_used = self.ram.used();
                    let ram_frac = if self.ram.total > 0 {
                        (ram_used as f32 / self.ram.total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let ram_pct = (ram_frac * 100.0).round() as u32;
                    let ram_col = if ram_frac >= 0.85 {
                        pal.danger
                    } else if ram_frac >= 0.70 {
                        pal.warning
                    } else {
                        pal.secondary
                    };
                    draw_card_box(ui, pal, None, 14, |ui| {
                        ui.horizontal(|ui| {
                            draw_casilla(ui, 38.0, ram_col, CasillaIcon::Apps);
                            ui.add_space(8.0);
                            let rw = (ui.available_width() - 4.0).max(80.0);
                            ui.vertical(|ui| {
                                ui.set_width(rw);
                                ui.set_max_width(rw);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(tr.ram_memory())
                                            .font(heading_font(14.5))
                                            .strong()
                                            .color(pal.text),
                                    );
                                    if self.ram.app_rss > 0 {
                                        ui.label(
                                            RichText::new(format!(
                                                "· {}: {}",
                                                tr.ram_app(),
                                                format_bytes(self.ram.app_rss)
                                            ))
                                            .size(11.5)
                                            .color(pal.primary),
                                        );
                                    }
                                });
                                ui.add_space(4.0);
                                draw_barra(ui, ram_frac, ram_col, 7.0, pal);
                                ui.add_space(4.0);
                                let txt = if self.ram.total > 0 {
                                    format!(
                                        "{} / {} ({}% · {}: {})",
                                        format_bytes(ram_used),
                                        format_bytes(self.ram.total),
                                        ram_pct,
                                        tr.ram_available(),
                                        format_bytes(self.ram.available)
                                    )
                                } else {
                                    format!("{}: {}", tr.ram_app(), format_bytes(self.ram.app_rss))
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(txt).size(12.0).color(pal.text_muted),
                                    )
                                    .wrap(),
                                );
                            });
                        });
                    });
                }

                // Unidades extraibles (tarjeta SD / USB)
                for vol in &self.volumes {
                    ui.add_space(10.0);
                    let resp = draw_card_box(ui, pal, None, 14, |ui| {
                        ui.horizontal(|ui| {
                            draw_casilla(ui, 44.0, pal.primary, CasillaIcon::SdCard);
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&vol.name)
                                        .font(heading_font(14.5))
                                        .strong()
                                        .color(pal.text),
                                );
                                let frac = if vol.total > 0 {
                                    vol.total.saturating_sub(vol.free) as f32 / vol.total as f32
                                } else {
                                    0.0
                                };
                                draw_barra(ui, frac, pal.primary, 6.0, pal);
                                ui.label(
                                    RichText::new(format!(
                                        "{} {} / {}",
                                        format_bytes(vol.free),
                                        tr.free(),
                                        format_bytes(vol.total)
                                    ))
                                    .size(12.0)
                                    .color(pal.text_muted),
                                );
                            });
                        });
                    });
                    if resp.interact(Sense::click()).clicked() {
                        nav.push(UiNav::OpenFilesAt(vol.root.clone()));
                    }
                }

                // Aviso de permisos si falta MANAGE_EXTERNAL_STORAGE
                if !perms.all_files {
                    ui.add_space(10.0);
                    egui::Frame::new()
                        .fill(pal.tertiary_container)
                        .corner_radius(CornerRadius::same(18))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                draw_casilla(ui, 38.0, pal.tertiary, CasillaIcon::Lock);
                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(tr.limited_access_title())
                                            .font(heading_font(14.0))
                                            .strong()
                                            .color(pal.on_tertiary_container),
                                    );
                                    ui.label(
                                        RichText::new(tr.limited_access_body())
                                            .size(12.0)
                                            .color(pal.on_tertiary_container),
                                    );
                                    ui.add_space(6.0);
                                    if ui
                                        .add(pill_btn(
                                            RichText::new(tr.grant())
                                                .strong()
                                                .color(pal.on_primary),
                                            pal.primary,
                                        ))
                                        .clicked()
                                    {
                                        nav.push(UiNav::Go(Route::Permissions));
                                    }
                                });
                            });
                        });
                }

                // Botones rápidos (Limpiar / Archivos) idénticos a Rapido() en Inicio.kt
                ui.add_space(12.0);
                let btn_w = ((ui.available_width() - 12.0) * 0.5).max(120.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if rapido_tile(
                        ui,
                        btn_w,
                        pal.primary,
                        pal.on_primary,
                        CasillaIcon::Clean,
                        tr.clean(),
                    ) {
                        nav.push(UiNav::Go(Route::Top(TopTab::Clean)));
                    }
                    if rapido_tile(
                        ui,
                        btn_w,
                        pal.secondary_container,
                        pal.on_secondary_container,
                        CasillaIcon::Folder,
                        tr.nav_files(),
                    ) {
                        nav.push(UiNav::Go(Route::Top(TopTab::Files)));
                    }
                });

                // Cuadrícula de Categorías (2 columnas)
                ui.add_space(16.0);
                ui.label(
                    RichText::new(tr.categories())
                        .font(heading_font(16.0))
                        .strong()
                        .color(pal.text),
                );
                ui.add_space(8.0);

                let gap = 12.0;
                let card_w = ((ui.available_width() - gap) * 0.5).max(140.0);
                for pair in Category::ALL.chunks(2) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for &cat in pair {
                            let clicked = category_card(
                                ui,
                                card_w,
                                pal,
                                tr,
                                cat,
                                self.categories.get(&cat).copied().flatten(),
                                self.loading,
                                used,
                            );
                            if clicked {
                                match cat {
                                    Category::Apps => nav.push(UiNav::Go(Route::Apps)),
                                    Category::Downloads => nav.push(UiNav::OpenFilesAt(
                                        android_bridge::downloads_dir(),
                                    )),
                                    Category::Images => nav.push(UiNav::Go(Route::LargeFiles(
                                        Some(crate::models::FileKind::Image),
                                    ))),
                                    Category::Videos => nav.push(UiNav::Go(Route::LargeFiles(
                                        Some(crate::models::FileKind::Video),
                                    ))),
                                    Category::Audio => nav.push(UiNav::Go(Route::LargeFiles(
                                        Some(crate::models::FileKind::Audio),
                                    ))),
                                    Category::Docs => nav.push(UiNav::Go(Route::LargeFiles(
                                        Some(crate::models::FileKind::Doc),
                                    ))),
                                }
                            }
                        }
                    });
                    ui.add_space(10.0);
                }
                ui.add_space(16.0);
            });
    }
}

fn refresh_circle_btn(ui: &mut egui::Ui, pal: &Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
    let bg = if resp.hovered() {
        pal.surface_highest
    } else {
        pal.surface_high
    };
    let p = ui.painter();
    p.circle_filled(rect.center(), 17.0, bg);
    p.circle_stroke(rect.center(), 17.0, Stroke::new(1.0, alpha(pal.border, 0.7)));
    let c = rect.center();
    let r = 7.5_f32;
    let mut pts = Vec::with_capacity(18);
    for step in 0..=16 {
        let deg = -35.0 + 285.0 * (step as f32 / 16.0);
        let rad = deg.to_radians();
        pts.push(egui::Pos2::new(c.x + r * rad.cos(), c.y + r * rad.sin()));
    }
    p.add(egui::epaint::PathShape::line(pts, Stroke::new(1.8, pal.text)));
    let tip = egui::Pos2::new(c.x + r * (-35.0_f32).to_radians().cos(), c.y + r * (-35.0_f32).to_radians().sin());
    p.line_segment([tip, egui::Pos2::new(tip.x - 4.5, tip.y - 1.5)], Stroke::new(1.8, pal.text));
    p.line_segment([tip, egui::Pos2::new(tip.x + 1.0, tip.y - 5.0)], Stroke::new(1.8, pal.text));
    resp.clicked()
}

fn rapido_tile(
    ui: &mut egui::Ui,
    w: f32,
    bg: egui::Color32,
    fg: egui::Color32,
    icon: CasillaIcon,
    label: &str,
) -> bool {
    let resp = egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(22))
        .inner_margin(Margin::symmetric(14, 14))
        .show(ui, |ui| {
            ui.set_width((w - 28.0).max(80.0));
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                draw_vector_icon(ui.painter(), ir.center(), 20.0, fg, icon);
                ui.add_space(4.0);
                ui.label(
                    RichText::new(label)
                        .font(heading_font(15.0))
                        .strong()
                        .color(fg),
                );
            });
        })
        .response;
    resp.interact(Sense::click()).clicked()
}

fn stat_row(ui: &mut egui::Ui, label: &str, value: &str, pal: &Palette) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.5).color(pal.text_muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(heading_font(14.0))
                    .strong()
                    .color(pal.text),
            );
        });
    });
}

fn draw_legend_wrapped(ui: &mut egui::Ui, items: &[(String, egui::Color32)], pal: &Palette) {
    let max_w = ui.available_width().max(100.0);
    let font = egui::FontId::proportional(11.5);
    let mut rows: Vec<Vec<(String, egui::Color32, f32)>> = vec![Vec::new()];
    let mut row_w = 0.0_f32;
    let gap = 12.0_f32;
    for (label, col) in items {
        let galley = ui
            .painter()
            .layout_no_wrap(label.clone(), font.clone(), pal.text_muted);
        let item_w = 14.0 + galley.size().x;
        let cur = rows.last_mut().unwrap();
        let needed = if cur.is_empty() { item_w } else { gap + item_w };
        if !cur.is_empty() && row_w + needed > max_w {
            rows.push(vec![(label.clone(), *col, item_w)]);
            row_w = item_w;
        } else {
            cur.push((label.clone(), *col, item_w));
            row_w += needed;
        }
    }
    for row in rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (i, (label, col, _)) in row.iter().enumerate() {
                if i > 0 {
                    ui.add_space(6.0);
                }
                let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 4.5, *col);
                ui.label(RichText::new(label).size(11.5).color(pal.text_muted));
            }
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn category_card(
    ui: &mut egui::Ui,
    width: f32,
    pal: &Palette,
    tr: &Tr,
    cat: Category,
    bytes: Option<u64>,
    loading: bool,
    total_used: u64,
) -> bool {
    let col = pal.cat_color(cat);
    let icon = match cat {
        Category::Images => CasillaIcon::Image,
        Category::Videos => CasillaIcon::Video,
        Category::Audio => CasillaIcon::Audio,
        Category::Docs => CasillaIcon::Doc,
        Category::Apps => CasillaIcon::Apps,
        Category::Downloads => CasillaIcon::Download,
    };
    let frac = match bytes {
        Some(b) if total_used > 0 => (b as f32 / total_used as f32).clamp(0.0, 1.0),
        _ => 0.0,
    };
    let val_str = match bytes {
        Some(b) => format_bytes(b),
        None if loading => "…".to_string(),
        None => tr.no_data().to_string(),
    };

    let mut clicked = false;
    ui.allocate_ui_with_layout(
        Vec2::new(width, 140.0),
        egui::Layout::top_down(egui::Align::LEFT),
        |ui| {
            let fill = crate::theme::lerp_color(pal.surface, col, 0.12);
            let frame_resp = egui::Frame::new()
                .fill(fill)
                .stroke(Stroke::new(1.0, alpha(col, 0.35)))
                .corner_radius(CornerRadius::same(18))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width((width - 26.0).max(80.0));
                        draw_casilla(ui, 42.0, col, icon);
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(tr.cat_name(cat))
                                .font(heading_font(13.5))
                                .strong()
                                .color(pal.text),
                        );
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(val_str)
                                    .font(heading_font(16.0))
                                    .strong()
                                    .color(pal.text),
                            );
                            if bytes.is_some() {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let pct_txt = if frac > 0.0 && frac < 0.01 {
                                        "<1%".to_string()
                                    } else {
                                        format!("{}%", (frac * 100.0).round() as u32)
                                    };
                                    ui.label(
                                        RichText::new(pct_txt)
                                            .size(11.5)
                                            .color(pal.text_muted),
                                    );
                                });
                            }
                        });
                        draw_barra(ui, frac, col, 5.0, pal);
                    });
                })
                .response;
            if frame_resp.interact(Sense::click()).clicked() {
                clicked = true;
            }
        },
    );
    clicked
}
