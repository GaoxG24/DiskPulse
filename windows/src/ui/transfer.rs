use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver};

use egui::{CornerRadius, Margin, RichText, Sense, Stroke};

use crate::i18n::{Lang, Tr};
use crate::platform::actions;
use crate::theme::{
    CasillaIcon, Palette, draw_bar, draw_card, draw_casilla, draw_pill, draw_tarjeta_hero,
    heading_font, outline_button, solid_button,
};
use crate::transfer::{
    LOCALSEND_PORT, LanEvent, LanNode, LanPeer, TransferProgress, desktop_device_model,
    desktop_downloads_dir, local_device_alias, local_lan_ip, send_files_smart, start_lan_node,
};
use crate::ui::AppCommand;
use crate::utils::format_bytes;

pub struct TransferState {
    pub local_ip: String,
    pub device_model: String,
    pub port: u16,
    pub save_dir: PathBuf,
    pub target_addr: String,
    pub target_protocol: Option<String>,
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
            save_dir: desktop_downloads_dir().join("DiskPulse"),
            target_addr: String::new(),
            target_protocol: None,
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
        if let Some(n) = &self.node {
            n.stop();
        }
    }
}

impl TransferState {
    pub fn queue_files(&mut self, files: Vec<PathBuf>) {
        for p in files {
            if p.is_file() && !self.selected_files.contains(&p) {
                self.selected_files.push(p);
            }
        }
    }

    pub fn activate_receive(&mut self, ctx: &egui::Context) {
        self.ensure_node(ctx);
        if let Some(n) = &self.node {
            n.set_receive_enabled(true, Some(self.save_dir.clone()));
            self.receiving = true;
        }
    }

    fn ensure_node(&mut self, ctx: &egui::Context) {
        if self.node.is_some() {
            return;
        }
        if self.local_ip.is_empty() {
            self.local_ip = local_lan_ip();
        }
        if self.device_model.is_empty() {
            self.device_model = desktop_device_model();
        }
        let (tx, rx) = mpsc::channel();
        let ctx_c = ctx.clone();
        let node = start_lan_node(self.device_model.clone(), self.save_dir.clone(), move |ev| {
            let _ = tx.send(ev);
            ctx_c.request_repaint();
        });
        self.port = node.listening_port.load(Ordering::Relaxed);
        self.node = Some(node);
        self.ev_rx = Some(rx);
    }

    pub fn poll(&mut self, ctx: &egui::Context, cmds: &mut Vec<AppCommand>) {
        // Support drag-and-drop files onto the DiskPulse window
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|df| df.path().to_path_buf())
                .filter(|p| p.is_file())
                .collect()
        });
        if !dropped.is_empty() {
            self.queue_files(dropped);
        }

        if let Some(rx) = &self.ev_rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    LanEvent::ListeningPort(p) => self.port = p,
                    LanEvent::ReceivedFile { name, bytes, path } => {
                        let msg = format!("Recibido: {name} ({})", format_bytes(bytes));
                        self.status = msg.clone();
                        cmds.push(AppCommand::SetStatus(msg));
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
            let msg = match res {
                Ok(n) => format!("Envío completado ({n} archivo(s))"),
                Err(e) => format!("Error: {e}"),
            };
            self.status = msg.clone();
            cmds.push(AppCommand::SetStatus(msg));
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, tr: &Tr, palette: Palette, cmds: &mut Vec<AppCommand>) {
        self.ensure_node(ui.ctx());
        self.poll(ui.ctx(), cmds);

        draw_tarjeta_hero(ui, palette, 14, |ui| {
            ui.horizontal(|ui| {
                draw_casilla(ui, 42.0, palette.accent_bright, CasillaIcon::Swap);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(tr.tab_transfer())
                                .font(heading_font(18.0))
                                .strong()
                                .color(palette.text),
                        );
                        draw_pill(
                            ui,
                            "LocalSend v2 + Wi-Fi",
                            palette.surface,
                            palette.accent_bright,
                        );
                    });
                    ui.label(
                        RichText::new(match tr.lang {
                            Lang::Es => {
                                "Envía y recibe archivos entre Android, Linux, Windows o LocalSend sin cables ni nube."
                            }
                            Lang::En => {
                                "Send and receive files across Android, Linux, Windows or LocalSend over local Wi-Fi."
                            }
                        })
                        .size(12.5)
                        .color(palette.text_muted),
                    );
                });
            });
        });

        ui.add_space(8.0);

        let avail = ui.available_width().max(260.0);
        let wide = avail >= 760.0;

        egui::ScrollArea::vertical()
            .id_salt("desktop_transfer_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if wide {
                    let col_w = ((avail - 12.0) * 0.5).max(320.0);
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            self.show_send_panel(ui, col_w, tr, palette);
                        });
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            self.show_receive_panel(ui, col_w, tr, palette);
                        });
                    });
                } else {
                    self.show_send_panel(ui, avail, tr, palette);
                    ui.add_space(10.0);
                    self.show_receive_panel(ui, avail, tr, palette);
                }
            });
    }

    fn show_send_panel(&mut self, ui: &mut egui::Ui, width: f32, tr: &Tr, palette: Palette) {
        draw_card(ui, width, 14, palette, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(match tr.lang {
                        Lang::Es => "Enviar archivos (Wi-Fi)",
                        Lang::En => "Send files (Wi-Fi)",
                    })
                    .font(heading_font(15.5))
                    .strong()
                    .color(palette.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(outline_button(match tr.lang {
                            Lang::Es => "Buscar equipos",
                            Lang::En => "Scan peers",
                        }))
                        .clicked()
                        && let Some(n) = &self.node
                    {
                        n.trigger_scan();
                    }
                });
            });
            ui.add_space(6.0);

            if self.peers.is_empty() {
                ui.label(
                    RichText::new(match tr.lang {
                        Lang::Es => "Buscando equipos con DiskPulse o LocalSend en tu red local...",
                        Lang::En => "Searching LAN for DiskPulse or LocalSend devices...",
                    })
                    .size(12.0)
                    .color(palette.text_muted),
                );
            } else {
                for peer in &self.peers {
                    let is_sel = self.selected_peer_fp.as_deref() == Some(&peer.fingerprint)
                        && self.target_addr == format!("{}:{}", peer.ip, peer.port);
                    let bg = if is_sel {
                        palette.row_selected
                    } else {
                        palette.surface_alt
                    };
                    let resp = egui::Frame::new()
                        .fill(bg)
                        .stroke(Stroke::new(
                            1.0,
                            if is_sel { palette.accent } else { palette.border },
                        ))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width() - 4.0).max(160.0));
                            ui.horizontal(|ui| {
                                draw_casilla(ui, 30.0, palette.accent, CasillaIcon::Apps);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&peer.alias)
                                            .strong()
                                            .size(13.0)
                                            .color(palette.text),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{}:{} · {} · {}",
                                            peer.ip,
                                            peer.port,
                                            peer.protocol.to_ascii_uppercase(),
                                            peer.device_type
                                        ))
                                        .size(11.0)
                                        .color(palette.text_muted),
                                    );
                                });
                            });
                        })
                        .response;
                    if resp.interact(Sense::click()).clicked() {
                        self.selected_peer_fp = Some(peer.fingerprint.clone());
                        self.target_addr = format!("{}:{}", peer.ip, peer.port);
                        self.target_protocol = Some(peer.protocol.clone());
                    }
                    ui.add_space(4.0);
                }
            }

            ui.add_space(8.0);
            ui.label(
                RichText::new(match tr.lang {
                    Lang::Es => "Dirección destino (IP:puerto):",
                    Lang::En => "Target address (IP:port):",
                })
                .size(12.0)
                .color(palette.text_muted),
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

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(solid_button(
                        RichText::new(match tr.lang {
                            Lang::Es => "Elegir archivos...",
                            Lang::En => "Pick files...",
                        })
                        .strong()
                        .color(egui::Color32::WHITE),
                        palette.accent,
                    ))
                    .clicked()
                    && let Some(files) = rfd::FileDialog::new().pick_files()
                {
                    self.queue_files(files);
                }
                if !self.selected_files.is_empty()
                    && ui.add(outline_button(tr.select_none())).clicked()
                {
                    self.selected_files.clear();
                }
                ui.label(
                    RichText::new(match tr.lang {
                        Lang::Es => "(o arrastra archivos aquí)",
                        Lang::En => "(or drop files onto window)",
                    })
                    .size(11.5)
                    .color(palette.text_muted),
                );
            });

            if !self.selected_files.is_empty() {
                ui.add_space(6.0);
                let mut rm = None;
                for (idx, p) in self.selected_files.iter().enumerate() {
                    let sz = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "{} ({})",
                                    p.file_name().unwrap_or_default().to_string_lossy(),
                                    format_bytes(sz)
                                ))
                                .size(12.0),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                rm = Some(idx);
                            }
                        });
                    });
                }
                if let Some(i) = rm {
                    self.selected_files.remove(i);
                }
            }

            ui.add_space(10.0);
            if self.sending {
                ui.horizontal(|ui| {
                    ui.spinner();
                    if let Some(p) = &self.send_progress {
                        ui.label(format!(
                            "{} ({}/{}) · {} / {}",
                            p.current_name,
                            p.done_files + 1,
                            p.total_files,
                            format_bytes(p.sent_bytes),
                            format_bytes(p.total_bytes),
                        ));
                    } else {
                        ui.label("Conectando y enviando...");
                    }
                });
                if let Some(p) = &self.send_progress {
                    let frac = if p.total_bytes > 0 {
                        (p.sent_bytes as f32 / p.total_bytes as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    draw_bar(ui, frac, ui.available_width(), 8.0, palette.accent_bright, palette, None);
                }
            } else if !self.selected_files.is_empty()
                && !self.target_addr.trim().is_empty()
                && ui
                    .add(solid_button(
                        RichText::new(match tr.lang {
                            Lang::Es => "Enviar ahora",
                            Lang::En => "Send now",
                        })
                        .strong()
                        .color(egui::Color32::WHITE),
                        palette.success,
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
                ui.add_space(6.0);
                ui.label(RichText::new(&self.status).size(12.0).color(palette.accent));
            }
        });
    }

    fn show_receive_panel(&mut self, ui: &mut egui::Ui, width: f32, tr: &Tr, palette: Palette) {
        draw_card(ui, width, 14, palette, |ui| {
            ui.label(
                RichText::new(match tr.lang {
                    Lang::Es => "Recibir archivos (Wi-Fi)",
                    Lang::En => "Receive files (Wi-Fi)",
                })
                .font(heading_font(15.5))
                .strong()
                .color(palette.text),
            );
            ui.add_space(6.0);

            let alias = local_device_alias(&self.device_model);
            let ip_txt = if self.local_ip.is_empty() {
                "0.0.0.0".to_string()
            } else {
                self.local_ip.clone()
            };
            egui::Frame::new()
                .fill(palette.surface_alt)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 4.0).max(160.0));
                    ui.label(RichText::new(&alias).strong().size(14.0).color(palette.text));
                    ui.label(
                        RichText::new(format!("{ip_txt}:{}", self.port))
                            .font(heading_font(19.0))
                            .strong()
                            .color(palette.accent_bright),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            match tr.lang {
                                Lang::Es => "Guardar en",
                                Lang::En => "Save folder",
                            },
                            self.save_dir.display()
                        ))
                        .size(11.5)
                        .color(palette.text_muted),
                    );
                });

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if self.receiving {
                    ui.spinner();
                    if ui
                        .add(solid_button(
                            RichText::new(match tr.lang {
                                Lang::Es => "Pausar recepción",
                                Lang::En => "Pause receiving",
                            })
                            .strong()
                            .color(egui::Color32::WHITE),
                            palette.warning,
                        ))
                        .clicked()
                    {
                        if let Some(n) = &self.node {
                            n.set_receive_enabled(false, None);
                        }
                        self.receiving = false;
                    }
                } else if ui
                    .add(solid_button(
                        RichText::new(match tr.lang {
                            Lang::Es => "Activar recepción",
                            Lang::En => "Start receiving",
                        })
                        .strong()
                        .color(egui::Color32::WHITE),
                        palette.success,
                    ))
                    .clicked()
                {
                    self.local_ip = local_lan_ip();
                    if let Some(n) = &self.node {
                        n.set_receive_enabled(true, Some(self.save_dir.clone()));
                    }
                    self.receiving = true;
                }

                if ui.add(outline_button(tr.open_folder())).clicked() {
                    let _ = std::fs::create_dir_all(&self.save_dir);
                    let _ = actions::open_location(&self.save_dir);
                }
            });

            if !self.received_files.is_empty() {
                ui.add_space(10.0);
                ui.label(
                    RichText::new(match tr.lang {
                        Lang::Es => "Archivos recibidos en esta sesión:",
                        Lang::En => "Files received in this session:",
                    })
                    .strong()
                    .size(13.0)
                    .color(palette.text),
                );
                ui.add_space(4.0);
                for (name, bytes, path) in &self.received_files {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{name} ({})", format_bytes(*bytes)))
                                    .size(12.0),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(tr.open()).clicked() {
                                let _ = actions::open_item(path);
                            }
                        });
                    });
                }
            }
        });
    }
}
