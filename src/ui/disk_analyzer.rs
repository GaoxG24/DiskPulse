use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

use egui::{CornerRadius, Margin, RichText, Stroke};

use crate::i18n::Tr;
use crate::platform::{actions, drives::DriveInfo};
use crate::scanner::disk::{DirectFileEntry, DiskScanProgress, DiskScanResult, run_disk_scan};
use crate::theme::{Palette, draw_bar, draw_pill};
use crate::ui::AppCommand;
use crate::utils::{FileCategory, format_bytes, format_count, format_duration, format_unix_date};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalyzerSubTab {
    Contents,
    LargestFiles,
    FileTypes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortColumn {
    Name,
    Size,
    Files,
    Modified,
}

pub struct DiskAnalyzerState {
    pub target_path: String,
    pub stay_on_fs: bool,
    pub scanning: bool,
    pub cancel_flag: Option<Arc<AtomicBool>>,
    pub progress: DiskScanProgress,
    rx: Option<Receiver<DiskScanResult>>,
    pub result: Option<DiskScanResult>,
    pub selected_node: u32,
    pub expanded_nodes: HashSet<u32>,
    cached_files_node: Option<u32>,
    cached_direct_files: Vec<DirectFileEntry>,
    pub sub_tab: AnalyzerSubTab,
    pub filter_text: String,
    sort_col: SortColumn,
    sort_desc: bool,
}

impl DiskAnalyzerState {
    pub fn new(default_path: PathBuf) -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(0);
        Self {
            target_path: default_path.to_string_lossy().to_string(),
            stay_on_fs: true,
            scanning: false,
            cancel_flag: None,
            progress: DiskScanProgress::default(),
            rx: None,
            result: None,
            selected_node: 0,
            expanded_nodes: expanded,
            cached_files_node: None,
            cached_direct_files: Vec::new(),
            sub_tab: AnalyzerSubTab::Contents,
            filter_text: String::new(),
            sort_col: SortColumn::Size,
            sort_desc: true,
        }
    }

    pub fn start_scan(&mut self, ctx: &egui::Context) {
        if self.scanning {
            if let Some(c) = &self.cancel_flag {
                c.store(true, Ordering::Relaxed);
            }
        }
        let path = PathBuf::from(self.target_path.trim());
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = DiskScanProgress::default();
        let (tx, rx) = mpsc::channel();

        self.scanning = true;
        self.cancel_flag = Some(cancel.clone());
        self.progress = progress.clone();
        self.rx = Some(rx);
        self.cached_files_node = None;
        self.cached_direct_files.clear();

        let stay_on_fs = self.stay_on_fs;
        let ctx_clone = ctx.clone();
        std::thread::spawn(move || {
            let res = run_disk_scan(path, stay_on_fs, cancel, progress);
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
                "{} archivos, {} carpetas en {}",
                format_count(res.total_files()),
                format_count(res.total_folders()),
                format_duration(res.elapsed)
            );
            self.scanning = false;
            self.rx = None;
            self.cancel_flag = None;
            self.selected_node = 0;
            self.expanded_nodes.clear();
            self.expanded_nodes.insert(0);
            self.cached_files_node = None;
            self.cached_direct_files = res.read_direct_files(0);
            self.cached_files_node = Some(0);
            self.result = Some(res);
            return Some(msg);
        }
        None
    }

    pub fn notify_deleted_path(&mut self, deleted_path: &std::path::Path) {
        let Some(res) = &mut self.result else { return };
        // Check if deleted_path matches a child folder of selected_node or selected_node itself
        let mut matched_dir_id: Option<u32> = None;
        if let Some(sel) = res.nodes.get(self.selected_node as usize) {
            for &cid in &sel.children {
                if res.node_path(cid) == deleted_path {
                    matched_dir_id = Some(cid);
                    break;
                }
            }
        }
        if let Some(did) = matched_dir_id {
            res.subtract_removed_dir(did);
        } else if let Some(idx) = self
            .cached_direct_files
            .iter()
            .position(|f| f.path == deleted_path)
        {
            let f = self.cached_direct_files.remove(idx);
            res.subtract_removed_file(self.selected_node, &f.path, f.size);
        } else {
            // Possibly deleted from Top Largest Files tab
            if let Some(tf_idx) = res.top_files.iter().position(|f| f.path == deleted_path) {
                res.top_files.remove(tf_idx);
            }
            self.cached_files_node = None;
        }
    }

    fn ensure_direct_files(&mut self) {
        if self.cached_files_node == Some(self.selected_node) {
            return;
        }
        if let Some(res) = &self.result {
            self.cached_direct_files = res.read_direct_files(self.selected_node);
            self.cached_files_node = Some(self.selected_node);
        }
    }

    fn select_node(&mut self, id: u32) {
        self.selected_node = id;
        self.cached_files_node = None;
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        drives: &[DriveInfo],
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        // Toolbar (Glary Disk Space Analyzer top bar)
        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("analyzer_drive_combo")
                        .selected_text(match tr.lang {
                            crate::i18n::Lang::Es => "Unidades",
                            crate::i18n::Lang::En => "Drives",
                        })
                        .show_ui(ui, |ui| {
                            for d in drives {
                                let label = format!(
                                    "{} ({})",
                                    d.name,
                                    if d.total_bytes > 0 {
                                        format_bytes(d.total_bytes)
                                    } else {
                                        "-".to_string()
                                    }
                                );
                                if ui.selectable_label(false, label).clicked() {
                                    self.target_path =
                                        d.mount_point.to_string_lossy().to_string();
                                }
                            }
                        });

                    ui.add(
                        egui::TextEdit::singleline(&mut self.target_path)
                            .desired_width((ui.available_width() - 360.0).max(160.0)),
                    );

                    if ui.button(tr.browse()).clicked()
                        && let Some(folder) = actions::pick_folder()
                    {
                        self.target_path = folder.to_string_lossy().to_string();
                        self.start_scan(ui.ctx());
                    }

                    if self.scanning {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(tr.stop())
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(palette.danger),
                            )
                            .clicked()
                        {
                            self.stop_scan();
                        }
                    } else if ui
                        .add(
                            egui::Button::new(
                                RichText::new(tr.scan())
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(palette.accent),
                        )
                        .clicked()
                    {
                        self.start_scan(ui.ctx());
                    }

                    ui.checkbox(&mut self.stay_on_fs, tr.stay_on_fs());
                });

                if self.scanning {
                    ui.add_space(4.0);
                    let files = self.progress.scanned_files.load(Ordering::Relaxed);
                    let dirs = self.progress.scanned_dirs.load(Ordering::Relaxed);
                    let bytes = self.progress.scanned_bytes.load(Ordering::Relaxed);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(format!(
                                "{}  {} archivos | {} carpetas | {}",
                                tr.scanning(),
                                format_count(files),
                                format_count(dirs),
                                format_bytes(bytes)
                            ))
                            .color(palette.accent),
                        );
                    });
                    ui.ctx().request_repaint();
                }
            });

        ui.add_space(6.0);

        if self.result.is_none() {
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(24))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(match tr.lang {
                                crate::i18n::Lang::Es => {
                                    "Selecciona una unidad o carpeta y pulsa «Analizar» para ver qué consume tu disco."
                                }
                                crate::i18n::Lang::En => {
                                    "Select a drive or folder and click «Scan» to visualize disk usage."
                                }
                            })
                            .size(14.5)
                            .color(palette.text_muted),
                        );
                    });
                });
            return;
        }

        self.ensure_direct_files();

        let narrow = ui.available_width() < 780.0;
        if narrow {
            // Responsive stacked layout for mobile/narrow windows
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.set_max_height(220.0);
                    self.show_tree_pane(ui, tr, palette);
                });
            ui.add_space(6.0);
            self.show_detail_pane(ui, tr, palette, cmds);
        } else {
            let total_h = ui.available_height().max(260.0);
            let left_w = (ui.available_width() * 0.32).clamp(240.0, 380.0);
            ui.horizontal_top(|ui| {
                egui::Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(left_w);
                        ui.set_height(total_h);
                        self.show_tree_pane(ui, tr, palette);
                    });

                ui.add_space(4.0);

                egui::Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_height(total_h);
                        self.show_detail_pane(ui, tr, palette, cmds);
                    });
            });
        }
    }

    fn build_visible_tree_rows(&self) -> Vec<(u32, usize)> {
        let Some(res) = &self.result else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut stack: Vec<(u32, usize)> = vec![(0, 0)];
        while let Some((id, depth)) = stack.pop() {
            out.push((id, depth));
            if self.expanded_nodes.contains(&id)
                && let Some(node) = res.nodes.get(id as usize)
            {
                for &cid in node.children.iter().rev() {
                    if let Some(cnode) = res.nodes.get(cid as usize)
                        && (cnode.total_size > 0 || cnode.folder_count > 0 || cnode.file_count > 0)
                    {
                        stack.push((cid, depth + 1));
                    }
                }
            }
        }
        out
    }

    fn show_tree_pane(&mut self, ui: &mut egui::Ui, tr: &Tr, palette: Palette) {
        ui.label(
            RichText::new(tr.folders_tree())
                .strong()
                .color(palette.text),
        );
        ui.separator();

        let rows = self.build_visible_tree_rows();
        let root_total = self
            .result
            .as_ref()
            .map(|r| r.total_size().max(1))
            .unwrap_or(1);

        let mut clicked_select: Option<u32> = None;
        let mut clicked_toggle: Option<u32> = None;

        egui::ScrollArea::vertical()
            .id_salt("tree_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, 24.0, rows.len(), |ui, range| {
                let Some(res) = &self.result else { return };
                for idx in range {
                    let (node_id, depth) = rows[idx];
                    let Some(node) = res.nodes.get(node_id as usize) else {
                        continue;
                    };
                    let is_sel = self.selected_node == node_id;
                    let has_children = !node.children.is_empty();
                    let is_expanded = self.expanded_nodes.contains(&node_id);
                    let pct = (node.total_size as f32 / root_total as f32).clamp(0.0, 1.0);

                    let row_bg = if is_sel {
                        palette.row_selected
                    } else if idx % 2 == 1 {
                        palette.surface_alt
                    } else {
                        palette.surface
                    };

                    egui::Frame::new()
                        .fill(row_bg)
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(4, 2))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.add_space((depth as f32 * 14.0).min(120.0));
                                if has_children {
                                    let arrow = if is_expanded { "▾" } else { "▸" };
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new(arrow).size(12.0))
                                                .frame(false),
                                        )
                                        .clicked()
                                    {
                                        clicked_toggle = Some(node_id);
                                    }
                                } else {
                                    ui.add_space(16.0);
                                }

                                let label = format!(
                                    "{}  ({})",
                                    node.name,
                                    format_bytes(node.total_size)
                                );
                                let resp = ui.selectable_label(is_sel, label);
                                if resp.clicked() {
                                    clicked_select = Some(node_id);
                                }
                                if resp.double_clicked() && has_children {
                                    clicked_toggle = Some(node_id);
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!("{:.1}%", pct * 100.0))
                                                .size(11.0)
                                                .color(palette.text_muted),
                                        );
                                    },
                                );
                            });
                        });
                }
            });

        if let Some(id) = clicked_toggle {
            if self.expanded_nodes.contains(&id) {
                self.expanded_nodes.remove(&id);
            } else {
                self.expanded_nodes.insert(id);
            }
        }
        if let Some(id) = clicked_select {
            self.select_node(id);
        }
    }

    fn show_detail_pane(
        &mut self,
        ui: &mut egui::Ui,
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        // Sub-tabs + Breadcrumb + Search filter
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.sub_tab, AnalyzerSubTab::Contents, tr.view_contents());
            ui.selectable_value(
                &mut self.sub_tab,
                AnalyzerSubTab::LargestFiles,
                tr.view_largest(),
            );
            ui.selectable_value(&mut self.sub_tab, AnalyzerSubTab::FileTypes, tr.view_types());

            ui.separator();

            if let Some(res) = &self.result {
                let current_path = res.node_path(self.selected_node);
                if self.selected_node != 0
                    && ui.button("⬆").on_hover_text("Subir").clicked()
                    && let Some(parent) = res.nodes[self.selected_node as usize].parent
                {
                    self.select_node(parent);
                }
                ui.label(
                    RichText::new(current_path.to_string_lossy().as_ref())
                        .size(12.0)
                        .color(palette.text_muted),
                );
                if ui.small_button(tr.open_location()).clicked()
                    && let Err(e) = actions::open_location(&current_path)
                {
                    cmds.push(AppCommand::SetStatus(e));
                }
            }
        });

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(match tr.lang {
                    crate::i18n::Lang::Es => "Filtro:",
                    crate::i18n::Lang::En => "Filter:",
                })
                .size(12.0)
                .color(palette.text_muted),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.filter_text)
                    .desired_width(220.0)
                    .hint_text("*.iso, Cache, Cyberpunk..."),
            );
            if !self.filter_text.is_empty() && ui.small_button("✕").clicked() {
                self.filter_text.clear();
            }
        });

        ui.separator();

        match self.sub_tab {
            AnalyzerSubTab::Contents => self.show_contents_table(ui, tr, palette, cmds),
            AnalyzerSubTab::LargestFiles => self.show_largest_files(ui, tr, palette, cmds),
            AnalyzerSubTab::FileTypes => self.show_file_types(ui, tr, palette),
        }
    }

    fn show_contents_table(
        &mut self,
        ui: &mut egui::Ui,
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        #[derive(Clone)]
        struct RowItem {
            is_dir: bool,
            node_id: Option<u32>,
            name: String,
            path: PathBuf,
            size: u64,
            file_count: u64,
            modified_unix: i64,
        }

        let Some(res) = &self.result else { return };
        let Some(sel_node) = res.nodes.get(self.selected_node as usize) else {
            return;
        };
        let parent_total = sel_node.total_size.max(1);

        let filter_lower = self.filter_text.trim().to_ascii_lowercase();
        let mut items: Vec<RowItem> = Vec::with_capacity(
            sel_node.children.len() + self.cached_direct_files.len(),
        );

        for &cid in &sel_node.children {
            if let Some(c) = res.nodes.get(cid as usize) {
                if !filter_lower.is_empty() && !c.name.to_ascii_lowercase().contains(&filter_lower)
                {
                    continue;
                }
                items.push(RowItem {
                    is_dir: true,
                    node_id: Some(cid),
                    name: c.name.to_string(),
                    path: res.node_path(cid),
                    size: c.total_size,
                    file_count: c.file_count,
                    modified_unix: c.modified_unix,
                });
            }
        }

        for f in &self.cached_direct_files {
            if !filter_lower.is_empty() && !f.name.to_ascii_lowercase().contains(&filter_lower) {
                continue;
            }
            items.push(RowItem {
                is_dir: false,
                node_id: None,
                name: f.name.clone(),
                path: f.path.clone(),
                size: f.size,
                file_count: 1,
                modified_unix: f.modified_unix,
            });
        }

        // Column sort
        items.sort_by(|a, b| {
            let ord = match self.sort_col {
                SortColumn::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortColumn::Size => a.size.cmp(&b.size),
                SortColumn::Files => a.file_count.cmp(&b.file_count),
                SortColumn::Modified => a.modified_unix.cmp(&b.modified_unix),
            };
            if self.sort_desc { ord.reverse() } else { ord }
        });

        // Header bar
        ui.horizontal(|ui| {
            let avail = ui.available_width();
            let name_w = (avail - 420.0).max(150.0);
            let mut sort_btn = |ui: &mut egui::Ui, col: SortColumn, label: &str, w: f32| {
                let arrow = if self.sort_col == col {
                    if self.sort_desc { " ▼" } else { " ▲" }
                } else {
                    ""
                };
                if ui
                    .add_sized(
                        [w, 22.0],
                        egui::Button::new(RichText::new(format!("{label}{arrow}")).strong()),
                    )
                    .clicked()
                {
                    if self.sort_col == col {
                        self.sort_desc = !self.sort_desc;
                    } else {
                        self.sort_col = col;
                        self.sort_desc = true;
                    }
                }
            };
            sort_btn(ui, SortColumn::Name, tr.col_name(), name_w);
            sort_btn(ui, SortColumn::Size, tr.col_size(), 90.0);
            ui.add_sized(
                [110.0, 22.0],
                egui::Label::new(RichText::new(tr.col_percent()).strong()),
            );
            sort_btn(ui, SortColumn::Files, tr.col_files(), 75.0);
            sort_btn(ui, SortColumn::Modified, tr.col_modified(), 115.0);
        });
        ui.separator();

        let mut next_select: Option<u32> = None;

        egui::ScrollArea::vertical()
            .id_salt("contents_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, 26.0, items.len(), |ui, range| {
                let avail = ui.available_width();
                let name_w = (avail - 470.0).max(130.0);
                for idx in range {
                    let item = &items[idx];
                    let pct = (item.size as f32 / parent_total as f32).clamp(0.0, 1.0);
                    let row_bg = if idx % 2 == 1 {
                        palette.surface_alt
                    } else {
                        palette.surface
                    };

                    egui::Frame::new()
                        .fill(row_bg)
                        .inner_margin(Margin::symmetric(4, 2))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let prefix = if item.is_dir { "📁 " } else { "📄 " };
                                let label = format!("{prefix}{}", item.name);
                                let resp = ui.add_sized(
                                    [name_w, 20.0],
                                    egui::Button::new(RichText::new(label).color(palette.text))
                                        .frame(false)
                                        .truncate(),
                                );
                                if resp.clicked() && let Some(nid) = item.node_id {
                                    next_select = Some(nid);
                                    self.expanded_nodes.insert(self.selected_node);
                                } else if resp.double_clicked() && !item.is_dir {
                                    let _ = actions::open_item(&item.path);
                                }

                                ui.add_sized(
                                    [85.0, 20.0],
                                    egui::Label::new(
                                        RichText::new(format_bytes(item.size))
                                            .strong()
                                            .color(palette.text),
                                    ),
                                );

                                let bar_label = format!("{:.1}%", pct * 100.0);
                                let bar_col = if item.is_dir {
                                    palette.accent
                                } else {
                                    palette.success
                                };
                                draw_bar(
                                    ui,
                                    pct,
                                    105.0,
                                    16.0,
                                    bar_col,
                                    palette,
                                    Some(&bar_label),
                                );

                                ui.add_sized(
                                    [70.0, 20.0],
                                    egui::Label::new(
                                        RichText::new(format_count(item.file_count))
                                            .size(11.5)
                                            .color(palette.text_muted),
                                    ),
                                );

                                ui.add_sized(
                                    [110.0, 20.0],
                                    egui::Label::new(
                                        RichText::new(format_unix_date(item.modified_unix))
                                            .size(11.0)
                                            .color(palette.text_muted),
                                    ),
                                );

                                if ui
                                    .small_button("📂")
                                    .on_hover_text(tr.open_location())
                                    .clicked()
                                    && let Err(e) = actions::open_location(&item.path)
                                {
                                    cmds.push(AppCommand::SetStatus(e));
                                }
                                if ui
                                    .small_button("🗑")
                                    .on_hover_text(tr.move_to_trash())
                                    .clicked()
                                {
                                    cmds.push(AppCommand::PromptDelete {
                                        paths: vec![item.path.clone()],
                                        total_bytes: item.size,
                                        to_trash: !cfg!(target_os = "android"),
                                        description: item.path.to_string_lossy().to_string(),
                                    });
                                }
                                if ui
                                    .small_button("✕")
                                    .on_hover_text(tr.delete_perm())
                                    .clicked()
                                {
                                    cmds.push(AppCommand::PromptDelete {
                                        paths: vec![item.path.clone()],
                                        total_bytes: item.size,
                                        to_trash: false,
                                        description: item.path.to_string_lossy().to_string(),
                                    });
                                }
                            });
                        });
                }
            });

        if let Some(nid) = next_select {
            self.select_node(nid);
        }
    }

    fn show_largest_files(
        &mut self,
        ui: &mut egui::Ui,
        tr: &Tr,
        palette: Palette,
        cmds: &mut Vec<AppCommand>,
    ) {
        let Some(res) = &self.result else { return };
        let filter_lower = self.filter_text.trim().to_ascii_lowercase();
        let filtered: Vec<_> = res
            .top_files
            .iter()
            .filter(|f| {
                filter_lower.is_empty()
                    || f.path
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .contains(&filter_lower)
            })
            .collect();

        let max_sz = filtered.first().map(|f| f.size.max(1)).unwrap_or(1);

        egui::ScrollArea::vertical()
            .id_salt("largest_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, 28.0, filtered.len(), |ui, range| {
                for idx in range {
                    let f = filtered[idx];
                    let row_bg = if idx % 2 == 1 {
                        palette.surface_alt
                    } else {
                        palette.surface
                    };
                    egui::Frame::new()
                        .fill(row_bg)
                        .inner_margin(Margin::symmetric(4, 2))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [85.0, 20.0],
                                    egui::Label::new(
                                        RichText::new(format_bytes(f.size))
                                            .strong()
                                            .color(palette.accent),
                                    ),
                                );
                                draw_bar(
                                    ui,
                                    f.size as f32 / max_sz as f32,
                                    90.0,
                                    14.0,
                                    f.category.color(),
                                    palette,
                                    None,
                                );
                                draw_pill(
                                    ui,
                                    tr.category_name(f.category),
                                    palette.surface_alt,
                                    f.category.color(),
                                );

                                let path_str = f.path.to_string_lossy().to_string();
                                let path_w = (ui.available_width() - 105.0).max(120.0);
                                ui.add_sized(
                                    [path_w, 20.0],
                                    egui::Label::new(RichText::new(&path_str).size(12.0))
                                        .truncate(),
                                );

                                if ui
                                    .small_button("📂")
                                    .on_hover_text(tr.open_location())
                                    .clicked()
                                {
                                    let _ = actions::open_location(&f.path);
                                }
                                if ui
                                    .small_button("📋")
                                    .on_hover_text(tr.copy_path())
                                    .clicked()
                                {
                                    ui.ctx().copy_text(path_str);
                                }
                                if ui
                                    .small_button("🗑")
                                    .on_hover_text(tr.move_to_trash())
                                    .clicked()
                                {
                                    cmds.push(AppCommand::PromptDelete {
                                        paths: vec![f.path.clone()],
                                        total_bytes: f.size,
                                        to_trash: !cfg!(target_os = "android"),
                                        description: f.path.to_string_lossy().to_string(),
                                    });
                                }
                            });
                        });
                }
            });
    }

    fn show_file_types(&self, ui: &mut egui::Ui, tr: &Tr, palette: Palette) {
        let Some(res) = &self.result else { return };
        let total = res.total_size().max(1);

        let mut rows: Vec<(FileCategory, u64, u64)> = FileCategory::ALL
            .iter()
            .enumerate()
            .map(|(idx, &cat)| (cat, res.type_stats[idx].size, res.type_stats[idx].count))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1));

        // Glary-style segmented distribution bar
        let bar_w = ui.available_width().max(200.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 26.0), egui::Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(6), palette.surface_alt);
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
            CornerRadius::same(6),
            Stroke::new(1.0, palette.border),
            egui::StrokeKind::Inside,
        );

        ui.add_space(10.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            for (cat, sz, count) in rows {
                let pct = sz as f32 / total as f32;
                egui::Frame::new()
                    .fill(palette.surface_alt)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (dot, _) =
                                ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                            ui.painter()
                                .rect_filled(dot, CornerRadius::same(3), cat.color());
                            ui.add_sized(
                                [190.0, 20.0],
                                egui::Label::new(RichText::new(tr.category_name(cat)).strong()),
                            );
                            ui.add_sized(
                                [95.0, 20.0],
                                egui::Label::new(RichText::new(format_bytes(sz)).strong()),
                            );
                            let lbl = format!("{:.1}%", pct * 100.0);
                            draw_bar(
                                ui,
                                pct,
                                (ui.available_width() - 120.0).max(90.0),
                                16.0,
                                cat.color(),
                                palette,
                                Some(&lbl),
                            );
                            ui.label(
                                RichText::new(format!("{} files", format_count(count)))
                                    .size(11.5)
                                    .color(palette.text_muted),
                            );
                        });
                    });
                ui.add_space(4.0);
            }
        });
    }
}
