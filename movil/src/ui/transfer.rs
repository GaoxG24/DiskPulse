use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

use egui::{CornerRadius, Margin, RichText, Sense, Stroke};

use crate::core::format_bytes;
use crate::core::transfer::{
    LOCALSEND_PORT, LanEvent, LanNode, LanPeer, TransferProgress, local_device_alias,
    send_files_smart, start_lan_node,
};
use crate::i18n::Tr;
use crate::platform::android_bridge;
use crate::theme::{
    CasillaIcon, Palette, draw_badge, draw_barra, draw_card_box, draw_casilla, draw_tarjeta_hero,
    heading_font, outline_pill_btn, pill_btn,
};
use crate::ui::{Route, UiNav};

pub struct TransferState {
    pub local_ip: String,
    pub device_model: String,
    pub port: u16,
    pub target_addr: String,
    pub target_protocol: Option<String>,
    pub manual_path: String,
    pub selected_files: Vec<PathBuf>,
    pub peers: Vec<LanPeer>,
    pub selected_peer_fp: Option<String>,
    pub receiving: bool,
    pub sending: bool,
    pub send_progress: Option<TransferProgress>,
    pub received_files: Vec<(String, u64, PathBuf)>,
    pub status: String,

    node: Option<Arc<LanNode>>,
    ev_rx: Option<Receiver<LanEvent>>,
    send_rx: Option<Receiver<Result<usize, String>>>,
    prog_rx: Option<Receiver<TransferProgress>>,
}

impl Default for TransferState {
    fn default() -> Self {
        Self {
            local_ip: String::new(),
            device_model: String::new(),
            port: LOCALSEND_PORT,
            target_addr: String::new(),
            target_protocol: None,
            manual_path: String::new(),
            selected_files: Vec::new(),
            peers: Vec::new(),
            selected_peer_fp: None,
            receiving: false,
            sending: false,
            send_progress: None,
            received_files: Vec::new(),
            status: String::new(),
            node: None,
            ev_rx: None,
            send_rx: None,
            prog_rx: None,
        }
    }
}

impl Drop for TransferState {
    fn drop(&mut self) {
        android_bridge::set_multicast_lock(false);
        if let Some(n) = &self.node {
            n.stop();
        }
    }
}

impl TransferState {
    fn ensure_node(&mut self, ctx: &egui::Context) {
        if self.node.is_some() {
            return;
        }
        if self.local_ip.is_empty() {
            self.local_ip = android_bridge::local_wifi_ip();
        }
        if self.device_model.is_empty() {
            self.device_model = android_bridge::device_model_name();
        }
        android_bridge::set_multicast_lock(true);
        let save_dir = android_bridge::downloads_dir().join("DiskPulse");
        let (tx, rx) = mpsc::channel();
        let ctx_c = ctx.clone();
        let node = start_lan_node(self.device_model.clone(), save_dir, move |ev| {
            let _ = tx.send(ev);
            ctx_c.request_repaint();
        });
        self.port = node
            .listening_port
            .load(std::sync::atomic::Ordering::Relaxed);
        self.node = Some(node);
        self.ev_rx = Some(rx);
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        for p in android_bridge::take_picked_shred_paths() {
            if p.is_file() && !self.selected_files.contains(&p) {
                self.selected_files.push(p);
            }
        }

        if let Some(rx) = &self.ev_rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    LanEvent::ListeningPort(p) => self.port = p,
                    LanEvent::ReceivedFile { name, bytes, path } => {
                        self.status = format!("Recibido: {name} ({})", format_bytes(bytes));
                        self.received_files.insert(0, (name, bytes, path));
                        if self.received_files.len() > 30 {
                            self.received_files.truncate(30);
                        }
                    }
                    LanEvent::Info(s) => self.status = s,
                    LanEvent::Error(e) => self.status = format!("Error: {e}"),
                }
            }
        }

        if let Some(node) = &self.node
            && let Ok(guard) = node.peers.lock()
        {
            self.peers = guard.clone();
        }

        if let Some(rx) = &self.prog_rx {
            while let Ok(p) = rx.try_recv() {
                self.send_progress = Some(p);
            }
        }

        if let Some(rx) = &self.send_rx
            && let Ok(res) = rx.try_recv()
        {
            self.sending = false;
            self.send_rx = None;
            self.prog_rx = None;
            self.send_progress = None;
            self.status = match res {
                Ok(n) => format!("Envío completado ({n} archivo(s))"),
                Err(e) => format!("Error: {e}"),
            };
            let _ = ctx;
        }
    }

    pub fn show_overview(&mut self, ui: &mut egui::Ui, pal: &Palette, tr: &Tr, nav: &mut Vec<UiNav>) {
        self.ensure_node(ui.ctx());
        self.poll(ui.ctx());

        egui::ScrollArea::vertical()
            .id_salt("xfer_overview_scroll")
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(tr.nav_transfer())
                            .font(heading_font(22.0))
                            .strong()
                            .color(pal.text),
                    );
                    draw_badge(
                        ui,
                        "LocalSend + Wi-Fi",
                        pal.tertiary_container,
                        pal.on_tertiary_container,
                    );
                });
                ui.add_space(10.0);

                draw_tarjeta_hero(ui, pal, 18, |ui| {
                    ui.label(
                        RichText::new(tr.t("Transferir archivos por Wi-Fi", "Share files over Wi-Fi"))
                            .font(heading_font(17.5))
                            .strong()
                            .color(pal.text),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(tr.t(
                                "Compatible con DiskPulse (Android, Linux, Windows) y LocalSend v2 en la misma red.",
                                "Compatible with DiskPulse (Android, Linux, Windows) and LocalSend v2 on the same LAN.",
                            ))
                            .size(12.5)
                            .color(pal.text_muted),
                        )
                        .wrap(),
                    );
                });

                ui.add_space(14.0);
                let card_w = ((ui.available_width() - 12.0) * 0.5).max(145.0);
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
                            ui.add(
                                egui::Label::new(
                                    RichText::new(tr.t(
                                        "Detecta PC o móviles cercanos y envía archivos.",
                                        "Discover nearby PCs or phones and send files.",
                                    ))
                                    .size(12.0)
                                    .color(pal.text_muted),
                                )
                                .wrap(),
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
                                if let Some(n) = &self.node {
                                    n.set_receive_enabled(false, None);
                                    n.trigger_scan();
                                }
                                self.receiving = false;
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
                            ui.add(
                                egui::Label::new(
                                    RichText::new(tr.t(
                                        "Guarda en Descargas/DiskPulse automáticamente.",
                                        "Auto-save incoming files in Downloads/DiskPulse.",
                                    ))
                                    .size(12.0)
                                    .color(pal.text_muted),
                                )
                                .wrap(),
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
                                let save_dir = android_bridge::downloads_dir().join("DiskPulse");
                                if let Some(n) = &self.node {
                                    n.set_receive_enabled(true, Some(save_dir));
                                }
                                self.receiving = true;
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
                            "1. Misma red Wi-Fi: abre Recibir en DiskPulse o abre LocalSend en PC/móvil.",
                            "1. Same Wi-Fi: open Receive in DiskPulse or open LocalSend on another device.",
                        ),
                    ),
                    (
                        CasillaIcon::Phone,
                        tr.t(
                            "2. Los dispositivos cercanos aparecen solos en Enviar (o usa su IP:puerto).",
                            "2. Nearby devices appear automatically under Send (or enter IP:port manually).",
                        ),
                    ),
                    (
                        CasillaIcon::Check,
                        tr.t(
                            "3. Todo se guarda en Descargas/DiskPulse cifrado por TLS sin pasar por internet.",
                            "3. Everything saves straight to Downloads/DiskPulse over encrypted local TLS.",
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
        self.ensure_node(ui.ctx());
        self.poll(ui.ctx());

        egui::ScrollArea::vertical()
            .id_salt("xfer_send_scroll")
            .auto_shrink([false; 2])
            .show(ui, |ui| {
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

                // Equipos descubiertos automáticamente en LAN (DiskPulse + LocalSend)
                draw_card_box(ui, pal, None, 14, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr.t("Equipos cercanos", "Nearby devices"))
                                .font(heading_font(14.5))
                                .strong()
                                .color(pal.text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(outline_pill_btn(tr.t("Buscar", "Scan"), pal))
                                .clicked()
                                && let Some(n) = &self.node
                            {
                                n.trigger_scan();
                            }
                        });
                    });
                    ui.add_space(6.0);

                    if self.peers.is_empty() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr.t(
                                    "Buscando equipos con DiskPulse o LocalSend en tu Wi-Fi…",
                                    "Scanning Wi-Fi for DiskPulse or LocalSend devices...",
                                ))
                                .size(12.0)
                                .color(pal.text_muted),
                            )
                            .wrap(),
                        );
                    } else {
                        for peer in &self.peers {
                            let is_sel = self.selected_peer_fp.as_deref() == Some(&peer.fingerprint)
                                && self.target_addr == format!("{}:{}", peer.ip, peer.port);
                            let tint = if is_sel { Some(pal.primary) } else { None };
                            let resp = draw_card_box(ui, pal, tint, 10, |ui| {
                                ui.horizontal(|ui| {
                                    let icon = if peer.device_type == "mobile" {
                                        CasillaIcon::Phone
                                    } else {
                                        CasillaIcon::Apps
                                    };
                                    draw_casilla(ui, 34.0, pal.primary, icon);
                                    ui.add_space(8.0);
                                    let tw = ui.available_width().max(80.0);
                                    ui.vertical(|ui| {
                                        ui.set_width(tw);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&peer.alias)
                                                    .size(13.5)
                                                    .strong()
                                                    .color(pal.text),
                                            )
                                            .truncate(),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(format!(
                                                    "{}:{} · {}",
                                                    peer.ip,
                                                    peer.port,
                                                    peer.protocol.to_ascii_uppercase()
                                                ))
                                                .size(11.5)
                                                .color(pal.text_muted),
                                            )
                                            .truncate(),
                                        );
                                    });
                                });
                            });
                            if resp.interact(Sense::click()).clicked() {
                                self.selected_peer_fp = Some(peer.fingerprint.clone());
                                self.target_addr = format!("{}:{}", peer.ip, peer.port);
                                self.target_protocol = Some(peer.protocol.clone());
                            }
                            ui.add_space(5.0);
                        }
                    }

                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(tr.t("O dirección manual (IP:puerto)", "Or manual address (IP:port)"))
                            .size(12.5)
                            .color(pal.text_muted),
                    );
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut self.target_addr)
                            .hint_text(format!("192.168.1.45:{LOCALSEND_PORT}"))
                            .desired_width(ui.available_width()),
                    );
                    if te.changed() {
                        self.selected_peer_fp = None;
                        self.target_protocol = None;
                    }
                });

                ui.add_space(10.0);
                draw_card_box(ui, pal, None, 14, |ui| {
                    ui.label(
                        RichText::new(tr.t("Archivos a enviar", "Files to send"))
                            .font(heading_font(14.5))
                            .strong()
                            .color(pal.text),
                    );
                    ui.add_space(6.0);
                    #[cfg(target_os = "android")]
                    if ui
                        .add(pill_btn(
                            RichText::new(tr.t("Elegir archivos…", "Pick files..."))
                                .strong()
                                .color(pal.on_primary),
                            pal.primary,
                        ))
                        .clicked()
                    {
                        android_bridge::launch_pick_files_for_shred();
                    }
                    #[cfg(not(target_os = "android"))]
                    if ui
                        .add(outline_pill_btn(tr.t("Elegir archivo…", "Pick file..."), pal))
                        .clicked()
                        && let Some(files) = rfd::FileDialog::new().pick_files()
                    {
                        for p in files {
                            if !self.selected_files.contains(&p) {
                                self.selected_files.push(p);
                            }
                        }
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 62.0).max(110.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.manual_path)
                                .hint_text("/storage/emulated/0/...")
                                .desired_width(w),
                        );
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
                                if !self.selected_files.contains(&p) {
                                    self.selected_files.push(p);
                                }
                                self.manual_path.clear();
                            } else {
                                self.status = tr
                                    .t("Archivo no encontrado", "File not found")
                                    .to_string();
                            }
                        }
                    });
                });

                ui.add_space(8.0);
                let mut remove_idx = None;
                for (idx, p) in self.selected_files.iter().enumerate() {
                    let sz = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                    draw_card_box(ui, pal, None, 10, |ui| {
                        ui.horizontal(|ui| {
                            let tw = (ui.available_width() - 48.0).max(80.0);
                            ui.vertical(|ui| {
                                ui.set_width(tw);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "{} ({})",
                                            p.file_name().unwrap_or_default().to_string_lossy(),
                                            format_bytes(sz)
                                        ))
                                        .size(12.5)
                                        .color(pal.text),
                                    )
                                    .truncate(),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add(outline_pill_btn("×", pal)).clicked() {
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
                if self.sending {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        let label = if let Some(p) = &self.send_progress {
                            format!(
                                "{} ({}/{}) · {} / {}",
                                p.current_name,
                                p.done_files + 1,
                                p.total_files,
                                format_bytes(p.sent_bytes),
                                format_bytes(p.total_bytes),
                            )
                        } else {
                            tr.t("Conectando y enviando…", "Connecting & sending...")
                                .to_string()
                        };
                        ui.add(egui::Label::new(RichText::new(label).color(pal.text)).wrap());
                    });
                    if let Some(p) = &self.send_progress {
                        let frac = if p.total_bytes > 0 {
                            (p.sent_bytes as f32 / p.total_bytes as f32).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        ui.add_space(4.0);
                        draw_barra(ui, frac, pal.primary, 6.0, pal);
                    }
                } else if !self.selected_files.is_empty()
                    && !self.target_addr.trim().is_empty()
                    && ui
                        .add(pill_btn(
                            RichText::new(tr.t("Enviar ahora", "Send now"))
                                .strong()
                                .color(pal.on_primary),
                            pal.primary,
                        ))
                        .clicked()
                {
                    let addr = self.target_addr.clone();
                    let proto = self.target_protocol.clone();
                    let model = self.device_model.clone();
                    let local_port = self.port;
                    let files = self.selected_files.clone();
                    let (tx, rx) = mpsc::channel();
                    let (ptx, prx) = mpsc::channel();
                    self.sending = true;
                    self.send_progress = None;
                    self.send_rx = Some(rx);
                    self.prog_rx = Some(prx);
                    let ctx_c = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let res = send_files_smart(
                            &addr,
                            proto.as_deref(),
                            &model,
                            local_port,
                            &files,
                            |prog| {
                                let _ = ptx.send(prog);
                                ctx_c.request_repaint();
                            },
                        );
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
                            ui.add(egui::Label::new(RichText::new(&self.status).color(pal.text)).wrap());
                        });
                }
            });
    }

    pub fn show_receive(&mut self, ui: &mut egui::Ui, pal: &Palette, tr: &Tr, nav: &mut Vec<UiNav>) {
        self.ensure_node(ui.ctx());
        self.poll(ui.ctx());

        egui::ScrollArea::vertical()
            .id_salt("xfer_recv_scroll")
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.add(outline_pill_btn(format!("← {}", tr.back()), pal)).clicked() {
                        if let Some(n) = &self.node {
                            n.set_receive_enabled(false, None);
                        }
                        self.receiving = false;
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
                let alias = local_device_alias(&self.device_model);

                draw_tarjeta_hero(ui, pal, 18, |ui| {
                    ui.label(
                        RichText::new(tr.t("Visible en Wi-Fi como", "Visible on Wi-Fi as"))
                            .size(12.5)
                            .color(pal.text_muted),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&alias)
                                .font(heading_font(18.0))
                                .strong()
                                .color(pal.text),
                        )
                        .wrap(),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(&code)
                            .font(heading_font(22.0))
                            .strong()
                            .color(pal.primary),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(tr.t(
                                "Guardado automático en Descargas/DiskPulse (LocalSend v2 HTTPS + DiskPulse)",
                                "Auto-saved to Downloads/DiskPulse (LocalSend v2 HTTPS + DiskPulse)",
                            ))
                            .size(12.0)
                            .color(pal.text_muted),
                        )
                        .wrap(),
                    );
                });
                ui.add_space(12.0);

                if self.receiving {
                    ui.horizontal_wrapped(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(tr.t("Escuchando en la red Wi-Fi…", "Listening on local Wi-Fi..."))
                                .color(pal.text),
                        );
                        if ui.add(outline_pill_btn(tr.t("Pausar", "Pause"), pal)).clicked() {
                            if let Some(n) = &self.node {
                                n.set_receive_enabled(false, None);
                            }
                            self.receiving = false;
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
                    if let Some(n) = &self.node {
                        n.set_receive_enabled(true, Some(save_dir));
                    }
                    self.receiving = true;
                }

                if !self.received_files.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(tr.t("Archivos recibidos", "Received files"))
                            .font(heading_font(14.5))
                            .strong()
                            .color(pal.text),
                    );
                    ui.add_space(6.0);
                    for (name, bytes, path) in &self.received_files {
                        draw_card_box(ui, pal, None, 10, |ui| {
                            ui.horizontal(|ui| {
                                let tw = (ui.available_width() - 78.0).max(80.0);
                                ui.vertical(|ui| {
                                    ui.set_width(tw);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(name).size(13.0).strong().color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                    ui.label(
                                        RichText::new(format_bytes(*bytes))
                                            .size(11.5)
                                            .color(pal.text_muted),
                                    );
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.add(outline_pill_btn(tr.open(), pal)).clicked() {
                                        let _ = android_bridge::open_file(path);
                                    }
                                });
                            });
                        });
                        ui.add_space(4.0);
                    }
                } else if !self.status.is_empty() {
                    ui.add_space(10.0);
                    draw_card_box(ui, pal, None, 12, |ui| {
                        ui.add(egui::Label::new(RichText::new(&self.status).color(pal.text)).wrap());
                    });
                }
            });
    }
}
