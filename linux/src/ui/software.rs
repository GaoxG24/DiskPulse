use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

use egui::{CornerRadius, Margin, RichText, Stroke, Vec2};

use crate::i18n::{Lang, Tr};
use crate::platform::apps::{
    InstalledSoftware, launch_uninstall, open_install_location, scan_installed_software,
};
use crate::theme::{
    CasillaIcon, Palette, alpha, draw_bar, draw_card, draw_casilla, draw_pill, draw_tarjeta_hero,
    heading_font, outline_button, solid_button,
};
use crate::ui::AppCommand;
use crate::ui::preview::AsyncImageCache;
use crate::utils::{format_bytes, format_count};

pub struct SoftwareState {
    pub scanning: bool,
    pub loaded_once: bool,
    pub items: Vec<InstalledSoftware>,
    pub search: String,
    pub only_gui: bool,
    pub confirm_uninstall: Option<InstalledSoftware>,
    cancel_flag: Option<Arc<AtomicBool>>,
    rx: Option<Receiver<Vec<InstalledSoftware>>>,
}

impl Default for SoftwareState {
    fn default() -> Self {
        Self {
            scanning: false,
            loaded_once: false,
            items: Vec::new(),
            search: String::new(),
            only_gui: true,
            confirm_uninstall: None,
            cancel_flag: None,
            rx: None,
        }
    }
}

impl SoftwareState {
    pub fn start_scan(&mut self, ctx: &egui::Context) {
        if self.scanning
            && let Some(c) = &self.cancel_flag
        {
            c.store(true, Ordering::Relaxed);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        self.scanning = true;
        self.cancel_flag = Some(cancel.clone());
        self.rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let list = scan_installed_software(&cancel);
            let _ = tx.send(list);
            ctx_c.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        if let Some(rx) = &self.rx
            && let Ok(list) = rx.try_recv()
        {
            self.items = list;
            self.scanning = false;
            self.loaded_once = true;
            self.rx = None;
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
        if !self.loaded_once && !self.scanning {
            self.start_scan(ui.ctx());
        }
        self.poll();

        let total_bytes: u64 = self.items.iter().map(|i| i.size_bytes).sum();
        let gui_count = self.items.iter().filter(|i| i.is_gui_app).count();

        draw_tarjeta_hero(ui, palette, 14, |ui| {
            ui.horizontal(|ui| {
                draw_casilla(ui, 42.0, palette.accent_bright, CasillaIcon::Apps);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr.tab_software())
                            .font(heading_font(18.0))
                            .strong()
                            .color(palette.text),
                    );
                    ui.label(
                        RichText::new(match tr.lang {
                            Lang::Es => format!(
                                "{} apps con interfaz · {} paquetes totales · {} en disco",
                                format_count(gui_count as u64),
                                format_count(self.items.len() as u64),
                                format_bytes(total_bytes)
                            ),
                            Lang::En => format!(
                                "{} GUI apps · {} total packages · {} reported footprint",
                                format_count(gui_count as u64),
                                format_count(self.items.len() as u64),
                                format_bytes(total_bytes)
                            ),
                        })
                        .size(12.5)
                        .color(palette.text_muted),
                    );
                });
            });

            // Proportional bar chart of heaviest installed software (like Android App Usage view)
            let top_apps: Vec<&InstalledSoftware> = self
                .items
                .iter()
                .filter(|a| (!self.only_gui || a.is_gui_app) && a.size_bytes > 0)
                .take(6)
                .collect();
            if !top_apps.is_empty() {
                ui.add_space(10.0);
                let top_max = top_apps[0].size_bytes.max(1);
                let bar_colors = [
                    palette.accent_bright,
                    palette.success,
                    palette.warning,
                    egui::Color32::from_rgb(0xB3, 0x88, 0xFF),
                    palette.danger,
                    palette.accent,
                ];
                let avail_w = ui.available_width().max(220.0);
                for (idx, app) in top_apps.iter().enumerate() {
                    let frac = (app.size_bytes as f32 / top_max as f32).clamp(0.03, 1.0);
                    let col = bar_colors[idx % bar_colors.len()];
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [135.0_f32.min(avail_w * 0.34), 18.0],
                            egui::Label::new(RichText::new(&app.name).size(11.5).strong().color(palette.text))
                                .truncate(),
                        );
                        let bar_w = (avail_w - 220.0).max(70.0);
                        draw_bar(ui, frac, bar_w, 12.0, col, palette, None);
                        ui.label(
                            RichText::new(format_bytes(app.size_bytes))
                                .size(11.5)
                                .color(palette.text_muted),
                        );
                    });
                }
            }
        });

        ui.add_space(6.0);

        // Search & filter bar
        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let sw = (ui.available_width() - 320.0).clamp(140.0, 320.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .desired_width(sw)
                            .hint_text(tr.search_apps()),
                    );
                    ui.selectable_value(&mut self.only_gui, true, tr.apps_with_window());
                    ui.selectable_value(&mut self.only_gui, false, tr.all_packages());

                    if self.scanning {
                        ui.spinner();
                        ui.label(RichText::new(tr.scanning()).color(palette.accent));
                        ui.ctx().request_repaint();
                    } else if ui
                        .add(solid_button(
                            RichText::new(tr.refresh()).strong().color(egui::Color32::WHITE),
                            palette.accent,
                        ))
                        .clicked()
                    {
                        self.start_scan(ui.ctx());
                    }
                });
            });

        ui.add_space(6.0);

        let q = self.search.trim().to_ascii_lowercase();
        let filtered: Vec<InstalledSoftware> = self
            .items
            .iter()
            .filter(|a| {
                if self.only_gui && !a.is_gui_app {
                    return false;
                }
                q.is_empty()
                    || a.name.to_ascii_lowercase().contains(&q)
                    || a.id.to_ascii_lowercase().contains(&q)
                    || a.publisher.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        if filtered.is_empty() {
            draw_card(ui, ui.available_width(), 18, palette, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(if self.scanning {
                            tr.scanning()
                        } else {
                            match tr.lang {
                                Lang::Es => "No se encontraron programas con ese filtro.",
                                Lang::En => "No software matched that filter.",
                            }
                        })
                        .color(palette.text_muted),
                    );
                });
            });
            return;
        }

        let max_sz = filtered.iter().map(|a| a.size_bytes).max().unwrap_or(1).max(1);
        let row_h = 56.0;
        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                let avail = ui.available_width().max(240.0);
                let show_date = avail >= 720.0;
                egui::ScrollArea::vertical()
                    .id_salt("software_list_scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, row_h, filtered.len(), |ui, range| {
                        for idx in range {
                            let app = &filtered[idx];
                            let bg = if idx % 2 == 1 {
                                palette.surface_alt
                            } else {
                                palette.surface
                            };
                            egui::Frame::new()
                                .fill(bg)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.set_width((ui.available_width() - 4.0).max(200.0));
                                    ui.horizontal(|ui| {
                                        if let Some(ip) = &app.icon_path
                                            && let Some(tex) = cache.app_icon_for(ui.ctx(), ip)
                                        {
                                            let (r, _) = ui.allocate_exact_size(
                                                Vec2::splat(36.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().image(
                                                tex.id(),
                                                r,
                                                egui::Rect::from_min_max(
                                                    egui::pos2(0.0, 0.0),
                                                    egui::pos2(1.0, 1.0),
                                                ),
                                                egui::Color32::WHITE,
                                            );
                                        } else {
                                            draw_casilla(ui, 36.0, palette.accent, CasillaIcon::Apps);
                                        }

                                        let btn_reserve = if avail >= 580.0 { 285.0 } else { 190.0 };
                                        let info_w = (avail - btn_reserve - 60.0).max(110.0);
                                        ui.vertical(|ui| {
                                            ui.set_width(info_w);
                                            ui.horizontal(|ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&app.name)
                                                            .size(13.5)
                                                            .strong()
                                                            .color(palette.text),
                                                    )
                                                    .truncate(),
                                                );
                                                draw_pill(
                                                    ui,
                                                    &app.source,
                                                    alpha(palette.accent, 0.14),
                                                    palette.accent,
                                                );
                                            });
                                            let meta_txt = if show_date {
                                                format!(
                                                    "{} · v{} · {}",
                                                    app.publisher, app.version, app.install_date
                                                )
                                            } else {
                                                format!("{} · v{}", app.publisher, app.version)
                                            };
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(meta_txt)
                                                        .size(11.0)
                                                        .color(palette.text_muted),
                                                )
                                                .truncate(),
                                            );
                                            if app.size_bytes > 0 {
                                                let frac = (app.size_bytes as f32 / max_sz as f32).clamp(0.02, 1.0);
                                                draw_bar(
                                                    ui,
                                                    frac,
                                                    (info_w - 6.0).max(60.0),
                                                    4.0,
                                                    palette.accent_bright,
                                                    palette,
                                                    None,
                                                );
                                            }
                                        });

                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if app.uninstall_cmd.is_some()
                                                && ui
                                                    .add(solid_button(
                                                        RichText::new(tr.uninstall())
                                                            .size(11.5)
                                                            .color(egui::Color32::WHITE),
                                                        palette.danger,
                                                    ))
                                                    .clicked()
                                            {
                                                self.confirm_uninstall = Some(app.clone());
                                            }
                                            if app.install_path.is_some()
                                                && ui.add(outline_button(tr.open_folder())).clicked()
                                                && let Err(e) = open_install_location(app)
                                            {
                                                cmds.push(AppCommand::SetStatus(e));
                                            }
                                            let sz_lbl = if app.size_bytes > 0 {
                                                format_bytes(app.size_bytes)
                                            } else {
                                                "-".to_string()
                                            };
                                            ui.label(
                                                RichText::new(sz_lbl)
                                                    .size(12.5)
                                                    .strong()
                                                    .color(palette.accent),
                                            );
                                        });
                                    });
                                });
                            ui.add_space(2.0);
                        }
                    });
            });

        // Explicit confirmation modal before uninstalling any software
        if let Some(target) = self.confirm_uninstall.clone() {
            let mut close = false;
            let mut do_uninst = false;
            egui::Window::new(tr.uninstall())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.set_max_width(400.0);
                    ui.label(
                        RichText::new(format!("{} ({})", target.name, target.source))
                            .strong()
                            .size(14.5),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr.uninstall_confirm())
                            .color(palette.text_muted),
                    );
                    if let Some(cmd) = &target.uninstall_cmd {
                        ui.add_space(4.0);
                        ui.code(cmd);
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.add(outline_button(tr.cancel())).clicked() {
                            close = true;
                        }
                        if ui
                            .add(solid_button(
                                RichText::new(tr.confirm())
                                    .strong()
                                    .color(egui::Color32::WHITE),
                                palette.danger,
                            ))
                            .clicked()
                        {
                            do_uninst = true;
                            close = true;
                        }
                    });
                });
            if do_uninst {
                match launch_uninstall(&target) {
                    Ok(msg) => cmds.push(AppCommand::SetStatus(msg)),
                    Err(e) => cmds.push(AppCommand::SetStatus(e)),
                }
            }
            if close {
                self.confirm_uninstall = None;
            }
        }
    }
}
