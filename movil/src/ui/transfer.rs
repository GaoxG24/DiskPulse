use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

use egui::{CornerRadius, Margin, RichText, Stroke};

use crate::core::format_bytes;
use crate::core::transfer::{receive_files_lan, send_files_lan};
use crate::i18n::Tr;
use crate::platform::android_bridge;
use crate::theme::{
    CasillaIcon, Palette, draw_badge, draw_card_box, draw_casilla, draw_tarjeta_hero, heading_font,
    outline_pill_btn, pill_btn,
};
use crate::ui::{Route, UiNav};

pub struct TransferState {
    pub local_ip: String,
    pub port: u16,
    pub target_addr: String,
    pub manual_path: String,
    pub selected_files: Vec<PathBuf>,
    pub working: bool,
    pub status: String,
    cancel: Option<Arc<AtomicBool>>,
    rx: Option<Receiver<Result<String, String>>>,
}

impl Default for TransferState {
    fn default() -> Self {
        Self {
            local_ip: String::new(),
            port: 39481,
            target_addr: String::new(),
            manual_path: String::new(),
            selected_files: Vec::new(),
            working: false,
            status: String::new(),
            cancel: None,
            rx: None,
        }
    }
}

impl TransferState {
    pub fn poll(&mut self) {
        if let Some(rx) = &self.rx
            && let Ok(res) = rx.try_recv()
        {
            self.working = false;
            self.rx = None;
            self.cancel = None;
            self.status = match res {
                Ok(msg) => msg,
                Err(e) => format!("Error: {e}"),
            };
        }
    }

    pub fn show_overview(&mut self, ui: &mut egui::Ui, pal: &Palette, tr: &Tr, nav: &mut Vec<UiNav>) {
        self.poll();
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr.nav_transfer())
                            .font(heading_font(22.0))
                            .strong()
                            .color(pal.text),
                    );
                    ui.add_space(8.0);
                    draw_badge(ui, tr.beta(), pal.tertiary_container, pal.on_tertiary_container);
                });
                ui.add_space(10.0);

                draw_tarjeta_hero(ui, pal, 18, |ui| {
                    ui.label(
                        RichText::new(tr.t("Transferir archivos", "Share files"))
                            .font(heading_font(18.0))
                            .strong()
                            .color(pal.text),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr.t(
                            "De teléfono a teléfono en la misma red Wi-Fi mediante transferencia TCP directa.",
                            "Phone to phone over the same Wi-Fi network using direct TCP transfer.",
                        ))
                        .size(13.0)
                        .color(pal.text_muted),
                    );
                });

                ui.add_space(14.0);
                let card_w = ((ui.available_width() - 12.0) * 0.5).max(150.0);
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(card_w);
                        draw_card_box(ui, pal, Some(pal.primary), 14, |ui| {
                            draw_casilla(ui, 42.0, pal.primary, CasillaIcon::Swap);
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(tr.t("Enviar", "Send"))
                                    .font(heading_font(15.0))
                                    .strong()
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new(tr.t(
                                    "Elige archivos y envíalos a otro equipo en tu Wi-Fi.",
                                    "Pick files and send them over local Wi-Fi.",
                                ))
                                .size(12.0)
                                .color(pal.text_muted),
                            );
                            ui.add_space(8.0);
                            if ui
                                .add(pill_btn(
                                    RichText::new(tr.t("Enviar archivos", "Send files"))
                                        .strong()
                                        .color(pal.on_primary),
                                    pal.primary,
                                ))
                                .clicked()
                            {
                                nav.push(UiNav::Go(Route::TransferSend));
                            }
                        });
                    });
                    ui.vertical(|ui| {
                        ui.set_width(card_w);
                        draw_card_box(ui, pal, Some(pal.secondary), 14, |ui| {
                            draw_casilla(ui, 42.0, pal.secondary, CasillaIcon::Download);
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(tr.t("Recibir", "Receive"))
                                    .font(heading_font(15.0))
                                    .strong()
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new(tr.t(
                                    "Recibe archivos en Descargas/DiskPulse.",
                                    "Save incoming files into Downloads/DiskPulse.",
                                ))
                                .size(12.0)
                                .color(pal.text_muted),
                            );
                            ui.add_space(8.0);
                            if ui
                                .add(pill_btn(
                                    RichText::new(tr.t("Recibir archivos", "Receive files"))
                                        .strong()
                                        .color(pal.on_secondary_container),
                                    pal.secondary_container,
                                ))
                                .clicked()
                            {
                                self.local_ip = android_bridge::local_wifi_ip();
                                nav.push(UiNav::Go(Route::TransferReceive));
                            }
                        });
                    });
                });

                ui.add_space(14.0);
                ui.label(
                    RichText::new(tr.t("Cómo funciona", "How it works"))
                        .font(heading_font(15.0))
                        .strong()
                        .color(pal.text),
                );
                ui.add_space(6.0);
                for (icon, txt) in [
                    (
                        CasillaIcon::Swap,
                        tr.t(
                            "1. Misma red Wi-Fi: abre «Recibir» en un teléfono para ver su IP y puerto.",
                            "1. Same Wi-Fi: open Receive on one device to view its IP & port.",
                        ),
                    ),
                    (
                        CasillaIcon::Phone,
                        tr.t(
                            "2. En el otro dispositivo, introduce la dirección IP:puerto y pulsa Enviar.",
                            "2. On the sender device, enter IP:port and tap Send.",
                        ),
                    ),
                    (
                        CasillaIcon::Check,
                        tr.t(
                            "3. Se guarda directo en Descargas/DiskPulse sin servidores externos.",
                            "3. Files go straight into Downloads/DiskPulse without third-party servers.",
                        ),
                    ),
                ] {
                    draw_card_box(ui, pal, None, 12, |ui| {
                        ui.horizontal(|ui| {
                            draw_casilla(ui, 36.0, pal.primary, icon);
                            ui.add_space(8.0);
                            let tw = ui.available_width().max(80.0);
                            ui.vertical(|ui| {
                                ui.set_width(tw);
                                ui.add(
                                    egui::Label::new(RichText::new(txt).size(12.5).color(pal.text))
                                        .wrap(),
                                );
                            });
                        });
                    });
                    ui.add_space(6.0);
                }
            });
    }

    pub fn show_send(&mut self, ui: &mut egui::Ui, pal: &Palette, tr: &Tr, nav: &mut Vec<UiNav>) {
        self.poll();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.add(outline_pill_btn(format!("← {}", tr.back()), pal)).clicked() {
                    nav.push(UiNav::Back);
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(tr.t("Enviar archivos", "Send files"))
                            .font(heading_font(19.0))
                            .strong()
                            .color(pal.text),
                    )
                    .wrap(),
                );
            });
            ui.add_space(10.0);
            draw_card_box(ui, pal, None, 14, |ui| {
                ui.label(
                    RichText::new(tr.t("Dirección del receptor (IP:puerto)", "Receiver address (IP:port)"))
                        .size(13.0)
                        .color(pal.text_muted),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.target_addr)
                        .hint_text("192.168.1.45:39481")
                        .desired_width(ui.available_width()),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(tr.t("Agregar ruta de archivo", "Add file path"))
                        .size(13.0)
                        .color(pal.text_muted),
                );
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 90.0).max(120.0);
                    ui.add(egui::TextEdit::singleline(&mut self.manual_path).desired_width(w));
                    if ui
                        .add(pill_btn(
                            RichText::new("+").strong().color(pal.on_primary),
                            pal.primary,
                        ))
                        .clicked()
                        && !self.manual_path.trim().is_empty()
                    {
                        let p = PathBuf::from(self.manual_path.trim());
                        if p.is_file() {
                            self.selected_files.push(p);
                            self.manual_path.clear();
                        } else {
                            self.status = "Archivo no encontrado".to_string();
                        }
                    }
                });
                #[cfg(not(target_os = "android"))]
                if ui
                    .add(outline_pill_btn(tr.t("Elegir archivo...", "Pick file..."), pal))
                    .clicked()
                    && let Some(files) = rfd::FileDialog::new().pick_files()
                {
                    self.selected_files.extend(files);
                }
            });

            ui.add_space(10.0);
            let mut remove_idx = None;
            for (idx, p) in self.selected_files.iter().enumerate() {
                let sz = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                draw_card_box(ui, pal, None, 10, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} ({})",
                                p.file_name().unwrap_or_default().to_string_lossy(),
                                format_bytes(sz)
                            ))
                            .color(pal.text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(outline_pill_btn("X", pal)).clicked() {
                                remove_idx = Some(idx);
                            }
                        });
                    });
                });
                ui.add_space(4.0);
            }
            if let Some(idx) = remove_idx {
                self.selected_files.remove(idx);
            }

            ui.add_space(8.0);
            if self.working {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(tr.t("Enviando…", "Sending...")).color(pal.text));
                });
            } else if !self.selected_files.is_empty()
                && !self.target_addr.trim().is_empty()
                && ui
                    .add(pill_btn(
                        RichText::new(tr.t("Conectar y enviar", "Connect & send"))
                            .strong()
                            .color(pal.on_primary),
                        pal.primary,
                    ))
                    .clicked()
            {
                let addr = self.target_addr.clone();
                let files = self.selected_files.clone();
                let (tx, rx) = mpsc::channel();
                self.working = true;
                self.rx = Some(rx);
                let ctx_c = ui.ctx().clone();
                std::thread::spawn(move || {
                    let res = send_files_lan(&addr, &files, |_, _, _| {})
                        .map(|n| format!("Envío completado ({n} archivos)"));
                    let _ = tx.send(res);
                    ctx_c.request_repaint();
                });
            }

            if !self.status.is_empty() {
                ui.add_space(8.0);
                egui::Frame::new()
                    .fill(pal.surface_high)
                    .stroke(Stroke::new(1.0, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&self.status).color(pal.text));
                    });
            }
        });
    }

    pub fn show_receive(&mut self, ui: &mut egui::Ui, pal: &Palette, tr: &Tr, nav: &mut Vec<UiNav>) {
        self.poll();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.add(outline_pill_btn(format!("← {}", tr.back()), pal)).clicked() {
                    if let Some(c) = &self.cancel {
                        c.store(true, Ordering::Relaxed);
                    }
                    nav.push(UiNav::Back);
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(tr.t("Recibir archivos", "Receive files"))
                            .font(heading_font(19.0))
                            .strong()
                            .color(pal.text),
                    )
                    .wrap(),
                );
            });
            ui.add_space(10.0);

            let ip_txt = if self.local_ip.is_empty() {
                "0.0.0.0".to_string()
            } else {
                self.local_ip.clone()
            };
            let code = format!("{ip_txt}:{}", self.port);

            draw_tarjeta_hero(ui, pal, 18, |ui| {
                ui.label(
                    RichText::new(tr.t("Código de conexión Wi-Fi", "Wi-Fi connection code"))
                        .size(13.0)
                        .color(pal.text_muted),
                );
                ui.label(
                    RichText::new(&code)
                        .font(heading_font(24.0))
                        .strong()
                        .color(pal.primary),
                );
                ui.label(
                    RichText::new(tr.t(
                        "Guardado automático en Descargas/DiskPulse",
                        "Auto-saved to Downloads/DiskPulse",
                    ))
                    .size(12.0)
                    .color(pal.text_muted),
                );
            });
            ui.add_space(12.0);

            if self.working {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new(tr.t("Esperando conexión en la red…", "Waiting for sender..."))
                            .color(pal.text),
                    );
                    if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked()
                        && let Some(c) = &self.cancel
                    {
                        c.store(true, Ordering::Relaxed);
                    }
                });
            } else if ui
                .add(pill_btn(
                    RichText::new(tr.t("Escuchar y recibir", "Listen & receive"))
                        .strong()
                        .color(pal.on_primary),
                    pal.primary,
                ))
                .clicked()
            {
                self.local_ip = android_bridge::local_wifi_ip();
                let save_dir = android_bridge::downloads_dir().join("DiskPulse");
                let port = self.port;
                let cancel = Arc::new(AtomicBool::new(false));
                let (tx, rx) = mpsc::channel();
                self.cancel = Some(cancel.clone());
                self.rx = Some(rx);
                self.working = true;
                let ctx_c = ui.ctx().clone();
                std::thread::spawn(move || {
                    let res = receive_files_lan(port, &save_dir, cancel, |_| {})
                        .map(|n| format!("Recibidos {n} archivo(s) en {}", save_dir.display()));
                    let _ = tx.send(res);
                    ctx_c.request_repaint();
                });
            }

            if !self.status.is_empty() {
                ui.add_space(10.0);
                draw_card_box(ui, pal, None, 12, |ui| {
                    ui.label(RichText::new(&self.status).color(pal.text));
                });
            }
        });
    }
}
