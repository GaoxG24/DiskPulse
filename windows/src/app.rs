use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use egui::{Margin, RichText, Stroke};

use crate::i18n::{Lang, Tr};
use crate::platform::actions;
use crate::platform::drives::{
    DriveInfo, QuickPlace, default_home_dir, list_drives, list_quick_places,
};
use crate::theme::{
    Palette, ThemeMode, draw_archivador_logo, draw_bar, draw_drive_icon, draw_folder_icon,
    heading_font, install_fonts, outline_button, solid_button, usage_color,
};
use crate::ui::AppCommand;
use crate::ui::cleaner::CleanerState;
use crate::ui::duplicates::DuplicatesState;
use crate::ui::empty_folders::EmptyFoldersState;
use crate::ui::explorer::{ExplorerLocation, ExplorerState};
use crate::ui::preview::AsyncImageCache;
use crate::ui::software::SoftwareState;
use crate::ui::transfer::TransferState;
use crate::utils::{RamSnapshot, format_bytes, system_and_process_ram};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Explorer,
    Cleaner,
    Duplicates,
    EmptyFolders,
    Software,
    Transfer,
}

struct PendingDelete {
    paths: Vec<PathBuf>,
    total_bytes: u64,
    to_trash: bool,
    description: String,
}

struct DeleteDone {
    deleted: Vec<PathBuf>,
    failed_paths: Vec<PathBuf>,
    freed_bytes: u64,
    was_to_trash: bool,
    last_error: Option<String>,
}

struct TrashFallbackDialog {
    paths: Vec<PathBuf>,
    error_msg: String,
}

pub struct DiskPulseApp {
    pub active_tab: ActiveTab,
    pub lang: Lang,
    pub theme_mode: ThemeMode,
    pub show_sidebar_mobile: bool,
    pub drives: Vec<DriveInfo>,
    pub quick_places: Vec<QuickPlace>,
    pub home_dir: PathBuf,

    pub explorer: ExplorerState,
    pub cleaner: CleanerState,
    pub duplicates: DuplicatesState,
    pub empty_folders: EmptyFoldersState,
    pub software: SoftwareState,
    pub transfer: TransferState,
    pub img_cache: AsyncImageCache,

    status_msg: String,
    ram_snap: RamSnapshot,
    last_ram_check: Instant,
    pending_delete: Option<PendingDelete>,
    trash_fallback: Option<TrashFallbackDialog>,
    delete_error_dialog: Option<String>,
    deleting: bool,
    delete_rx: Option<Receiver<DeleteDone>>,
    theme_applied: bool,
}

impl DiskPulseApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let home = default_home_dir();
        let drives = list_drives();
        let quick_places = list_quick_places();
        let ram_snap = system_and_process_ram();
        Self {
            active_tab: ActiveTab::Explorer,
            lang: Lang::Es,
            theme_mode: ThemeMode::Dark,
            show_sidebar_mobile: false,
            drives,
            quick_places,
            home_dir: home.clone(),
            explorer: ExplorerState::new(home.clone()),
            cleaner: CleanerState::default(),
            duplicates: DuplicatesState::new(home.clone()),
            empty_folders: EmptyFoldersState::new(home),
            software: SoftwareState::default(),
            transfer: TransferState::default(),
            img_cache: AsyncImageCache::default(),
            status_msg: "Listo".to_string(),
            ram_snap,
            last_ram_check: Instant::now(),
            pending_delete: None,
            trash_fallback: None,
            delete_error_dialog: None,
            deleting: false,
            delete_rx: None,
            theme_applied: false,
        }
    }

    fn safe_insets_dp(&self, ctx: &egui::Context) -> (f32, f32, f32, f32) {
        let sa = ctx.input(|i| i.safe_area_insets());
        let (top, bottom, left, right) = (
            sa.0.top.max(0.0),
            sa.0.bottom.max(0.0),
            sa.0.left.max(0.0),
            sa.0.right.max(0.0),
        );

        (top, bottom, left, right)
    }

    fn execute_delete(&mut self, ctx: &egui::Context, req: PendingDelete) {
        self.deleting = true;
        let (tx, rx) = mpsc::channel();
        self.delete_rx = Some(rx);
        let ctx_clone = ctx.clone();

        std::thread::spawn(move || {
            let mut deleted = Vec::with_capacity(req.paths.len());
            let mut failed_paths = Vec::new();
            let mut freed = 0u64;
            let mut last_error = None;

            for p in req.paths {
                let sz = actions::compute_entry_size(&p);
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
                        last_error = Some(e);
                        failed_paths.push(p);
                    }
                }
            }
            let _ = tx.send(DeleteDone {
                deleted,
                failed_paths,
                freed_bytes: freed,
                was_to_trash: req.to_trash,
                last_error,
            });
            ctx_clone.request_repaint();
        });
    }

    fn handle_commands(&mut self, ctx: &egui::Context, cmds: Vec<AppCommand>) {
        for cmd in cmds {
            match cmd {
                AppCommand::OpenExplorerPath(path) => {
                    self.active_tab = ActiveTab::Explorer;
                    self.explorer
                        .navigate_to(ExplorerLocation::Folder(path), true);
                }
                AppCommand::OpenExplorerAndAnalyze(path) => {
                    self.active_tab = ActiveTab::Explorer;
                    self.explorer
                        .navigate_to(ExplorerLocation::Folder(path.clone()), true);
                    self.explorer.start_size_scan(ctx, path);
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
                AppCommand::SwitchToSoftware => {
                    self.active_tab = ActiveTab::Software;
                }
                AppCommand::SwitchToTransferSend(files) => {
                    if !files.is_empty() {
                        self.transfer.queue_files(files);
                    }
                    self.active_tab = ActiveTab::Transfer;
                }
                AppCommand::SwitchToTransferReceive => {
                    self.transfer.activate_receive(ctx);
                    self.active_tab = ActiveTab::Transfer;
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

    fn draw_sidebar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tr: &Tr, palette: Palette) {
        egui::ScrollArea::vertical()
            .id_salt("nav_sidebar_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    RichText::new(tr.quick_access())
                        .size(12.0)
                        .strong()
                        .color(palette.text_muted),
                );
                ui.add_space(2.0);

                // This PC
                let is_pc = self.active_tab == ActiveTab::Explorer
                    && self.explorer.location == ExplorerLocation::ThisPc;
                ui.horizontal(|ui| {
                    draw_drive_icon(ui, 16.0, palette, palette.accent);
                    if ui
                        .selectable_label(is_pc, RichText::new(tr.this_pc()).strong())
                        .clicked()
                    {
                        self.active_tab = ActiveTab::Explorer;
                        self.explorer.navigate_to(ExplorerLocation::ThisPc, true);
                        self.show_sidebar_mobile = false;
                    }
                });

                for qp in &self.quick_places {
                    let is_cur = self.active_tab == ActiveTab::Explorer
                        && self.explorer.location == ExplorerLocation::Folder(qp.path.clone());
                    let lbl = match tr.lang {
                        Lang::Es => qp.label_es,
                        Lang::En => qp.label_en,
                    };
                    ui.horizontal(|ui| {
                        draw_folder_icon(ui, 15.0, palette.folder_amber);
                        if ui.selectable_label(is_cur, lbl).clicked() {
                            self.active_tab = ActiveTab::Explorer;
                            self.explorer
                                .navigate_to(ExplorerLocation::Folder(qp.path.clone()), true);
                            self.show_sidebar_mobile = false;
                        }
                    });
                }

                ui.add_space(8.0);
                ui.separator();
                ui.label(
                    RichText::new(tr.drives_title())
                        .size(12.0)
                        .strong()
                        .color(palette.text_muted),
                );
                ui.add_space(2.0);

                let sb_w = (ui.available_width() - 12.0).max(120.0);
                for d in &self.drives {
                    let is_cur = self.active_tab == ActiveTab::Explorer
                        && self.explorer.location
                            == ExplorerLocation::Folder(d.mount_point.clone());
                    let accent = if d.is_cloud_or_virtual {
                        palette.success
                    } else {
                        usage_color(d.used_fraction(), palette)
                    };
                    ui.horizontal(|ui| {
                        draw_drive_icon(ui, 15.0, palette, accent);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(&d.name).color(if is_cur {
                                        palette.accent
                                    } else {
                                        palette.text
                                    }),
                                )
                                .frame(false)
                                .truncate(),
                            )
                            .clicked()
                        {
                            self.active_tab = ActiveTab::Explorer;
                            self.explorer
                                .navigate_to(ExplorerLocation::Folder(d.mount_point.clone()), true);
                            self.show_sidebar_mobile = false;
                        }
                    });
                    if d.total_bytes > 0 {
                        draw_bar(ui, d.used_fraction(), sb_w, 6.0, accent, palette, None);
                    }
                    ui.add_space(3.0);
                }

                ui.add_space(6.0);
                ui.separator();
                ui.label(
                    RichText::new(tr.tools_title())
                        .size(12.0)
                        .strong()
                        .color(palette.text_muted),
                );
                ui.add_space(2.0);

                if ui
                    .selectable_label(self.active_tab == ActiveTab::Cleaner, tr.tab_cleaner())
                    .clicked()
                {
                    self.active_tab = ActiveTab::Cleaner;
                    self.show_sidebar_mobile = false;
                    if self.cleaner.result.is_none() && !self.cleaner.scanning {
                        self.cleaner.start_scan(ctx);
                    }
                }
                if ui
                    .selectable_label(
                        self.active_tab == ActiveTab::Duplicates,
                        tr.tab_duplicates(),
                    )
                    .clicked()
                {
                    self.active_tab = ActiveTab::Duplicates;
                    self.show_sidebar_mobile = false;
                }
                if ui
                    .selectable_label(self.active_tab == ActiveTab::EmptyFolders, tr.tab_empty())
                    .clicked()
                {
                    self.active_tab = ActiveTab::EmptyFolders;
                    self.show_sidebar_mobile = false;
                }
                if ui
                    .selectable_label(self.active_tab == ActiveTab::Software, tr.tab_software())
                    .clicked()
                {
                    self.active_tab = ActiveTab::Software;
                    self.show_sidebar_mobile = false;
                }
                if ui
                    .selectable_label(self.active_tab == ActiveTab::Transfer, tr.tab_transfer())
                    .clicked()
                {
                    self.active_tab = ActiveTab::Transfer;
                    self.show_sidebar_mobile = false;
                }
            });
    }
}

impl eframe::App for DiskPulseApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.theme_applied {
            install_fonts(ctx);
            Palette::from_mode(self.theme_mode).apply(ctx, self.theme_mode);
            self.theme_applied = true;
        }

        if self.last_ram_check.elapsed() >= Duration::from_millis(1500) {
            self.ram_snap = system_and_process_ram();
            self.last_ram_check = Instant::now();
        }
        self.img_cache.poll(ctx);

        if let Some(msg) = self.explorer.poll() {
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

            if !done.deleted.is_empty() {
                self.explorer.notify_deleted_paths(&done.deleted);
                self.cleaner.remove_deleted_paths(&done.deleted);
                self.duplicates.remove_deleted_paths(&done.deleted);
                self.empty_folders.remove_deleted_paths(&done.deleted);
                self.drives = list_drives();
            }

            if !done.failed_paths.is_empty() {
                let raw_err = done
                    .last_error
                    .unwrap_or_else(|| "Error desconocido".to_string());
                let err_txt = raw_err.clone();
                if done.was_to_trash {
                    self.trash_fallback = Some(TrashFallbackDialog {
                        paths: done.failed_paths,
                        error_msg: err_txt.clone(),
                    });
                } else {
                    self.delete_error_dialog = Some(match self.lang {
                        Lang::Es => format!(
                            "No se pudieron eliminar {} elemento(s):\n\n{err_txt}",
                            done.failed_paths.len()
                        ),
                        Lang::En => format!(
                            "Could not delete {} item(s):\n\n{err_txt}",
                            done.failed_paths.len()
                        ),
                    });
                }
                self.status_msg = format!("Error al eliminar: {raw_err}");
            } else {
                self.status_msg = format!(
                    "Eliminados {} elemento(s) ({})",
                    done.deleted.len(),
                    format_bytes(done.freed_bytes)
                );
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let palette = Palette::from_mode(self.theme_mode);
        let tr = Tr::new(self.lang);
        let mut cmds = Vec::new();
        let narrow_window = ui.available_width() < 780.0;

        let (safe_top, safe_bottom, safe_left, safe_right) = self.safe_insets_dp(ui.ctx());
        if safe_top > 0.0 {
            egui::Panel::top("safe_top_inset")
                .exact_size(safe_top)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(palette.header_bg).inner_margin(Margin::ZERO))
                .show(ui, |_| {});
        }
        if safe_bottom > 0.0 {
            egui::Panel::bottom("safe_bottom_inset")
                .exact_size(safe_bottom)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(palette.header_bg).inner_margin(Margin::ZERO))
                .show(ui, |_| {});
        }
        if safe_left > 0.0 {
            egui::Panel::left("safe_left_inset")
                .exact_size(safe_left)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(palette.bg).inner_margin(Margin::ZERO))
                .show(ui, |_| {});
        }
        if safe_right > 0.0 {
            egui::Panel::right("safe_right_inset")
                .exact_size(safe_right)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(palette.bg).inner_margin(Margin::ZERO))
                .show(ui, |_| {});
        }

        // Top Windows-style Menu & Module Bar
        egui::Panel::top("top_header")
            .frame(
                egui::Frame::new()
                    .fill(palette.header_bg)
                    .stroke(Stroke::new(1.0, palette.border))
                    .inner_margin(Margin::symmetric(10, 7)),
            )
            .show(ui, |ui| {
                let theme_lbl = match (self.theme_mode, self.lang) {
                    (ThemeMode::Dark, Lang::Es) => "Claro",
                    (ThemeMode::Dark, Lang::En) => "Light",
                    (ThemeMode::Light, Lang::Es) => "Oscuro",
                    (ThemeMode::Light, Lang::En) => "Dark",
                };

                let mut render_tab_btn = |ui: &mut egui::Ui, tab: ActiveTab, label: &str| {
                    let active = self.active_tab == tab;
                    let btn = if active {
                        solid_button(
                            RichText::new(label)
                                .size(13.0)
                                .strong()
                                .color(egui::Color32::WHITE),
                            palette.accent,
                        )
                    } else {
                        outline_button(RichText::new(label).size(13.0).color(palette.text))
                    };
                    if ui.add(btn).clicked() {
                        self.active_tab = tab;
                    }
                };

                if narrow_window {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            if ui.add(outline_button("Panel")).clicked() {
                                self.show_sidebar_mobile = !self.show_sidebar_mobile;
                            }
                            draw_archivador_logo(ui, 26.0);
                            ui.label(
                                RichText::new("DiskPulse")
                                    .font(heading_font(17.0))
                                    .strong()
                                    .color(palette.text),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add(outline_button(theme_lbl)).clicked() {
                                    self.theme_mode = self.theme_mode.toggle();
                                    Palette::from_mode(self.theme_mode)
                                        .apply(ui.ctx(), self.theme_mode);
                                }
                                if ui.add(outline_button(self.lang.label())).clicked() {
                                    self.lang = self.lang.toggle();
                                }
                            });
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            render_tab_btn(ui, ActiveTab::Explorer, tr.tab_explorer());
                            render_tab_btn(ui, ActiveTab::Cleaner, tr.tab_cleaner());
                            render_tab_btn(ui, ActiveTab::Duplicates, tr.tab_duplicates());
                            render_tab_btn(ui, ActiveTab::EmptyFolders, tr.tab_empty());
                            render_tab_btn(ui, ActiveTab::Software, tr.tab_software());
                            render_tab_btn(ui, ActiveTab::Transfer, tr.tab_transfer());
                        });
                    });
                } else {
                    ui.horizontal(|ui| {
                        draw_archivador_logo(ui, 28.0);
                        ui.label(
                            RichText::new("DiskPulse")
                                .font(heading_font(17.5))
                                .strong()
                                .color(palette.text),
                        );

                        ui.separator();

                        render_tab_btn(ui, ActiveTab::Explorer, tr.tab_explorer());
                        render_tab_btn(ui, ActiveTab::Cleaner, tr.tab_cleaner());
                        render_tab_btn(ui, ActiveTab::Duplicates, tr.tab_duplicates());
                        render_tab_btn(ui, ActiveTab::EmptyFolders, tr.tab_empty());
                        render_tab_btn(ui, ActiveTab::Software, tr.tab_software());
                        render_tab_btn(ui, ActiveTab::Transfer, tr.tab_transfer());

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(outline_button(self.lang.label())).clicked() {
                                self.lang = self.lang.toggle();
                            }
                            if ui.add(outline_button(theme_lbl)).clicked() {
                                self.theme_mode = self.theme_mode.toggle();
                                Palette::from_mode(self.theme_mode).apply(ui.ctx(), self.theme_mode);
                            }
                        });
                    });
                }
            });


        // Bottom Windows-style Status Bar (bounded message width prevents overlap with RAM)
        egui::Panel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(palette.header_bg)
                    .stroke(Stroke::new(1.0, palette.border))
                    .inner_margin(Margin::symmetric(10, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let has_ram = self.ram_snap.total > 0 || self.ram_snap.app_rss > 0;
                    let ram_reserve = if has_ram { 285.0 } else { 45.0 };
                    let msg_w = (ui.available_width() - ram_reserve).max(80.0);

                    if self.deleting {
                        ui.spinner();
                        ui.add_sized(
                            [(msg_w - 24.0).max(60.0), 18.0],
                            egui::Label::new(
                                RichText::new(match self.lang {
                                    Lang::Es => "Eliminando elementos...",
                                    Lang::En => "Deleting items...",
                                })
                                .size(11.5)
                                .color(palette.warning),
                            )
                            .truncate(),
                        );
                        ui.ctx().request_repaint();
                    } else {
                        ui.allocate_ui_with_layout(
                            egui::vec2(msg_w, 18.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&self.status_msg)
                                            .size(11.5)
                                            .color(palette.text_muted),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&self.status_msg);
                            },
                        );
                    }

                    if self.ram_snap.total > 0 || self.ram_snap.app_rss > 0 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new("MIT")
                                    .size(11.0)
                                    .color(palette.text_muted),
                            );
                            ui.separator();
                            if self.ram_snap.app_rss > 0 {
                                ui.label(
                                    RichText::new(format!("App: {}", format_bytes(self.ram_snap.app_rss)))
                                        .size(11.5)
                                        .strong()
                                        .color(palette.success),
                                );
                            }
                            if self.ram_snap.total > 0 {
                                if self.ram_snap.app_rss > 0 {
                                    ui.separator();
                                }
                                let pct = ((self.ram_snap.used as f64 / self.ram_snap.total as f64) * 100.0).round() as u32;
                                let r_col = usage_color(self.ram_snap.used as f32 / self.ram_snap.total as f32, palette);
                                ui.label(
                                    RichText::new(format!(
                                        "RAM: {}/{} ({}%)",
                                        format_bytes(self.ram_snap.used),
                                        format_bytes(self.ram_snap.total),
                                        pct
                                    ))
                                    .size(11.5)
                                    .strong()
                                    .color(r_col),
                                );
                            }
                        });
                    }
                });
            });

        // Left Navigation Sidebar (always shown on desktop, toggleable on narrow windows)
        if !narrow_window || self.show_sidebar_mobile {
            let ctx_clone = ui.ctx().clone();
            egui::Panel::left("windows_nav_sidebar")
                .resizable(true)
                .default_size(if narrow_window { 200.0 } else { 220.0 })
                .min_size(160.0)
                .max_size(320.0)
                .frame(
                    egui::Frame::new()
                        .fill(palette.surface)
                        .stroke(Stroke::new(1.0, palette.border))
                        .inner_margin(Margin::same(8)),
                )
                .show(ui, |ui| {
                    self.draw_sidebar(ui, &ctx_clone, &tr, palette);
                });
        }

        // Main Workspace
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.bg)
                    .inner_margin(Margin::same(8)),
            )
            .show(ui, |ui| match self.active_tab {
                ActiveTab::Explorer => {
                    self.explorer.show(
                        ui,
                        &self.drives,
                        &self.quick_places,
                        self.ram_snap,
                        &mut self.img_cache,
                        &tr,
                        palette,
                        &mut cmds,
                    );
                }
                ActiveTab::Cleaner => {
                    self.cleaner.show(ui, &mut self.img_cache, &tr, palette, &mut cmds);
                }
                ActiveTab::Duplicates => {
                    self.duplicates.show(ui, &mut self.img_cache, &tr, palette, &mut cmds);
                }
                ActiveTab::EmptyFolders => {
                    self.empty_folders.show(ui, &tr, palette, &mut cmds);
                }
                ActiveTab::Software => {
                    self.software.show(ui, &mut self.img_cache, &tr, palette, &mut cmds);
                }
                ActiveTab::Transfer => {
                    self.transfer.show(ui, &tr, palette, &mut cmds);
                }
            });

        // Confirmation Dialog for Deletion
        let mut confirm_action: Option<PendingDelete> = None;
        let modal_w = if narrow_window { 310.0 } else { 420.0 };
        let mut close_dialog = false;

        if let Some(pending) = &self.pending_delete {
            egui::Window::new(tr.confirm_delete_title())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.set_max_width(modal_w);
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
                        if ui.add(outline_button(tr.cancel())).clicked() {
                            close_dialog = true;
                        }
                        if ui
                            .add(solid_button(
                                RichText::new(tr.confirm())
                                    .strong()
                                    .color(egui::Color32::WHITE),
                                if pending.to_trash {
                                    palette.warning
                                } else {
                                    palette.danger
                                },
                            ))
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

        // Trash Fallback Dialog (if OS Trash failed, offer direct permanent delete)
        let mut fallback_confirm: Option<Vec<PathBuf>> = None;
        let mut close_fallback = false;
        if let Some(fb) = &self.trash_fallback {
            egui::Window::new(match self.lang {
                Lang::Es => "Papelera no disponible",
                Lang::En => "Trash unavailable",
            })
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ui.ctx(), |ui| {
                ui.set_max_width(modal_w);
                ui.label(
                    RichText::new(format!(
                        "No se pudo enviar {} elemento(s) a la papelera:\n{}",
                        fb.paths.len(),
                        fb.error_msg
                    ))
                    .color(palette.warning),
                );
                ui.add_space(6.0);
                ui.label(match self.lang {
                    Lang::Es => "¿Deseas eliminarlos permanentemente?",
                    Lang::En => "Do you want to delete them permanently instead?",
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(outline_button(tr.cancel())).clicked() {
                        close_fallback = true;
                    }
                    if ui
                        .add(solid_button(
                            RichText::new(tr.delete_perm())
                                .strong()
                                .color(egui::Color32::WHITE),
                            palette.danger,
                        ))
                        .clicked()
                    {
                        fallback_confirm = Some(fb.paths.clone());
                        close_fallback = true;
                    }
                });
            });
        }
        if close_fallback {
            self.trash_fallback = None;
        }
        if let Some(paths) = fallback_confirm {
            self.execute_delete(
                ui.ctx(),
                PendingDelete {
                    total_bytes: 0,
                    description: format!("{} elemento(s)", paths.len()),
                    paths,
                    to_trash: false,
                },
            );
        }

        // Global Delete Error Dialog (shown across all tabs)
        let mut close_del_err = false;
        if let Some(err_msg) = &self.delete_error_dialog {
            egui::Window::new(match self.lang {
                Lang::Es => "Error al eliminar",
                Lang::En => "Delete error",
            })
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ui.ctx(), |ui| {
                ui.set_max_width(modal_w);
                ui.label(RichText::new(err_msg).color(palette.text));
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(solid_button(
                            RichText::new(tr.close()).strong().color(egui::Color32::WHITE),
                            palette.accent,
                        ))
                        .clicked()
                    {
                        close_del_err = true;
                    }
                });
            });
        }
        if close_del_err {
            self.delete_error_dialog = None;
        }


        self.handle_commands(ui.ctx(), cmds);
    }
}
