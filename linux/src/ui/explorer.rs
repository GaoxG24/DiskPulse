use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

use egui::{CornerRadius, Margin, RichText, Stroke};

use crate::i18n::{Lang, Tr};
use crate::platform::actions;
use crate::platform::drives::{DriveInfo, QuickPlace};
use crate::scanner::disk::{DiskScanProgress, DiskScanResult, run_disk_scan};
use crate::theme::{
    CasillaIcon, Palette, draw_anillo, draw_bar, draw_card, draw_casilla, draw_pill,
    draw_tarjeta_hero, heading_font, outline_button, solid_button, usage_color,
};
use crate::ui::AppCommand;
use crate::ui::preview::{
    AsyncImageCache, PreviewAction, PreviewItem, draw_desktop_thumb, show_preview_modal,
    supports_preview,
};
use crate::utils::{
    FileCategory, RamSnapshot, format_bytes, format_count, format_duration, format_unix_date,
    system_time_to_unix,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExplorerLocation {
    ThisPc,
    Folder(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExplorerSubTab {
    Contents,
    LargestFiles,
    FileTypes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortCol {
    Name,
    Size,
    Type,
    Modified,
}

#[derive(Debug, Clone)]
struct DirRow {
    name: String,
    path: PathBuf,
    is_dir: bool,
    size: Option<u64>,
    modified_unix: i64,
    category: FileCategory,
}

#[derive(Debug, Clone)]
struct Clipboard {
    paths: Vec<PathBuf>,
    cut: bool,
}

#[derive(Debug, Clone)]
struct PropertiesInfo {
    name: String,
    path: PathBuf,
    is_dir: bool,
    size: u64,
    modified_unix: i64,
    readonly: bool,
}

struct PasteDone {
    count: usize,
    errors: usize,
    last_err: Option<String>,
}

pub struct ExplorerState {
    pub location: ExplorerLocation,
    back_stack: Vec<ExplorerLocation>,
    forward_stack: Vec<ExplorerLocation>,

    pub address_input: String,
    pub search_text: String,
    pub show_hidden: bool,
    pub stay_on_fs: bool,

    entries: Vec<DirRow>,
    pub selected_paths: HashSet<PathBuf>,
    sort_col: SortCol,
    sort_desc: bool,

    clipboard: Option<Clipboard>,
    pasting: bool,
    paste_rx: Option<Receiver<PasteDone>>,

    pub scanning: bool,
    cancel_flag: Option<Arc<AtomicBool>>,
    progress: DiskScanProgress,
    scan_rx: Option<Receiver<DiskScanResult>>,
    pub scan_result: Option<DiskScanResult>,
    folder_size_cache: HashMap<PathBuf, u64>,
    pub sub_tab: ExplorerSubTab,

    new_folder_open: bool,
    new_folder_name: String,
    rename_target: Option<PathBuf>,
    rename_input: String,
    properties_info: Option<PropertiesInfo>,
    preview_item: Option<PreviewItem>,
    pub error_dialog: Option<String>,
}

impl ExplorerState {
    pub fn new(_default_home: PathBuf) -> Self {
        Self {
            location: ExplorerLocation::ThisPc,
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            address_input: "Este equipo".to_string(),
            search_text: String::new(),
            show_hidden: false,
            stay_on_fs: true,
            entries: Vec::new(),
            selected_paths: HashSet::new(),
            sort_col: SortCol::Name,
            sort_desc: false,
            clipboard: None,
            pasting: false,
            paste_rx: None,
            scanning: false,
            cancel_flag: None,
            progress: DiskScanProgress::default(),
            scan_rx: None,
            scan_result: None,
            folder_size_cache: HashMap::new(),
            sub_tab: ExplorerSubTab::Contents,
            new_folder_open: false,
            new_folder_name: String::new(),
            rename_target: None,
            rename_input: String::new(),
            properties_info: None,
            preview_item: None,
            error_dialog: None,
        }
    }

    pub fn navigate_to(&mut self, dest: ExplorerLocation, record_history: bool) {
        if dest == self.location {
            self.reload_entries();
            return;
        }
        if record_history {
            self.back_stack.push(self.location.clone());
            self.forward_stack.clear();
        }
        self.location = dest;
        self.selected_paths.clear();
        self.search_text.clear();
        self.sub_tab = ExplorerSubTab::Contents;
        match &self.location {
            ExplorerLocation::ThisPc => {
                self.address_input = "Este equipo".to_string();
                self.entries.clear();
            }
            ExplorerLocation::Folder(p) => {
                self.address_input = p.to_string_lossy().to_string();
                self.reload_entries();
            }
        }
    }

    pub fn go_back(&mut self) {
        if let Some(prev) = self.back_stack.pop() {
            self.forward_stack.push(self.location.clone());
            self.navigate_to(prev, false);
        }
    }

    pub fn go_forward(&mut self) {
        if let Some(next) = self.forward_stack.pop() {
            self.back_stack.push(self.location.clone());
            self.navigate_to(next, false);
        }
    }

    pub fn go_up(&mut self) {
        if let ExplorerLocation::Folder(p) = &self.location {
            if let Some(parent) = p.parent()
                && !parent.as_os_str().is_empty()
                && parent != p
            {
                let target = parent.to_path_buf();
                self.navigate_to(ExplorerLocation::Folder(target), true);
            } else {
                self.navigate_to(ExplorerLocation::ThisPc, true);
            }
        }
    }

    pub fn reload_entries(&mut self) {
        let ExplorerLocation::Folder(dir) = &self.location else {
            self.entries.clear();
            return;
        };
        let mut rows = Vec::new();
        match std::fs::read_dir(dir) {
            Ok(rd) => {
                for entry in rd.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if !self.show_hidden && name.starts_with('.') {
                        continue;
                    }
                    let path = entry.path();
                    let Ok(meta) = std::fs::symlink_metadata(&path) else {
                        continue;
                    };
                    let is_dir = meta.is_dir();
                    let modified_unix = meta.modified().map(system_time_to_unix).unwrap_or(0);
                    let category = if is_dir {
                        FileCategory::Other
                    } else {
                        FileCategory::from_path(&path)
                    };
                    let size = if is_dir {
                        self.folder_size_cache.get(&path).copied()
                    } else {
                        Some(meta.len())
                    };

                    rows.push(DirRow {
                        name,
                        path,
                        is_dir,
                        size,
                        modified_unix,
                        category,
                    });
                }
            }
            Err(e) => {
                self.error_dialog = Some(format!("No se pudo abrir {}: {e}", dir.display()));
            }
        }
        self.entries = rows;
        let existing: HashSet<&PathBuf> = self.entries.iter().map(|r| &r.path).collect();
        self.selected_paths.retain(|p| existing.contains(p));
    }

    pub fn start_size_scan(&mut self, ctx: &egui::Context, target: PathBuf) {
        if self.scanning
            && let Some(c) = &self.cancel_flag
        {
            c.store(true, Ordering::Relaxed);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = DiskScanProgress::default();
        let (tx, rx) = mpsc::channel();

        self.scanning = true;
        self.cancel_flag = Some(cancel.clone());
        self.progress = progress.clone();
        self.scan_rx = Some(rx);

        let stay_on_fs = self.stay_on_fs;
        let ctx_clone = ctx.clone();
        std::thread::spawn(move || {
            let res = run_disk_scan(target, stay_on_fs, cancel, progress);
            let _ = tx.send(res);
            ctx_clone.request_repaint();
        });
    }

    pub fn stop_scan(&self) {
        if let Some(c) = &self.cancel_flag {
            c.store(true, Ordering::Relaxed);
        }
    }

    fn rebuild_size_cache(&mut self) {
        self.folder_size_cache.clear();
        let Some(res) = &self.scan_result else {
            return;
        };
        for id in 0..res.nodes.len() {
            let p = res.node_path(id as u32);
            self.folder_size_cache.insert(p, res.nodes[id].total_size);
        }
    }

    pub fn poll(&mut self) -> Option<String> {
        if let Some(rx) = &self.paste_rx
            && let Ok(done) = rx.try_recv()
        {
            self.pasting = false;
            self.paste_rx = None;
            self.reload_entries();
            if done.errors > 0 {
                self.error_dialog = Some(format!(
                    "Operación completada con {} error(es): {}",
                    done.errors,
                    done.last_err.unwrap_or_default()
                ));
            }
            return Some(format!("Pegados {} elemento(s)", done.count));
        }

        if let Some(rx) = &self.scan_rx
            && let Ok(res) = rx.try_recv()
        {
            let msg = format!(
                "{} archivos, {} carpetas ({}) en {}",
                format_count(res.total_files()),
                format_count(res.total_folders()),
                format_bytes(res.total_size()),
                format_duration(res.elapsed)
            );
            self.scanning = false;
            self.scan_rx = None;
            self.cancel_flag = None;
            self.scan_result = Some(res);
            self.rebuild_size_cache();
            self.sort_col = SortCol::Size;
            self.sort_desc = true;
            self.reload_entries();
            return Some(msg);
        }
        None
    }

    pub fn notify_deleted_paths(&mut self, deleted: &[PathBuf]) {
        for p in deleted {
            self.selected_paths.remove(p);
            self.folder_size_cache.remove(p);
            if let Some(res) = &mut self.scan_result {
                res.top_files.retain(|f| &f.path != p);
            }
        }
        self.reload_entries();
    }

    fn start_paste(&mut self, ctx: &egui::Context, dest_dir: PathBuf) {
        let Some(clip) = self.clipboard.clone() else {
            return;
        };
        if clip.paths.is_empty() || self.pasting {
            return;
        }
        self.pasting = true;
        let (tx, rx) = mpsc::channel();
        self.paste_rx = Some(rx);
        if clip.cut {
            self.clipboard = None;
        }
        let ctx_clone = ctx.clone();
        std::thread::spawn(move || {
            let mut count = 0usize;
            let mut errors = 0usize;
            let mut last_err = None;
            for src in clip.paths {
                let res = if clip.cut {
                    actions::move_item(&src, &dest_dir)
                } else {
                    actions::copy_item(&src, &dest_dir)
                };
                match res {
                    Ok(_) => count += 1,
                    Err(e) => {
                        errors += 1;
                        last_err = Some(e);
                    }
                }
            }
            let _ = tx.send(PasteDone {
                count,
                errors,
                last_err,
            });
            ctx_clone.request_repaint();
        });
    }

    fn selection_summary(&self) -> (Vec<PathBuf>, u64) {
        let mut paths = Vec::new();
        let mut total = 0u64;
        for row in &self.entries {
            if self.selected_paths.contains(&row.path) {
                paths.push(row.path.clone());
                total = total.saturating_add(row.size.unwrap_or(0));
            }
        }
        if paths.is_empty() && !self.selected_paths.is_empty() {
            for p in &self.selected_paths {
                paths.push(p.clone());
                total = total.saturating_add(
                    std::fs::symlink_metadata(p).map(|m| m.len()).unwrap_or(0),
                );
            }
        }
        (paths, total)
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        drives: &[DriveInfo],
        quick_places: &[QuickPlace],
        ram: RamSnapshot,
        cache: &mut AsyncImageCache,
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        let avail_w = ui.available_width().max(260.0);
        let compact = avail_w < 680.0;

        // 1. Sleek Windows Explorer Navigation & Address Bar
        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width((avail_w - 22.0).max(200.0));

                    if compact {
                        // Mobile / narrow: neat 2-row nav bar
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(!self.back_stack.is_empty(), outline_button("<"))
                                .on_hover_text(tr.back())
                                .clicked()
                            {
                                self.go_back();
                            }
                            if ui
                                .add_enabled(!self.forward_stack.is_empty(), outline_button(">"))
                                .on_hover_text(tr.forward())
                                .clicked()
                            {
                                self.go_forward();
                            }
                            if ui
                                .add_enabled(
                                    matches!(self.location, ExplorerLocation::Folder(_)),
                                    outline_button("^"),
                                )
                                .on_hover_text(tr.up())
                                .clicked()
                            {
                                self.go_up();
                            }
                            if ui.add(outline_button(tr.refresh())).clicked() {
                                self.reload_entries();
                            }
                            if ui.add(outline_button(tr.browse())).clicked()
                                && let Some(folder) = actions::pick_folder()
                            {
                                self.navigate_to(ExplorerLocation::Folder(folder), true);
                            }
                        });

                        ui.horizontal(|ui| {
                            let row_w = ui.available_width();
                            let addr_w = (row_w - 50.0).max(120.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.address_input)
                                    .desired_width(addr_w),
                            );
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                self.jump_to_address_input();
                            }
                            if ui.add(outline_button("Ir")).clicked() {
                                self.jump_to_address_input();
                            }
                        });

                        if matches!(self.location, ExplorerLocation::Folder(_)) {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.search_text)
                                    .desired_width(ui.available_width())
                                    .hint_text(match tr.lang {
                                        Lang::Es => "Buscar en esta carpeta...",
                                        Lang::En => "Search this folder...",
                                    }),
                            );
                        }
                    } else {
                        // Desktop: single clean Windows Explorer bar
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(!self.back_stack.is_empty(), outline_button("<"))
                                .on_hover_text(tr.back())
                                .clicked()
                            {
                                self.go_back();
                            }
                            if ui
                                .add_enabled(!self.forward_stack.is_empty(), outline_button(">"))
                                .on_hover_text(tr.forward())
                                .clicked()
                            {
                                self.go_forward();
                            }
                            if ui
                                .add_enabled(
                                    matches!(self.location, ExplorerLocation::Folder(_)),
                                    outline_button("^"),
                                )
                                .on_hover_text(tr.up())
                                .clicked()
                            {
                                self.go_up();
                            }
                            if ui.add(outline_button(tr.refresh())).clicked() {
                                self.reload_entries();
                            }

                            let remaining = ui.available_width();
                            let search_w = if matches!(self.location, ExplorerLocation::Folder(_)) {
                                180.0
                            } else {
                                0.0
                            };
                            let browse_w = 115.0;
                            let addr_w = (remaining - search_w - browse_w - 64.0).max(140.0);

                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.address_input)
                                    .desired_width(addr_w),
                            );
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                self.jump_to_address_input();
                            }
                            if ui.add(outline_button("Ir")).clicked() {
                                self.jump_to_address_input();
                            }

                            if search_w > 0.0 {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.search_text)
                                        .desired_width(search_w)
                                        .hint_text(match tr.lang {
                                            Lang::Es => "Buscar aquí...",
                                            Lang::En => "Search here...",
                                        }),
                                );
                            }

                            if ui.add(outline_button(tr.browse())).clicked()
                                && let Some(folder) = actions::pick_folder()
                            {
                                self.navigate_to(ExplorerLocation::Folder(folder), true);
                            }
                        });
                    }

                    // Clickable Breadcrumbs when inside a folder
                    if let ExplorerLocation::Folder(cur) = &self.location {
                        let cur_clone = cur.clone();
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button(tr.this_pc()).clicked() {
                                self.navigate_to(ExplorerLocation::ThisPc, true);
                                return;
                            }
                            let mut acc = PathBuf::new();
                            for comp in cur_clone.components() {
                                acc.push(comp.as_os_str());
                                let label = comp.as_os_str().to_string_lossy().to_string();
                                let shown = if label == "/" || label == "\\" {
                                    label
                                } else {
                                    format!("> {label}")
                                };
                                let target = acc.clone();
                                if ui.small_button(shown).clicked() {
                                    self.navigate_to(ExplorerLocation::Folder(target), true);
                                    break;
                                }
                            }
                        });
                    }
                });
            });

        ui.add_space(6.0);

        // 2. Classic Windows Action Command Bar (when browsing a folder)
        if let ExplorerLocation::Folder(cur_dir) = self.location.clone() {
            let (sel_paths, sel_bytes) = self.selection_summary();
            let sel_count = sel_paths.len();

            egui::Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width((avail_w - 22.0).max(200.0));
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add(outline_button(format!("+ {}", tr.new_folder())))
                                .clicked()
                            {
                                self.new_folder_name = match tr.lang {
                                    Lang::Es => "Nueva carpeta".to_string(),
                                    Lang::En => "New folder".to_string(),
                                };
                                self.new_folder_open = true;
                            }

                            if ui
                                .add_enabled(sel_count > 0, outline_button(tr.copy()))
                                .clicked()
                            {
                                self.clipboard = Some(Clipboard {
                                    paths: sel_paths.clone(),
                                    cut: false,
                                });
                                cmds.push(AppCommand::SetStatus(format!(
                                    "Copiado(s): {sel_count} elemento(s)"
                                )));
                            }
                            if ui
                                .add_enabled(sel_count > 0, outline_button(tr.cut()))
                                .clicked()
                            {
                                self.clipboard = Some(Clipboard {
                                    paths: sel_paths.clone(),
                                    cut: true,
                                });
                                cmds.push(AppCommand::SetStatus(format!(
                                    "Cortado(s): {sel_count} elemento(s)"
                                )));
                            }
                            if ui
                                .add_enabled(
                                    self.clipboard.is_some() && !self.pasting,
                                    outline_button(tr.paste()),
                                )
                                .clicked()
                            {
                                self.start_paste(ui.ctx(), cur_dir.clone());
                            }
                            if ui
                                .add_enabled(sel_count == 1, outline_button(tr.rename()))
                                .clicked()
                                && let Some(p) = sel_paths.first()
                            {
                                self.rename_input = p
                                    .file_name()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                self.rename_target = Some(p.clone());
                            }
                            if ui.add(outline_button(tr.open_system())).clicked()
                                && let Err(e) = actions::open_location(&cur_dir)
                            {
                                self.error_dialog = Some(e);
                            }

                            if ui
                                    .add_enabled(
                                        sel_count > 0,
                                        solid_button(
                                            RichText::new(if sel_count > 0 {
                                                format!("{} ({sel_count})", tr.move_to_trash())
                                            } else {
                                                tr.move_to_trash().to_string()
                                            })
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
                                let desc = if sel_count == 1 {
                                    sel_paths[0].to_string_lossy().to_string()
                                } else {
                                    format!("{sel_count} elementos seleccionados")
                                };
                                cmds.push(AppCommand::PromptDelete {
                                    paths: sel_paths.clone(),
                                    total_bytes: sel_bytes,
                                    to_trash: true,
                                    description: desc,
                                });
                            }

                            if ui
                                .add_enabled(
                                    sel_count > 0,
                                    solid_button(
                                        RichText::new(if sel_count > 0 {
                                            format!("{} ({sel_count})", tr.delete_perm())
                                        } else {
                                            tr.delete_perm().to_string()
                                        })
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
                                let desc = if sel_count == 1 {
                                    sel_paths[0].to_string_lossy().to_string()
                                } else {
                                    format!("{sel_count} elementos seleccionados")
                                };
                                cmds.push(AppCommand::PromptDelete {
                                    paths: sel_paths.clone(),
                                    total_bytes: sel_bytes,
                                    to_trash: false,
                                    description: desc,
                                });
                            }

                            if self.scanning {
                                if ui
                                    .add(solid_button(
                                        RichText::new(tr.stop())
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                        palette.danger,
                                    ))
                                    .clicked()
                                {
                                    self.stop_scan();
                                }
                                ui.spinner();
                                ui.label(
                                    RichText::new(format!(
                                        "{} ({})",
                                        format_count(
                                            self.progress.scanned_files.load(Ordering::Relaxed)
                                        ),
                                        format_bytes(
                                            self.progress.scanned_bytes.load(Ordering::Relaxed)
                                        )
                                    ))
                                    .size(12.0)
                                    .color(palette.accent),
                                );
                                ui.ctx().request_repaint();
                            } else if ui
                                .add(solid_button(
                                    RichText::new(tr.calc_sizes())
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                    palette.accent,
                                ))
                                .clicked()
                            {
                                self.start_size_scan(ui.ctx(), cur_dir.clone());
                            }

                            ui.checkbox(
                                &mut self.show_hidden,
                                match tr.lang {
                                    Lang::Es => "Ocultos",
                                    Lang::En => "Hidden",
                                },
                            )
                            .changed()
                            .then(|| self.reload_entries());
                        });
                    });
                });

            if !ui.ctx().egui_wants_keyboard_input() {
                let (del_pressed, shift_held, f2_pressed, f5_pressed, back_pressed) =
                    ui.input(|i| {
                        (
                            i.key_pressed(egui::Key::Delete),
                            i.modifiers.shift,
                            i.key_pressed(egui::Key::F2),
                            i.key_pressed(egui::Key::F5),
                            i.key_pressed(egui::Key::Backspace),
                        )
                    });
                if f5_pressed {
                    self.reload_entries();
                } else if back_pressed {
                    self.go_up();
                } else if f2_pressed && sel_count == 1 {
                    self.rename_input = sel_paths[0]
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    self.rename_target = Some(sel_paths[0].clone());
                } else if del_pressed && sel_count > 0 {
                    let to_trash = !shift_held;
                    let desc = if sel_count == 1 {
                        sel_paths[0].to_string_lossy().to_string()
                    } else {
                        format!("{sel_count} elementos seleccionados")
                    };
                    cmds.push(AppCommand::PromptDelete {
                        paths: sel_paths,
                        total_bytes: sel_bytes,
                        to_trash,
                        description: desc,
                    });
                }
            }

            ui.add_space(6.0);
        }

        // 3. Main Content
        match self.location.clone() {
            ExplorerLocation::ThisPc => {
                self.show_this_pc(ui, drives, quick_places, ram, tr, palette, cmds);
            }
            ExplorerLocation::Folder(cur_dir) => {
                self.show_folder_view(ui, &cur_dir, cache, tr, palette, cmds);
            }
        }

        let modal_w = (avail_w - 24.0).clamp(240.0, 420.0);
        self.show_modals(ui.ctx(), cache, modal_w, tr, palette, cmds);
    }

    fn jump_to_address_input(&mut self) {
        let trimmed = self.address_input.trim();
        if trimmed.eq_ignore_ascii_case("este equipo") || trimmed.eq_ignore_ascii_case("this pc") {
            self.navigate_to(ExplorerLocation::ThisPc, true);
            return;
        }
        let p = PathBuf::from(trimmed);
        if p.is_dir() {
            self.navigate_to(ExplorerLocation::Folder(p), true);
        } else {
            self.error_dialog = Some(format!("La carpeta no existe: {trimmed}"));
        }
    }

    fn open_entry(&mut self, path: &Path, cmds: &mut Vec<AppCommand>) {
        if path.is_dir() {
            self.navigate_to(ExplorerLocation::Folder(path.to_path_buf()), true);
        } else if let Err(e) = actions::open_item(path) {
            cmds.push(AppCommand::SetStatus(e));
        }
    }

    fn show_this_pc(
        &mut self,
        ui: &mut egui::Ui,
        drives: &[DriveInfo],
        quick_places: &[QuickPlace],
        ram: RamSnapshot,
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        egui::ScrollArea::vertical()
            .id_salt("this_pc_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail_w = (ui.available_width() - 12.0).max(240.0);
                ui.add_space(4.0);

                // Hero Alan Pino card: Multi-volume ring summary + Quick Actions
                let mut seen_vols: Vec<(u64, u64)> = Vec::new();
                let mut phys_drives: Vec<&DriveInfo> = Vec::new();
                for d in drives {
                    if !d.is_cloud_or_virtual && d.total_bytes > 0 {
                        let key = (d.total_bytes, d.available_bytes);
                        if !seen_vols.contains(&key) {
                            seen_vols.push(key);
                            phys_drives.push(d);
                        }
                    }
                }
                let total_cap: u64 = phys_drives.iter().map(|d| d.total_bytes).sum();
                let total_free: u64 = phys_drives.iter().map(|d| d.available_bytes).sum();
                let total_used = total_cap.saturating_sub(total_free);
                let used_pct = if total_cap > 0 {
                    ((total_used as f64 / total_cap as f64) * 100.0).round() as u32
                } else {
                    0
                };
                let anim_t = ui.input(|i| (i.time as f32 * 1.4).clamp(0.0, 1.0));
                if anim_t < 1.0 {
                    ui.ctx().request_repaint();
                }
                let ease = 1.0 - (1.0 - anim_t).powi(3);
                let palette_seg = [
                    palette.accent_bright,
                    palette.success,
                    palette.warning,
                    egui::Color32::from_rgb(0xB3, 0x88, 0xFF),
                ];
                let mut segments: Vec<(f32, egui::Color32)> = Vec::new();
                if total_cap > 0 {
                    if phys_drives.len() > 1 {
                        for (i, d) in phys_drives.iter().take(4).enumerate() {
                            let used = d.total_bytes.saturating_sub(d.available_bytes);
                            let frac = used as f32 / total_cap as f32;
                            segments.push((frac, palette_seg[i % palette_seg.len()]));
                        }
                    } else {
                        let frac = total_used as f32 / total_cap as f32;
                        segments.push((frac, usage_color(frac, palette)));
                    }
                }
                let pct_txt = format!("{used_pct}%");
                let free_sub = match tr.lang {
                    Lang::Es => format!("Libre: {}", format_bytes(total_free)),
                    Lang::En => format!("Free: {}", format_bytes(total_free)),
                };

                draw_tarjeta_hero(ui, palette, 16, |ui| {
                    let mut hero_body = |ui: &mut egui::Ui| {
                        ui.label(
                            RichText::new(match tr.lang {
                                Lang::Es => "Almacenamiento del equipo",
                                Lang::En => "System Storage",
                            })
                            .font(heading_font(19.0))
                            .strong()
                            .color(palette.text),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} {} {} · {} {}",
                                format_bytes(total_used),
                                match tr.lang {
                                    Lang::Es => "usados de",
                                    Lang::En => "used of",
                                },
                                format_bytes(total_cap),
                                format_bytes(total_free),
                                match tr.lang {
                                    Lang::Es => "disponibles",
                                    Lang::En => "free",
                                },
                            ))
                            .size(13.0)
                            .color(palette.text_muted),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (i, d) in phys_drives.iter().take(4).enumerate() {
                                let c = if phys_drives.len() > 1 {
                                    palette_seg[i % palette_seg.len()]
                                } else {
                                    usage_color(d.used_fraction(), palette)
                                };
                                draw_pill(
                                    ui,
                                    &format!("{} ({}%)", d.mount_point.display(), (d.used_fraction() * 100.0).round() as u32),
                                    palette.surface,
                                    c,
                                );
                            }
                        });
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add(solid_button(
                                    RichText::new(tr.tab_cleaner())
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                    palette.success,
                                ))
                                .clicked()
                            {
                                cmds.push(AppCommand::SwitchToCleanerAndScan);
                            }
                            if ui.add(outline_button(tr.tab_duplicates())).clicked() {
                                cmds.push(AppCommand::SwitchToDuplicatesAndScan(
                                    crate::platform::drives::default_home_dir(),
                                ));
                            }
                            if ui.add(outline_button(tr.tab_software())).clicked() {
                                cmds.push(AppCommand::SwitchToSoftware);
                            }
                            if ui.add(outline_button(tr.tab_transfer())).clicked() {
                                cmds.push(AppCommand::SwitchToTransferSend(Vec::new()));
                            }
                        });
                    };

                    if avail_w >= 540.0 {
                        ui.horizontal(|ui| {
                            draw_anillo(
                                ui,
                                &segments,
                                124.0,
                                14.0,
                                ease,
                                palette,
                                &pct_txt,
                                &free_sub,
                            );
                            ui.add_space(12.0);
                            let body_w = (ui.available_width() - 4.0).max(160.0);
                            ui.vertical(|ui| {
                                ui.set_width(body_w);
                                hero_body(ui);
                            });
                        });
                    } else {
                        ui.vertical_centered(|ui| {
                            draw_anillo(
                                ui,
                                &segments,
                                118.0,
                                13.0,
                                ease,
                                palette,
                                &pct_txt,
                                &free_sub,
                            );
                        });
                        ui.add_space(8.0);
                        hero_body(ui);
                    }
                });

                // System RAM + App DiskPulse memory telemetry card
                if ram.total > 0 || ram.app_rss > 0 {
                    ui.add_space(8.0);
                    let ram_frac = if ram.total > 0 {
                        (ram.used as f32 / ram.total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let ram_col = usage_color(ram_frac, palette);
                    draw_card(ui, avail_w, 12, palette, |ui| {
                        ui.horizontal(|ui| {
                            draw_casilla(ui, 34.0, ram_col, CasillaIcon::Apps);
                            let rw = (ui.available_width() - 6.0).max(120.0);
                            ui.vertical(|ui| {
                                ui.set_width(rw);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(tr.ram_system())
                                            .font(heading_font(14.0))
                                            .strong()
                                            .color(palette.text),
                                    );
                                    if ram.total > 0 {
                                        let pct = (ram_frac * 100.0).round() as u32;
                                        ui.label(
                                            RichText::new(format!(
                                                "{} / {} ({}%)",
                                                format_bytes(ram.used),
                                                format_bytes(ram.total),
                                                pct,
                                            ))
                                            .size(12.5)
                                            .strong()
                                            .color(ram_col),
                                        );
                                    }
                                    if ram.app_rss > 0 {
                                        ui.label(
                                            RichText::new(format!("· App DiskPulse: {}", format_bytes(ram.app_rss)))
                                                .size(12.0)
                                                .color(palette.text_muted),
                                        );
                                    }
                                });
                                if ram.total > 0 {
                                    ui.add_space(4.0);
                                    draw_bar(ui, ram_frac, rw, 8.0, ram_col, palette, None);
                                }
                            });
                        });
                    });
                }

                ui.add_space(12.0);

                // Section 1: Quick Access in a clean responsive grid (NEVER overflows!)
                ui.label(
                    RichText::new(tr.quick_access())
                        .font(heading_font(16.0))
                        .strong()
                        .color(palette.text),
                );
                ui.add_space(4.0);

                let qa_cols = if avail_w >= 820.0 {
                    4
                } else if avail_w >= 540.0 {
                    3
                } else {
                    2
                };
                let qa_gap = 8.0;
                let qa_w = ((avail_w - qa_gap * (qa_cols as f32 - 1.0)) / qa_cols as f32).floor();

                for chunk in quick_places.chunks(qa_cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = qa_gap;
                        for qp in chunk {
                            let lbl = match tr.lang {
                                Lang::Es => qp.label_es,
                                Lang::En => qp.label_en,
                            };
                            draw_card(ui, qa_w, 9, palette, |ui| {
                                ui.horizontal(|ui| {
                                    draw_casilla(ui, 30.0, palette.folder_amber, CasillaIcon::Folder);
                                    let btn_w = (ui.available_width() - 4.0).max(60.0);
                                    if ui
                                        .add_sized(
                                            [btn_w, 24.0],
                                            egui::Button::new(RichText::new(lbl).strong())
                                                .frame(false)
                                                .truncate(),
                                        )
                                        .clicked()
                                    {
                                        self.navigate_to(
                                            ExplorerLocation::Folder(qp.path.clone()),
                                            true,
                                        );
                                    }
                                });
                            });
                        }
                    });
                    ui.add_space(4.0);
                }

                ui.add_space(12.0);

                // Section 2: Devices and Drives (Alan Pino rounded drawer cards!)
                ui.label(
                    RichText::new(tr.drives_title())
                        .font(heading_font(16.0))
                        .strong()
                        .color(palette.text),
                );
                ui.add_space(4.0);

                let drv_cols = if avail_w >= 660.0 { 2 } else { 1 };
                let drv_gap = 10.0;
                let drv_w =
                    ((avail_w - drv_gap * (drv_cols as f32 - 1.0)) / drv_cols as f32).floor();

                for chunk in drives.chunks(drv_cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = drv_gap;
                        for drive in chunk {
                            draw_card(ui, drv_w, 12, palette, |ui| {
                                let inner_w = ui.available_width();
                                let accent = if drive.is_cloud_or_virtual {
                                    palette.success
                                } else {
                                    usage_color(drive.used_fraction(), palette)
                                };

                                // Header row: casilla icon + drive name + badge
                                ui.horizontal(|ui| {
                                    draw_casilla(ui, 32.0, accent, CasillaIcon::Drive);
                                    let name_w = (inner_w - 102.0).max(90.0);
                                    ui.add_sized(
                                        [name_w, 20.0],
                                        egui::Label::new(
                                            RichText::new(&drive.name)
                                                .size(14.0)
                                                .strong()
                                                .color(palette.text),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if drive.is_cloud_or_virtual {
                                                draw_pill(
                                                    ui,
                                                    "CLOUD",
                                                    palette.accent_soft,
                                                    palette.accent,
                                                );
                                            } else if drive.is_removable {
                                                draw_pill(
                                                    ui,
                                                    "USB",
                                                    palette.surface_alt,
                                                    palette.warning,
                                                );
                                            } else {
                                                draw_pill(
                                                    ui,
                                                    &drive.fs_type,
                                                    palette.surface_alt,
                                                    palette.text_muted,
                                                );
                                            }
                                        },
                                    );
                                });

                                // Subtitle: mount path
                                ui.label(
                                    RichText::new(drive.mount_point.to_string_lossy().as_ref())
                                        .size(11.5)
                                        .color(palette.text_muted),
                                );

                                ui.add_space(4.0);

                                // Capacity bar + usage stats
                                if drive.total_bytes > 0 {
                                    let frac = drive.used_fraction();
                                    let pct_lbl = format!("{:.0}%", frac * 100.0);
                                    draw_bar(
                                        ui,
                                        frac,
                                        inner_w,
                                        14.0,
                                        accent,
                                        palette,
                                        Some(&pct_lbl),
                                    );
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "{} {} {} {}",
                                            format_bytes(drive.available_bytes),
                                            match tr.lang {
                                                Lang::Es => "disponibles de",
                                                Lang::En => "free of",
                                            },
                                            format_bytes(drive.total_bytes),
                                            ""
                                        ))
                                        .size(12.0)
                                        .color(palette.text_muted),
                                    );
                                }

                                ui.add_space(6.0);

                                // Action buttons cleanly side-by-side (never wrap vertically!)
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .add(solid_button(
                                            RichText::new(tr.open())
                                                .strong()
                                                .color(egui::Color32::WHITE),
                                            palette.accent,
                                        ))
                                        .clicked()
                                    {
                                        self.navigate_to(
                                            ExplorerLocation::Folder(drive.mount_point.clone()),
                                            true,
                                        );
                                    }
                                    if ui.add(outline_button(tr.calc_sizes())).clicked() {
                                        cmds.push(AppCommand::OpenExplorerAndAnalyze(
                                            drive.mount_point.clone(),
                                        ));
                                    }
                                });
                            });
                        }
                    });
                    ui.add_space(6.0);
                }

                ui.add_space(10.0);

                // Section 3: Maintenance Tools Cards
                ui.label(
                    RichText::new(tr.tools_title())
                        .font(heading_font(16.0))
                        .strong()
                        .color(palette.text),
                );
                ui.add_space(4.0);

                let tool_cols = if avail_w >= 860.0 {
                    5
                } else if avail_w >= 620.0 {
                    3
                } else {
                    1
                };
                let tool_w =
                    ((avail_w - drv_gap * (tool_cols as f32 - 1.0)) / tool_cols as f32).floor();
                let tools: [(&str, &str, egui::Color32, u8); 5] = [
                    (
                        tr.tab_cleaner(),
                        match tr.lang {
                            Lang::Es => "Temporales, cachés y logs seguros",
                            Lang::En => "Temp files, caches and safe logs",
                        },
                        palette.success,
                        0,
                    ),
                    (
                        tr.tab_duplicates(),
                        match tr.lang {
                            Lang::Es => "Encuentra copias idénticas con BLAKE3",
                            Lang::En => "Find identical copies via BLAKE3",
                        },
                        palette.accent,
                        1,
                    ),
                    (
                        tr.tab_empty(),
                        match tr.lang {
                            Lang::Es => "Limpia directorios vacíos rápidamente",
                            Lang::En => "Clean up empty directories fast",
                        },
                        palette.warning,
                        2,
                    ),
                    (
                        tr.tab_software(),
                        match tr.lang {
                            Lang::Es => "Programas instalados, peso y desinstalador",
                            Lang::En => "Installed programs, sizes & uninstall",
                        },
                        palette.accent_bright,
                        3,
                    ),
                    (
                        tr.tab_transfer(),
                        match tr.lang {
                            Lang::Es => "Comparte por Wi-Fi con LocalSend / Android",
                            Lang::En => "Share over Wi-Fi with LocalSend / Android",
                        },
                        palette.success,
                        4,
                    ),
                ];

                for chunk in tools.chunks(tool_cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = drv_gap;
                        for &(title, desc, col, kind) in chunk {
                            draw_card(ui, tool_w, 12, palette, |ui| {
                                let icon = match kind {
                                    0 => CasillaIcon::Clean,
                                    1 => CasillaIcon::Duplicates,
                                    2 => CasillaIcon::Trash,
                                    3 => CasillaIcon::Apps,
                                    _ => CasillaIcon::Swap,
                                };
                                ui.horizontal(|ui| {
                                    draw_casilla(ui, 34.0, col, icon);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(title)
                                                .font(heading_font(14.0))
                                                .strong()
                                                .color(col),
                                        );
                                        ui.label(
                                            RichText::new(desc)
                                                .size(11.5)
                                                .color(palette.text_muted),
                                        );
                                    });
                                });
                                ui.add_space(6.0);
                                let action_lbl = if kind >= 3 { tr.open() } else { tr.scan() };
                                if ui
                                    .add(solid_button(
                                        RichText::new(action_lbl)
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                        col,
                                    ))
                                    .clicked()
                                {
                                    let home = crate::platform::drives::default_home_dir();
                                    match kind {
                                        0 => cmds.push(AppCommand::SwitchToCleanerAndScan),
                                        1 => cmds.push(AppCommand::SwitchToDuplicatesAndScan(home)),
                                        2 => cmds.push(AppCommand::SwitchToEmptyAndScan(home)),
                                        3 => cmds.push(AppCommand::SwitchToSoftware),
                                        _ => cmds.push(AppCommand::SwitchToTransferSend(Vec::new())),
                                    }
                                }
                            });
                        }
                    });
                    ui.add_space(6.0);
                }
            });
    }

    fn show_folder_view(
        &mut self,
        ui: &mut egui::Ui,
        cur_dir: &Path,
        cache: &mut AsyncImageCache,
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        if self.scan_result.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.sub_tab, ExplorerSubTab::Contents, tr.view_contents());
                ui.selectable_value(
                    &mut self.sub_tab,
                    ExplorerSubTab::LargestFiles,
                    tr.view_largest(),
                );
                ui.selectable_value(&mut self.sub_tab, ExplorerSubTab::FileTypes, tr.view_types());
                if let Some(res) = &self.scan_result {
                    ui.separator();
                    ui.label(
                        RichText::new(format!(
                            "{}: {} ({} archivos)",
                            res.root_path.display(),
                            format_bytes(res.total_size()),
                            format_count(res.total_files())
                        ))
                        .size(12.0)
                        .color(palette.text_muted),
                    );
                }
            });
            ui.add_space(4.0);
        }

        match self.sub_tab {
            ExplorerSubTab::Contents => self.show_details_table(ui, cur_dir, cache, tr, palette, cmds),
            ExplorerSubTab::LargestFiles => self.show_largest_files(ui, cache, tr, palette, cmds),
            ExplorerSubTab::FileTypes => self.show_file_types(ui, tr, palette),
        }
    }

    fn show_details_table(
        &mut self,
        ui: &mut egui::Ui,
        _cur_dir: &Path,
        cache: &mut AsyncImageCache,
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        let filter = self.search_text.trim().to_ascii_lowercase();
        let mut rows: Vec<DirRow> = self
            .entries
            .iter()
            .filter(|r| filter.is_empty() || r.name.to_ascii_lowercase().contains(&filter))
            .cloned()
            .collect();

        rows.sort_by(|a, b| {
            if self.sort_col == SortCol::Name && a.is_dir != b.is_dir {
                return b.is_dir.cmp(&a.is_dir);
            }
            let ord = match self.sort_col {
                SortCol::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortCol::Size => a.size.unwrap_or(0).cmp(&b.size.unwrap_or(0)),
                SortCol::Type => tr
                    .category_name(a.category)
                    .cmp(tr.category_name(b.category)),
                SortCol::Modified => a.modified_unix.cmp(&b.modified_unix),
            };
            if self.sort_desc { ord.reverse() } else { ord }
        });

        let parent_total = rows.iter().filter_map(|r| r.size).sum::<u64>().max(1);

        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                let avail = ui.available_width().max(240.0);
                let show_type = avail >= 760.0;
                let show_date = avail >= 520.0;
                let size_w = if avail >= 760.0 {
                    160.0
                } else if avail >= 520.0 {
                    120.0
                } else {
                    85.0
                };
                let type_w = if show_type { 130.0 } else { 0.0 };
                let date_w = if show_date { 120.0 } else { 0.0 };
                let fixed_left = 54.0;
                let name_w = (avail - fixed_left - size_w - type_w - date_w - 28.0).max(100.0);

                let all_selected =
                    !rows.is_empty() && rows.iter().all(|r| self.selected_paths.contains(&r.path));
                let mut select_all_toggle = all_selected;

                ui.horizontal(|ui| {
                    if ui.checkbox(&mut select_all_toggle, "").changed() {
                        if select_all_toggle {
                            for r in &rows {
                                self.selected_paths.insert(r.path.clone());
                            }
                        } else {
                            self.selected_paths.clear();
                        }
                    }

                    let mut col_btn = |ui: &mut egui::Ui, col: SortCol, label: &str, w: f32| {
                        let arrow = if self.sort_col == col {
                            if self.sort_desc { " v" } else { " ^" }
                        } else {
                            ""
                        };
                        if ui
                            .add_sized(
                                [w, 22.0],
                                egui::Button::new(RichText::new(format!("{label}{arrow}")).strong())
                                    .frame(false),
                            )
                            .clicked()
                        {
                            if self.sort_col == col {
                                self.sort_desc = !self.sort_desc;
                            } else {
                                self.sort_col = col;
                                self.sort_desc = col == SortCol::Size;
                            }
                        }
                    };

                    col_btn(ui, SortCol::Name, tr.col_name(), name_w + 18.0);
                    col_btn(ui, SortCol::Size, tr.col_size(), size_w);
                    if show_type {
                        col_btn(ui, SortCol::Type, tr.col_type(), type_w);
                    }
                    if show_date {
                        col_btn(ui, SortCol::Modified, tr.col_modified(), date_w);
                    }
                });
                ui.separator();

                if rows.is_empty() {
                    ui.add_space(16.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(match tr.lang {
                                Lang::Es => "Esta carpeta está vacía.",
                                Lang::En => "This folder is empty.",
                            })
                            .color(palette.text_muted),
                        );
                    });
                    return;
                }

                let mut nav_target: Option<PathBuf> = None;
                let mut open_file_target: Option<PathBuf> = None;
                let mut ctx_action: Option<ContextAction> = None;
                let row_h = 26.0;

                egui::ScrollArea::vertical()
                    .id_salt("explorer_details_scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, row_h, rows.len(), |ui, range| {
                        for idx in range {
                            let row = &rows[idx];
                            let is_sel = self.selected_paths.contains(&row.path);
                            let bg = if is_sel {
                                palette.row_selected
                            } else if idx % 2 == 1 {
                                palette.surface_alt
                            } else {
                                palette.surface
                            };

                            egui::Frame::new()
                                .fill(bg)
                                .corner_radius(CornerRadius::same(3))
                                .inner_margin(Margin::symmetric(2, 2))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let mut checked = is_sel;
                                        if ui.checkbox(&mut checked, "").changed() {
                                            if checked {
                                                self.selected_paths.insert(row.path.clone());
                                            } else {
                                                self.selected_paths.remove(&row.path);
                                            }
                                        }

                                        let thumb_resp = draw_desktop_thumb(
                                            ui,
                                            cache,
                                            palette,
                                            &row.path,
                                            row.is_dir,
                                            row.category,
                                            18.0,
                                        );
                                        if thumb_resp.clicked() && supports_preview(&row.path, row.is_dir) {
                                            self.preview_item = Some(PreviewItem {
                                                path: row.path.clone(),
                                                name: row.name.clone(),
                                                size: row.size.unwrap_or(0),
                                                modified_unix: row.modified_unix,
                                                category: row.category,
                                            });
                                        }

                                        let resp = ui.add_sized(
                                            [name_w, row_h - 6.0],
                                            egui::Button::new(
                                                RichText::new(&row.name).color(palette.text),
                                            )
                                            .frame(false)
                                            .truncate(),
                                        );
                                        if resp.clicked() {
                                            let ctrl = ui
                                                .input(|i| i.modifiers.ctrl || i.modifiers.command);
                                            if ctrl {
                                                if is_sel {
                                                    self.selected_paths.remove(&row.path);
                                                } else {
                                                    self.selected_paths.insert(row.path.clone());
                                                }
                                            } else {
                                                self.selected_paths.clear();
                                                self.selected_paths.insert(row.path.clone());
                                            }
                                        }
                                        if resp.double_clicked() {
                                            if row.is_dir {
                                                nav_target = Some(row.path.clone());
                                            } else {
                                                open_file_target = Some(row.path.clone());
                                            }
                                        }

                                        resp.context_menu(|ui| {
                                            if supports_preview(&row.path, row.is_dir)
                                                && ui.button(tr.preview_title()).clicked()
                                            {
                                                ctx_action = Some(ContextAction::Preview(row.clone()));
                                                ui.close();
                                            }
                                            if ui.button(tr.open()).clicked() {
                                                ctx_action =
                                                    Some(ContextAction::Open(row.path.clone()));
                                                ui.close();
                                            }
                                            if ui.button(tr.open_system()).clicked() {
                                                ctx_action = Some(ContextAction::OpenSystem(
                                                    row.path.clone(),
                                                ));
                                                ui.close();
                                            }
                                            if !row.is_dir && ui.button("Enviar por Wi-Fi (LocalSend)").clicked() {
                                                ctx_action = Some(ContextAction::SendLan(row.path.clone()));
                                                ui.close();
                                            }
                                            ui.separator();
                                            if ui.button(tr.copy()).clicked() {
                                                ctx_action =
                                                    Some(ContextAction::Copy(row.path.clone()));
                                                ui.close();
                                            }
                                            if ui.button(tr.cut()).clicked() {
                                                ctx_action =
                                                    Some(ContextAction::Cut(row.path.clone()));
                                                ui.close();
                                            }
                                            if ui.button(tr.rename()).clicked() {
                                                ctx_action =
                                                    Some(ContextAction::Rename(row.path.clone()));
                                                ui.close();
                                            }
                                            if ui.button(tr.copy_path()).clicked() {
                                                ui.ctx()
                                                    .copy_text(row.path.to_string_lossy().to_string());
                                                ui.close();
                                            }
                                            ui.separator();
                                            if ui.button(tr.move_to_trash()).clicked()
                                            {
                                                ctx_action = Some(ContextAction::Trash(
                                                    row.path.clone(),
                                                    row.size.unwrap_or(0),
                                                ));
                                                ui.close();
                                            }
                                            if ui
                                                .button(
                                                    RichText::new(tr.delete_perm())
                                                        .color(palette.danger),
                                                )
                                                .clicked()
                                            {
                                                ctx_action = Some(ContextAction::DeletePerm(
                                                    row.path.clone(),
                                                    row.size.unwrap_or(0),
                                                ));
                                                ui.close();
                                            }
                                            ui.separator();
                                            if ui.button(tr.properties()).clicked() {
                                                ctx_action =
                                                    Some(ContextAction::Properties(row.clone()));
                                                ui.close();
                                            }
                                        });

                                        ui.allocate_ui_with_layout(
                                            egui::vec2(size_w, row_h - 6.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                if let Some(sz) = row.size {
                                                    if self.scan_result.is_some() && size_w >= 140.0
                                                    {
                                                        let pct = (sz as f32 / parent_total as f32)
                                                            .clamp(0.0, 1.0);
                                                        let txt = format!(
                                                            "{} ({:.0}%)",
                                                            format_bytes(sz),
                                                            pct * 100.0
                                                        );
                                                        draw_bar(
                                                            ui,
                                                            pct,
                                                            size_w - 6.0,
                                                            16.0,
                                                            if row.is_dir {
                                                                palette.accent
                                                            } else {
                                                                palette.success
                                                            },
                                                            palette,
                                                            Some(&txt),
                                                        );
                                                    } else {
                                                        ui.label(
                                                            RichText::new(format_bytes(sz))
                                                                .size(12.0)
                                                                .color(palette.text),
                                                        );
                                                    }
                                                } else {
                                                    ui.label(
                                                        RichText::new("--")
                                                            .size(12.0)
                                                            .color(palette.text_muted),
                                                    );
                                                }
                                            },
                                        );

                                        if show_type {
                                            let type_txt = if row.is_dir {
                                                match tr.lang {
                                                    Lang::Es => "Carpeta",
                                                    Lang::En => "Folder",
                                                }
                                            } else {
                                                tr.category_name(row.category)
                                            };
                                            ui.add_sized(
                                                [type_w, row_h - 6.0],
                                                egui::Label::new(
                                                    RichText::new(type_txt)
                                                        .size(11.5)
                                                        .color(palette.text_muted),
                                                )
                                                .truncate(),
                                            );
                                        }

                                        if show_date {
                                            ui.add_sized(
                                                [date_w, row_h - 6.0],
                                                egui::Label::new(
                                                    RichText::new(format_unix_date(
                                                        row.modified_unix,
                                                    ))
                                                    .size(11.0)
                                                    .color(palette.text_muted),
                                                ),
                                            );
                                        }
                                    });
                                });
                        }
                    });

                if let Some(dir) = nav_target {
                    self.navigate_to(ExplorerLocation::Folder(dir), true);
                }
                if let Some(f) = open_file_target {
                    self.open_entry(&f, cmds);
                }
                if let Some(act) = ctx_action {
                    match act {
                        ContextAction::Preview(row) => {
                            self.preview_item = Some(PreviewItem {
                                path: row.path,
                                name: row.name,
                                size: row.size.unwrap_or(0),
                                modified_unix: row.modified_unix,
                                category: row.category,
                            });
                        }
                        ContextAction::SendLan(p) => {
                            cmds.push(AppCommand::SwitchToTransferSend(vec![p]));
                        }
                        ContextAction::Open(p) => self.open_entry(&p, cmds),
                        ContextAction::OpenSystem(p) => {
                            if let Err(e) = actions::open_location(&p) {
                                self.error_dialog = Some(e);
                            }
                        }
                        ContextAction::Copy(p) => {
                            self.clipboard = Some(Clipboard {
                                paths: vec![p],
                                cut: false,
                            });
                        }
                        ContextAction::Cut(p) => {
                            self.clipboard = Some(Clipboard {
                                paths: vec![p],
                                cut: true,
                            });
                        }
                        ContextAction::Rename(p) => {
                            self.rename_input = p
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_default();
                            self.rename_target = Some(p);
                        }
                        ContextAction::Trash(p, sz) => {
                            cmds.push(AppCommand::PromptDelete {
                                description: p.to_string_lossy().to_string(),
                                paths: vec![p],
                                total_bytes: sz,
                                to_trash: true,
                            });
                        }
                        ContextAction::DeletePerm(p, sz) => {
                            cmds.push(AppCommand::PromptDelete {
                                description: p.to_string_lossy().to_string(),
                                paths: vec![p],
                                total_bytes: sz,
                                to_trash: false,
                            });
                        }
                        ContextAction::Properties(row) => {
                            let sz = row
                                .size
                                .unwrap_or_else(|| actions::compute_entry_size(&row.path));
                            let readonly = std::fs::symlink_metadata(&row.path)
                                .map(|m| m.permissions().readonly())
                                .unwrap_or(false);
                            self.properties_info = Some(PropertiesInfo {
                                name: row.name,
                                path: row.path,
                                is_dir: row.is_dir,
                                size: sz,
                                modified_unix: row.modified_unix,
                                readonly,
                            });
                        }
                    }
                }
            });
    }

    fn show_largest_files(
        &mut self,
        ui: &mut egui::Ui,
        cache: &mut AsyncImageCache,
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        let Some(res) = &self.scan_result else { return };
        let filter = self.search_text.trim().to_ascii_lowercase();
        let filtered: Vec<_> = res
            .top_files
            .iter()
            .filter(|f| {
                filter.is_empty()
                    || f.path
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .contains(&filter)
            })
            .cloned()
            .collect();

        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                let avail = ui.available_width().max(240.0);
                let show_cat = avail >= 600.0;
                let cat_w = if show_cat { 130.0 } else { 0.0 };
                let path_w = (avail - 48.0 - 85.0 - cat_w - 24.0).max(100.0);

                egui::ScrollArea::vertical()
                    .id_salt("explorer_largest_scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, 26.0, filtered.len(), |ui, range| {
                        for idx in range {
                            let f = &filtered[idx];
                            let is_sel = self.selected_paths.contains(&f.path);
                            let bg = if is_sel {
                                palette.row_selected
                            } else if idx % 2 == 1 {
                                palette.surface_alt
                            } else {
                                palette.surface
                            };
                            egui::Frame::new()
                                .fill(bg)
                                .inner_margin(Margin::symmetric(2, 2))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let mut checked = is_sel;
                                        if ui.checkbox(&mut checked, "").changed() {
                                            if checked {
                                                self.selected_paths.insert(f.path.clone());
                                            } else {
                                                self.selected_paths.remove(&f.path);
                                            }
                                        }
                                        if draw_desktop_thumb(
                                            ui,
                                            cache,
                                            palette,
                                            &f.path,
                                            false,
                                            f.category,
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
                                            self.preview_item = Some(PreviewItem {
                                                path: f.path.clone(),
                                                name,
                                                size: f.size,
                                                modified_unix: f.modified_unix,
                                                category: f.category,
                                            });
                                        }
                                        ui.add_sized(
                                            [85.0, 20.0],
                                            egui::Label::new(
                                                RichText::new(format_bytes(f.size))
                                                    .strong()
                                                    .color(palette.accent),
                                            ),
                                        );
                                        if show_cat {
                                            ui.add_sized(
                                                [cat_w, 20.0],
                                                egui::Label::new(
                                                    RichText::new(tr.category_name(f.category))
                                                        .size(11.0)
                                                        .color(f.category.color()),
                                                )
                                                .truncate(),
                                            );
                                        }
                                        let p_str = f.path.to_string_lossy().to_string();
                                        let resp = ui.add_sized(
                                            [path_w, 20.0],
                                            egui::Button::new(RichText::new(&p_str).size(12.0))
                                                .frame(false)
                                                .truncate(),
                                        );
                                        if resp.clicked() {
                                            self.selected_paths.clear();
                                            self.selected_paths.insert(f.path.clone());
                                        }
                                        resp.context_menu(|ui| {
                                            if ui.button(tr.open_system()).clicked()
                                            {
                                                let _ = actions::open_location(&f.path);
                                                ui.close();
                                            }
                                            if ui.button(tr.copy_path()).clicked() {
                                                ui.ctx().copy_text(p_str.clone());
                                                ui.close();
                                            }
                                            if ui.button(tr.delete_perm()).clicked() {
                                                cmds.push(AppCommand::PromptDelete {
                                                    paths: vec![f.path.clone()],
                                                    total_bytes: f.size,
                                                    to_trash: false,
                                                    description: p_str.clone(),
                                                });
                                                ui.close();
                                            }
                                        });
                                    });
                                });
                        }
                    });
            });
    }

    fn show_file_types(&self, ui: &mut egui::Ui, tr: &Tr, palette: Palette) {
        let Some(res) = &self.scan_result else { return };
        let total = res.total_size().max(1);

        let mut rows: Vec<(FileCategory, u64, u64)> = FileCategory::ALL
            .iter()
            .enumerate()
            .map(|(idx, &cat)| (cat, res.type_stats[idx].size, res.type_stats[idx].count))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1));

        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    let bar_w = ui.available_width().max(180.0);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(bar_w, 24.0), egui::Sense::hover());
                    let painter = ui.painter();
                    painter.rect_filled(rect, CornerRadius::same(4), palette.surface_alt);
                    let mut cur_x = rect.left();
                    for (cat, sz, _) in &rows {
                        let w = (*sz as f32 / total as f32) * rect.width();
                        if w >= 1.5 {
                            let seg = egui::Rect::from_min_size(
                                egui::pos2(cur_x, rect.top()),
                                egui::vec2(w, rect.height()),
                            );
                            painter.rect_filled(seg, CornerRadius::ZERO, cat.color());
                            cur_x += w;
                        }
                    }
                    painter.rect_stroke(
                        rect,
                        CornerRadius::same(4),
                        Stroke::new(1.0, palette.border),
                        egui::StrokeKind::Inside,
                    );

                    ui.add_space(8.0);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let avail = ui.available_width().max(220.0);
                        for (cat, sz, count) in rows {
                            let pct = sz as f32 / total as f32;
                            ui.horizontal_wrapped(|ui| {
                                let (dot, _) = ui.allocate_exact_size(
                                    egui::vec2(12.0, 12.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .rect_filled(dot, CornerRadius::same(3), cat.color());
                                ui.add_sized(
                                    [160.0, 20.0],
                                    egui::Label::new(
                                        RichText::new(tr.category_name(cat)).strong(),
                                    )
                                    .truncate(),
                                );
                                ui.add_sized(
                                    [85.0, 20.0],
                                    egui::Label::new(RichText::new(format_bytes(sz)).strong()),
                                );
                                let bw = (avail - 360.0).clamp(80.0, 260.0);
                                let lbl = format!("{:.1}%", pct * 100.0);
                                draw_bar(ui, pct, bw, 16.0, cat.color(), palette, Some(&lbl));
                                ui.label(
                                    RichText::new(format!("{} files", format_count(count)))
                                        .size(11.5)
                                        .color(palette.text_muted),
                                );
                            });
                            ui.add_space(4.0);
                        }
                    });
                });
            });
    }

    fn show_modals(
        &mut self,
        ctx: &egui::Context,
        cache: &mut AsyncImageCache,
        modal_w: f32,
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        if let Some(prev) = self.preview_item.clone() {
            let is_sel = self.selected_paths.contains(&prev.path);
            match show_preview_modal(ctx, cache, palette, tr, &prev, Some(is_sel)) {
                PreviewAction::None => {}
                PreviewAction::ToggleSelect => {
                    if is_sel {
                        self.selected_paths.remove(&prev.path);
                    } else {
                        self.selected_paths.insert(prev.path.clone());
                    }
                }
                PreviewAction::Close => self.preview_item = None,
            }
        }
        if self.new_folder_open {
            let mut close = false;
            let mut create = false;
            egui::Window::new(tr.new_folder())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_max_width(modal_w.min(360.0));
                    ui.label(match tr.lang {
                        Lang::Es => "Nombre de la nueva carpeta:",
                        Lang::En => "New folder name:",
                    });
                    let resp = ui.text_edit_singleline(&mut self.new_folder_name);
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        create = true;
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(outline_button(tr.cancel())).clicked() {
                            close = true;
                        }
                        if ui
                            .add(solid_button(
                                RichText::new(tr.confirm()).color(egui::Color32::WHITE),
                                palette.accent,
                            ))
                            .clicked()
                        {
                            create = true;
                        }
                    });
                });
            if create && let ExplorerLocation::Folder(dir) = &self.location {
                match actions::create_folder(dir, &self.new_folder_name) {
                    Ok(p) => {
                        self.reload_entries();
                        self.selected_paths.clear();
                        self.selected_paths.insert(p);
                        cmds.push(AppCommand::SetStatus("Carpeta creada".to_string()));
                    }
                    Err(e) => self.error_dialog = Some(e),
                }
                close = true;
            }
            if close {
                self.new_folder_open = false;
            }
        }

        if let Some(target) = self.rename_target.clone() {
            let mut close = false;
            let mut apply = false;
            egui::Window::new(tr.rename())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_max_width(modal_w.min(360.0));
                    ui.label(match tr.lang {
                        Lang::Es => "Nuevo nombre:",
                        Lang::En => "New name:",
                    });
                    let resp = ui.text_edit_singleline(&mut self.rename_input);
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        apply = true;
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(outline_button(tr.cancel())).clicked() {
                            close = true;
                        }
                        if ui
                            .add(solid_button(
                                RichText::new(tr.confirm()).color(egui::Color32::WHITE),
                                palette.accent,
                            ))
                            .clicked()
                        {
                            apply = true;
                        }
                    });
                });
            if apply {
                match actions::rename_item(&target, &self.rename_input) {
                    Ok(new_p) => {
                        self.reload_entries();
                        self.selected_paths.clear();
                        self.selected_paths.insert(new_p);
                        cmds.push(AppCommand::SetStatus("Elemento renombrado".to_string()));
                    }
                    Err(e) => self.error_dialog = Some(e),
                }
                close = true;
            }
            if close {
                self.rename_target = None;
            }
        }

        if let Some(info) = self.properties_info.clone() {
            let mut close = false;
            egui::Window::new(tr.properties())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_max_width(modal_w);
                    ui.label(RichText::new(&info.name).size(15.0).strong());
                    ui.separator();
                    ui.label(format!(
                        "{}: {}",
                        tr.col_type(),
                        if info.is_dir { "Carpeta" } else { "Archivo" }
                    ));
                    ui.label(format!(
                        "{}: {}",
                        match tr.lang {
                            Lang::Es => "Ubicación",
                            Lang::En => "Location",
                        },
                        info.path.display()
                    ));
                    ui.label(format!("{}: {}", tr.col_size(), format_bytes(info.size)));
                    ui.label(format!(
                        "{}: {}",
                        tr.col_modified(),
                        format_unix_date(info.modified_unix)
                    ));
                    ui.label(format!(
                        "Solo lectura: {}",
                        if info.readonly { "Sí" } else { "No" }
                    ));
                    ui.add_space(8.0);
                    if ui.add(outline_button(tr.close())).clicked() {
                        close = true;
                    }
                });
            if close {
                self.properties_info = None;
            }
        }

        if let Some(err) = self.error_dialog.clone() {
            let mut close = false;
            egui::Window::new("Error")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_max_width(modal_w);
                    ui.label(RichText::new(err).color(palette.danger));
                    ui.add_space(8.0);
                    if ui.add(outline_button(tr.close())).clicked() {
                        close = true;
                    }
                });
            if close {
                self.error_dialog = None;
            }
        }
    }
}

enum ContextAction {
    Preview(DirRow),
    SendLan(PathBuf),
    Open(PathBuf),
    OpenSystem(PathBuf),
    Copy(PathBuf),
    Cut(PathBuf),
    Rename(PathBuf),
    Trash(PathBuf, u64),
    DeletePerm(PathBuf, u64),
    Properties(DirRow),
}
