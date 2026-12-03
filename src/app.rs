use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use egui::{CornerRadius, Margin, RichText, Stroke};

use crate::i18n::{Lang, Tr};
use crate::platform::actions;
use crate::platform::drives::{DriveInfo, default_home_dir, list_drives};
use crate::theme::{Palette, ThemeMode, draw_bar, usage_color};
use crate::ui::AppCommand;
use crate::ui::cleaner::CleanerState;
use crate::ui::disk_analyzer::DiskAnalyzerState;
use crate::ui::duplicates::DuplicatesState;
use crate::ui::empty_folders::EmptyFoldersState;
use crate::ui::overview::show_overview;
use crate::utils::{current_process_ram_bytes, format_bytes};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Overview,
    Analyzer,
    Cleaner,
    Duplicates,
    EmptyFolders,
}

struct PendingDelete {
    paths: Vec<PathBuf>,
    total_bytes: u64,
    to_trash: bool,
    description: String,
}

struct DeleteDone {
    deleted: Vec<PathBuf>,
    freed_bytes: u64,
    errors: usize,
    last_error: Option<String>,
}

pub struct DiskPulseApp {
    pub active_tab: ActiveTab,
    pub lang: Lang,
    pub theme_mode: ThemeMode,
    pub drives: Vec<DriveInfo>,
    pub home_dir: PathBuf,

    pub analyzer: DiskAnalyzerState,
    pub cleaner: CleanerState,
    pub duplicates: DuplicatesState,
    pub empty_folders: EmptyFoldersState,

    status_msg: String,
    ram_bytes: Option<u64>,
    last_ram_check: Instant,
    pending_delete: Option<PendingDelete>,
    deleting: bool,
    delete_rx: Option<Receiver<DeleteDone>>,
    theme_applied: bool,
}

impl DiskPulseApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let home = default_home_dir();
        let drives = list_drives();
        let ram_bytes = current_process_ram_bytes();
        Self {
            active_tab: ActiveTab::Overview,
            lang: Lang::Es,
            theme_mode: ThemeMode::Dark,
            drives,
            home_dir: home.clone(),
            analyzer: DiskAnalyzerState::new(home.clone()),
            cleaner: CleanerState::default(),
            duplicates: DuplicatesState::new(home.clone()),
            empty_folders: EmptyFoldersState::new(home),
            status_msg: "Listo".to_string(),
            ram_bytes,
            last_ram_check: Instant::now(),
            pending_delete: None,
            deleting: false,
            delete_rx: None,
            theme_applied: false,
        }
    }

    fn execute_delete(&mut self, ctx: &egui::Context, req: PendingDelete) {
        self.deleting = true;
        let (tx, rx) = mpsc::channel();
        self.delete_rx = Some(rx);
        let ctx_clone = ctx.clone();

        std::thread::spawn(move || {
            let mut deleted = Vec::with_capacity(req.paths.len());
            let mut freed = 0u64;
            let mut errors = 0usize;
            let mut last_error = None;

            for p in req.paths {
                let sz = std::fs::symlink_metadata(&p).map(|m| m.len()).unwrap_or(0);
                let res = if req.to_trash {
                    actions::move_to_trash(&p)
                } else {
                    actions::delete_permanently(&p)
                };
                match res {
                    Ok(()) => {
                        freed = freed.saturating_add(sz);
                        deleted.push(p);
                    }
                    Err(e) => {
                        errors += 1;
                        last_error = Some(e);
                    }
                }
            }
            let _ = tx.send(DeleteDone {
                deleted,
                freed_bytes: freed,
                errors,
                last_error,
            });
            ctx_clone.request_repaint();
        });
    }

    fn handle_commands(&mut self, ctx: &egui::Context, cmds: Vec<AppCommand>) {
        for cmd in cmds {
            match cmd {
                AppCommand::SwitchToAnalyzerAndScan(path) => {
                    self.active_tab = ActiveTab::Analyzer;
                    self.analyzer.target_path = path.to_string_lossy().to_string();
                    self.analyzer.start_scan(ctx);
                }
                AppCommand::SwitchToCleanerAndScan => {
                    self.active_tab = ActiveTab::Cleaner;
                    self.cleaner.start_scan(ctx);
                }
                AppCommand::SwitchToDuplicatesAndScan(path) => {
                    self.active_tab = ActiveTab::Duplicates;
                    self.duplicates.target_path = path.to_string_lossy().to_string();
                    self.duplicates.start_scan(ctx);
                }
                AppCommand::SwitchToEmptyAndScan(path) => {
                    self.active_tab = ActiveTab::EmptyFolders;
                    self.empty_folders.target_path = path.to_string_lossy().to_string();
                    self.empty_folders.start_scan(ctx);
                }
                AppCommand::PromptDelete {
                    paths,
                    total_bytes,
                    to_trash,
                    description,
                } => {
                    if !paths.is_empty() {
                        self.pending_delete = Some(PendingDelete {
                            paths,
                            total_bytes,
                            to_trash,
                            description,
                        });
                    }
                }
                AppCommand::SetStatus(msg) => {
                    self.status_msg = msg;
                }
            }
        }
    }
}

impl eframe::App for DiskPulseApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.theme_applied {
            Palette::from_mode(self.theme_mode).apply(ctx, self.theme_mode);
            self.theme_applied = true;
        }

        if self.last_ram_check.elapsed() >= Duration::from_millis(1500) {
            self.ram_bytes = current_process_ram_bytes();
            self.last_ram_check = Instant::now();
        }

        if let Some(msg) = self.analyzer.poll() {
            self.status_msg = msg;
        }
        if let Some(msg) = self.cleaner.poll() {
            self.status_msg = msg;
        }
        if let Some(msg) = self.duplicates.poll() {
            self.status_msg = msg;
        }
        if let Some(msg) = self.empty_folders.poll() {
            self.status_msg = msg;
        }

        if let Some(rx) = &self.delete_rx
            && let Ok(done) = rx.try_recv()
        {
            self.deleting = false;
            self.delete_rx = None;
            for p in &done.deleted {
                self.analyzer.notify_deleted_path(p);
            }
            self.cleaner.remove_deleted_paths(&done.deleted);
            self.duplicates.remove_deleted_paths(&done.deleted);
            self.empty_folders.remove_deleted_paths(&done.deleted);
            self.drives = list_drives();

            self.status_msg = if done.errors > 0 {
                format!(
                    "Eliminados: {} | Errores: {} ({})",
                    done.deleted.len(),
                    done.errors,
                    done.last_error.unwrap_or_default()
                )
            } else {
                format!(
                    "Eliminados {} elementos correctamente ({})",
                    done.deleted.len(),
                    format_bytes(done.freed_bytes)
                )
            };
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let palette = Palette::from_mode(self.theme_mode);
        let tr = Tr::new(self.lang);
        let mut cmds = Vec::new();

        // Glary-inspired Top Header + Module Navigation Bar
        egui::Panel::top("top_header")
            .frame(
                egui::Frame::new()
                    .fill(palette.header_bg)
                    .stroke(Stroke::new(1.0, palette.border))
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    // Brand
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("●")
                                    .size(16.0)
                                    .color(palette.accent),
                            );
                            ui.label(
                                RichText::new("DiskPulse")
                                    .size(18.0)
                                    .strong()
                                    .color(palette.text),
                            );
                            ui.label(
                                RichText::new("v0.1")
                                    .size(11.0)
                                    .color(palette.text_muted),
                            );
                        });
                    });

                    ui.add_space(12.0);

                    // Primary Disk Summary Pill in Header (Glary-style quick health bar)
                    if let Some(primary) = self.drives.first()
                        && primary.total_bytes > 0
                    {
                        let frac = primary.used_fraction();
                        let lbl = format!(
                            "{} / {}",
                            format_bytes(primary.used_bytes()),
                            format_bytes(primary.total_bytes)
                        );
                        draw_bar(
                            ui,
                            frac,
                            155.0,
                            18.0,
                            usage_color(frac, palette),
                            palette,
                            Some(&lbl),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(self.lang.label()).clicked() {
                            self.lang = self.lang.toggle();
                        }
                        let theme_lbl = match (self.theme_mode, self.lang) {
                            (ThemeMode::Dark, Lang::Es) => "☀ Claro",
                            (ThemeMode::Dark, Lang::En) => "☀ Light",
                            (ThemeMode::Light, Lang::Es) => "🌙 Oscuro",
                            (ThemeMode::Light, Lang::En) => "🌙 Dark",
                        };
                        if ui.button(theme_lbl).clicked() {
                            self.theme_mode = self.theme_mode.toggle();
                            Palette::from_mode(self.theme_mode).apply(ui.ctx(), self.theme_mode);
                        }
                        if ui.button(tr.refresh()).clicked() {
                            self.drives = list_drives();
                        }
                    });
                });

                ui.add_space(6.0);

                // Glary-style Navigation Tabs
                ui.horizontal_wrapped(|ui| {
                    let mut tab_btn = |tab: ActiveTab, label: &str| {
                        let active = self.active_tab == tab;
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .size(13.5)
                                .strong()
                                .color(if active {
                                    egui::Color32::WHITE
                                } else {
                                    palette.text
                                }),
                        )
                        .fill(if active {
                            palette.accent
                        } else {
                            palette.surface_alt
                        })
                        .stroke(Stroke::new(
                            1.0,
                            if active {
                                palette.accent
                            } else {
                                palette.border
                            },
                        ))
                        .corner_radius(CornerRadius::same(6));
                        if ui.add(btn).clicked() {
                            self.active_tab = tab;
                        }
                    };

                    tab_btn(ActiveTab::Overview, tr.tab_overview());
                    tab_btn(ActiveTab::Analyzer, tr.tab_analyzer());
                    tab_btn(ActiveTab::Cleaner, tr.tab_cleaner());
                    tab_btn(ActiveTab::Duplicates, tr.tab_duplicates());
                    tab_btn(ActiveTab::EmptyFolders, tr.tab_empty());
                });
            });

        // Bottom Status Bar (Glary-style live metrics & RAM footprint)
        egui::Panel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(palette.header_bg)
                    .stroke(Stroke::new(1.0, palette.border))
                    .inner_margin(Margin::symmetric(12, 5)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if self.deleting {
                        ui.spinner();
                        ui.label(
                            RichText::new(match self.lang {
                                Lang::Es => "Eliminando elementos seleccionados...",
                                Lang::En => "Removing selected items...",
                            })
                            .color(palette.warning),
                        );
                        ui.ctx().request_repaint();
                    } else {
                        ui.label(
                            RichText::new(&self.status_msg)
                                .size(12.0)
                                .color(palette.text_muted),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("MIT Open Source")
                                .size(11.0)
                                .color(palette.text_muted),
                        );
                        ui.separator();
                        if let Some(ram) = self.ram_bytes {
                            ui.label(
                                RichText::new(format!("RAM: {}", format_bytes(ram)))
                                    .size(11.5)
                                    .strong()
                                    .color(palette.success),
                            );
                        }
                    });
                });
            });

        // Main Workspace
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.bg)
                    .inner_margin(Margin::same(10)),
            )
            .show(ui, |ui| match self.active_tab {
                ActiveTab::Overview => {
                    show_overview(ui, &self.drives, &self.home_dir, &tr, palette, &mut cmds);
                }
                ActiveTab::Analyzer => {
                    self.analyzer.show(ui, &self.drives, &tr, palette, &mut cmds);
                }
                ActiveTab::Cleaner => {
                    self.cleaner.show(ui, &tr, palette, &mut cmds);
                }
                ActiveTab::Duplicates => {
                    self.duplicates.show(ui, &tr, palette, &mut cmds);
                }
                ActiveTab::EmptyFolders => {
                    self.empty_folders.show(ui, &tr, palette, &mut cmds);
                }
            });

        // Confirmation Dialog
        let mut confirm_action: Option<PendingDelete> = None;
        let mut close_dialog = false;

        if let Some(pending) = &self.pending_delete {
            egui::Window::new(tr.confirm_delete_title())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.set_max_width(420.0);
                    let action_text = if pending.to_trash {
                        match self.lang {
                            Lang::Es => "¿Mover a la papelera?",
                            Lang::En => "Move to Trash?",
                        }
                    } else {
                        match self.lang {
                            Lang::Es => "¿Eliminar permanentemente?",
                            Lang::En => "Delete permanently?",
                        }
                    };
                    ui.label(
                        RichText::new(action_text)
                            .size(15.0)
                            .strong()
                            .color(if pending.to_trash {
                                palette.warning
                            } else {
                                palette.danger
                            }),
                    );
                    ui.add_space(4.0);
                    ui.label(&pending.description);
                    if pending.total_bytes > 0 {
                        ui.label(
                            RichText::new(format!(
                                "{}: {}",
                                tr.col_size(),
                                format_bytes(pending.total_bytes)
                            ))
                            .strong(),
                        );
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr.cancel()).clicked() {
                            close_dialog = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(tr.confirm())
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(if pending.to_trash {
                                    palette.warning
                                } else {
                                    palette.danger
                                }),
                            )
                            .clicked()
                        {
                            confirm_action = Some(PendingDelete {
                                paths: pending.paths.clone(),
                                total_bytes: pending.total_bytes,
                                to_trash: pending.to_trash,
                                description: pending.description.clone(),
                            });
                            close_dialog = true;
                        }
                    });
                });
        }

        if close_dialog {
            self.pending_delete = None;
        }
        if let Some(req) = confirm_action {
            self.execute_delete(ui.ctx(), req);
        }

        self.handle_commands(ui.ctx(), cmds);
    }
}
