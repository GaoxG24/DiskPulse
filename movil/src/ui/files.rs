use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use egui::{RichText, Sense};

use crate::core::archives::{
    ArchiveFormat, ArchiveOutcome, compress_paths, extract_archive, is_archive_name,
    strip_archive_ext,
};
use crate::core::rutas::{Rutas, copy_recursive, move_robust, unique_dest, valid_filename};
use crate::core::scanner::mtime_ms;
use crate::core::trash::TrashStore;
use crate::core::{dir_size, format_bytes, format_date_ms};
use crate::i18n::Tr;
use crate::models::{Arch, VolumeInfo};
use crate::platform::android_bridge;
use crate::theme::{
    CasillaIcon, Palette, draw_card_box, draw_casilla, heading_font, outline_pill_btn, pill_btn,
};
use crate::ui::preview::{AsyncImageCache, PreviewAction, draw_item_thumb, show_preview_modal};
use crate::ui::{UiNav, kind_casilla_icon};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Name,
    Size,
    Date,
    Type,
}

#[derive(Debug, Clone)]
struct Clipboard {
    paths: Vec<PathBuf>,
    is_move: bool,
}

struct ExtractPrompt {
    archive: PathBuf,
    password: String,
    wrong: bool,
}

struct CompressDialog {
    sources: Vec<PathBuf>,
    name: String,
    format: ArchiveFormat,
    password: String,
}

pub struct FilesState {
    pub current_dir: PathBuf,
    history: Vec<PathBuf>,
    pub entries: Vec<Arch>,
    pub selected: HashSet<PathBuf>,
    pub search: String,
    pub sort_by: SortBy,
    pub sort_desc: bool,
    pub grid_mode: bool,
    clipboard: Option<Clipboard>,
    new_folder_open: bool,
    new_folder_name: String,
    rename_target: Option<PathBuf>,
    rename_text: String,
    props_target: Option<Arch>,
    confirm_trash: bool,
    compress_dlg: Option<CompressDialog>,
    extract_prompt: Option<ExtractPrompt>,
    preview_item: Option<Arch>,
    busy: bool,
    rx: Option<Receiver<Result<String, String>>>,
}

impl FilesState {
    pub fn new(start_dir: PathBuf) -> Self {
        let mut s = Self {
            current_dir: start_dir,
            history: Vec::new(),
            entries: Vec::new(),
            selected: HashSet::new(),
            search: String::new(),
            sort_by: SortBy::Name,
            sort_desc: false,
            grid_mode: false,
            clipboard: None,
            new_folder_open: false,
            new_folder_name: String::new(),
            rename_target: None,
            rename_text: String::new(),
            props_target: None,
            confirm_trash: false,
            compress_dlg: None,
            extract_prompt: None,
            preview_item: None,
            busy: false,
            rx: None,
        };
        s.reload();
        s
    }

    pub fn can_go_up(&self, rutas: &Rutas) -> bool {
        !self.history.is_empty() || !rutas.roots.contains(&self.current_dir)
    }

    pub fn has_modal_open(&self) -> bool {
        self.preview_item.is_some()
            || self.props_target.is_some()
            || self.rename_target.is_some()
            || self.new_folder_open
            || self.confirm_trash
            || self.compress_dlg.is_some()
            || self.extract_prompt.is_some()
    }

    pub fn close_top_modal(&mut self) -> bool {
        if self.preview_item.take().is_some() {
            return true;
        }
        if self.props_target.take().is_some() {
            return true;
        }
        if self.rename_target.take().is_some() {
            return true;
        }
        if self.new_folder_open {
            self.new_folder_open = false;
            return true;
        }
        if self.confirm_trash {
            self.confirm_trash = false;
            return true;
        }
        if self.compress_dlg.take().is_some() {
            return true;
        }
        if self.extract_prompt.take().is_some() {
            return true;
        }
        false
    }

    pub fn navigate_to(&mut self, dir: PathBuf) {
        if dir != self.current_dir {
            self.history.push(self.current_dir.clone());
            self.current_dir = dir;
            self.selected.clear();
            self.search.clear();
            self.reload();
        }
    }

    pub fn go_up(&mut self, rutas: &Rutas) -> bool {
        if let Some(prev) = self.history.pop() {
            self.current_dir = prev;
            self.selected.clear();
            self.reload();
            return true;
        }
        if !rutas.roots.contains(&self.current_dir)
            && let Some(p) = self.current_dir.parent().map(Path::to_path_buf)
        {
            self.current_dir = p;
            self.selected.clear();
            self.reload();
            return true;
        }
        false
    }

    pub fn reload(&mut self) {
        self.entries.clear();
        let Ok(rd) = fs::read_dir(&self.current_dir) else {
            return;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name == ".DiskPulse" || name.starts_with('.') {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            let is_dir = meta.is_dir();
            let size = if is_dir { 0 } else { meta.len() };
            self.entries
                .push(Arch::new(p, name, size, mtime_ms(&meta), is_dir));
        }
        self.sort_entries();
    }

    fn sort_entries(&mut self) {
        let sort_by = self.sort_by;
        let desc = self.sort_desc;
        self.entries.sort_by(|a, b| {
            let dir_ord = b.is_dir.cmp(&a.is_dir);
            if dir_ord != std::cmp::Ordering::Equal {
                return dir_ord;
            }
            let ord = match sort_by {
                SortBy::Name => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                SortBy::Size => a.size.cmp(&b.size),
                SortBy::Date => a.modified_ms.cmp(&b.modified_ms),
                SortBy::Type => (a.kind as u8).cmp(&(b.kind as u8)),
            };
            let ord = if desc { ord.reverse() } else { ord };
            ord.then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
    }

    fn poll(&mut self, nav: &mut Vec<UiNav>) {
        if let Some(rx) = &self.rx
            && let Ok(res) = rx.try_recv()
        {
            self.busy = false;
            self.rx = None;
            match res {
                Ok(msg) => {
                    nav.push(UiNav::Toast(msg));
                    self.selected.clear();
                    self.reload();
                    nav.push(UiNav::RefreshStorage);
                }
                Err(e) if e == "NEED_PASSWORD" || e == "WRONG_PASSWORD" => {
                    if let Some(ep) = &mut self.extract_prompt {
                        ep.wrong = e == "WRONG_PASSWORD";
                    }
                }
                Err(e) => {
                    self.extract_prompt = None;
                    nav.push(UiNav::Toast(format!("Error: {e}")));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        trash: &TrashStore,
        volumes: &[VolumeInfo],
        cache: &mut AsyncImageCache,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll(nav);

        // Header de archivos o barra de selección
        ui.horizontal(|ui| {
            let has_parent = !self.history.is_empty() || !rutas.roots.contains(&self.current_dir);
            if has_parent
                && ui
                    .add(outline_pill_btn(format!("← {}", tr.back()), pal))
                    .clicked()
            {
                self.go_up(rutas);
            }
            let title = if self.selected.is_empty() {
                tr.nav_files().to_string()
            } else {
                format!("{} selec.", self.selected.len())
            };
            ui.label(
                RichText::new(title)
                    .font(heading_font(20.0))
                    .strong()
                    .color(pal.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(outline_pill_btn(
                        if self.grid_mode {
                            tr.t("Lista", "List")
                        } else {
                            tr.t("Cuadrícula", "Grid")
                        },
                        pal,
                    ))
                    .clicked()
                {
                    self.grid_mode = !self.grid_mode;
                }
                if ui
                    .add(outline_pill_btn(format!("+ {}", tr.t("Carpeta", "Folder")), pal))
                    .clicked()
                {
                    self.new_folder_name.clear();
                    self.new_folder_open = true;
                }
                if !self.selected.is_empty()
                    && ui.add(outline_pill_btn(tr.clear_sel(), pal)).clicked()
                {
                    self.selected.clear();
                }
            });
        });

        ui.add_space(6.0);

        // Selector de unidades (Teléfono + SD/USB) + breadcrumb
        ui.horizontal_wrapped(|ui| {
            let primary = rutas.primary().to_path_buf();
            let active_p = self.current_dir.starts_with(&primary);
            if ui
                .add(if active_p {
                    pill_btn(
                        RichText::new(tr.phone_drive()).strong().color(pal.on_primary),
                        pal.primary,
                    )
                } else {
                    outline_pill_btn(tr.phone_drive(), pal)
                })
                .clicked()
            {
                self.navigate_to(primary);
            }
            for v in volumes {
                let act = self.current_dir.starts_with(&v.root);
                if ui
                    .add(if act {
                        pill_btn(
                            RichText::new(&v.name).strong().color(pal.on_primary),
                            pal.primary,
                        )
                    } else {
                        outline_pill_btn(&v.name, pal)
                    })
                    .clicked()
                {
                    self.navigate_to(v.root.clone());
                }
            }
        });

        // Breadcrumb ruta actual
        ui.label(
            RichText::new(self.current_dir.to_string_lossy().as_ref())
                .size(11.5)
                .color(pal.text_muted),
        );

        // Buscador y ordenación
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let sw = (ui.available_width() - 130.0).max(120.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(tr.search_here())
                    .desired_width(sw),
            );
            let sort_lbl = match self.sort_by {
                SortBy::Name => tr.sort_name(),
                SortBy::Size => tr.sort_size(),
                SortBy::Date => tr.sort_date(),
                SortBy::Type => tr.sort_type(),
            };
            if ui
                .add(outline_pill_btn(
                    format!("{} {}", sort_lbl, if self.sort_desc { "↓" } else { "↑" }),
                    pal,
                ))
                .clicked()
            {
                self.sort_by = match self.sort_by {
                    SortBy::Name => SortBy::Size,
                    SortBy::Size => SortBy::Date,
                    SortBy::Date => SortBy::Type,
                    SortBy::Type => SortBy::Name,
                };
                if self.sort_by == SortBy::Name {
                    self.sort_desc = !self.sort_desc;
                }
                self.sort_entries();
            }
        });

        // Barra de acciones cuando hay selección o portapapeles
        if !self.selected.is_empty() || self.clipboard.is_some() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if !self.selected.is_empty() {
                    if ui.add(outline_pill_btn(tr.select_all(), pal)).clicked() {
                        for e in &self.entries {
                            self.selected.insert(e.path.clone());
                        }
                    }
                    if ui.add(outline_pill_btn(tr.copy(), pal)).clicked() {
                        self.clipboard = Some(Clipboard {
                            paths: self.selected.iter().cloned().collect(),
                            is_move: false,
                        });
                        self.selected.clear();
                    }
                    if ui.add(outline_pill_btn(tr.move_(), pal)).clicked() {
                        self.clipboard = Some(Clipboard {
                            paths: self.selected.iter().cloned().collect(),
                            is_move: true,
                        });
                        self.selected.clear();
                    }
                    if self.selected.len() == 1 {
                        let sel_path = self.selected.iter().next().cloned().unwrap();
                        if ui.add(outline_pill_btn(tr.rename(), pal)).clicked() {
                            self.rename_text = sel_path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            self.rename_target = Some(sel_path.clone());
                        }
                        if ui.add(outline_pill_btn(tr.properties(), pal)).clicked()
                            && let Some(item) = self.entries.iter().find(|e| e.path == sel_path)
                        {
                            let mut info = item.clone();
                            if info.is_dir {
                                info.size = dir_size(&info.path);
                            }
                            self.props_target = Some(info);
                        }
                        if let Some(name) = sel_path.file_name().and_then(|n| n.to_str())
                            && is_archive_name(name)
                            && ui.add(outline_pill_btn(tr.extract_here(), pal)).clicked()
                        {
                            self.start_extract(ui.ctx(), sel_path, None);
                        }
                    }
                    if ui.add(outline_pill_btn(tr.compress(), pal)).clicked() {
                        let srcs: Vec<PathBuf> = self.selected.iter().cloned().collect();
                        let default_name = if srcs.len() == 1 {
                            srcs[0]
                                .file_stem()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_else(|| "archivo".to_string())
                        } else {
                            "Archivos".to_string()
                        };
                        self.compress_dlg = Some(CompressDialog {
                            sources: srcs,
                            name: default_name,
                            format: ArchiveFormat::Zip,
                            password: String::new(),
                        });
                    }
                    if ui
                        .add(pill_btn(
                            RichText::new(tr.delete()).strong().color(pal.on_primary),
                            pal.danger,
                        ))
                        .clicked()
                    {
                        self.confirm_trash = true;
                    }
                }
                if let Some(clip) = &self.clipboard
                    && ui
                        .add(pill_btn(
                            RichText::new(format!("{} ({})", tr.paste_here(), clip.paths.len()))
                                .strong()
                                .color(pal.on_primary),
                            pal.primary,
                        ))
                        .clicked()
                {
                    let clip_c = clip.clone();
                    self.clipboard = None;
                    self.run_paste(ui.ctx(), clip_c, rutas.clone());
                }
            });
        }

        if self.busy {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(tr.analyzing()).color(pal.primary));
            });
        }

        ui.add_space(6.0);

        // Lista / Cuadrícula de archivos filtrados
        let query = self.search.trim().to_ascii_lowercase();
        let filtered: Vec<Arch> = self
            .entries
            .iter()
            .filter(|e| query.is_empty() || e.name.to_ascii_lowercase().contains(&query))
            .cloned()
            .collect();

        let mut open_dir: Option<PathBuf> = None;
        let mut open_file: Option<PathBuf> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                if filtered.is_empty() {
                    ui.add_space(24.0);
                    draw_card_box(ui, pal, None, 20, |ui| {
                        ui.vertical_centered(|ui| {
                            draw_casilla(ui, 50.0, pal.primary, CasillaIcon::Folder);
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(if query.is_empty() {
                                    tr.empty_folder_title()
                                } else {
                                    tr.no_results_title()
                                })
                                .font(heading_font(16.0))
                                .strong()
                                .color(pal.text),
                            );
                            ui.label(
                                RichText::new(tr.empty_folder_sub())
                                    .size(13.0)
                                    .color(pal.text_muted),
                            );
                        });
                    });
                    return;
                }

                if self.grid_mode {
                    let cols = if ui.available_width() >= 600.0 { 4 } else { 2 };
                    let cw = ((ui.available_width() - 10.0 * (cols as f32 - 1.0)) / cols as f32)
                        .max(120.0);
                    for chunk in filtered.chunks(cols) {
                        ui.horizontal(|ui| {
                            for (i, item) in chunk.iter().enumerate() {
                                if i > 0 {
                                    ui.add_space(10.0);
                                }
                                let is_sel = self.selected.contains(&item.path);
                                ui.allocate_ui(egui::vec2(cw, 118.0), |ui| {
                                    let tint = if is_sel { Some(pal.primary) } else { None };
                                    let mut open_prev = false;
                                    let resp = draw_card_box(ui, pal, tint, 10, |ui| {
                                        ui.set_width((cw - 22.0).max(80.0));
                                        ui.horizontal(|ui| {
                                            if item.is_dir {
                                                draw_casilla(
                                                    ui,
                                                    38.0,
                                                    pal.kind_color(item.kind),
                                                    kind_casilla_icon(item.kind),
                                                );
                                            } else if draw_item_thumb(ui, cache, pal, item, 38.0).clicked() {
                                                open_prev = true;
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::TOP),
                                                |ui| {
                                                    let mut checked = is_sel;
                                                    if ui.checkbox(&mut checked, "").changed() {
                                                        if checked {
                                                            self.selected.insert(item.path.clone());
                                                        } else {
                                                            self.selected.remove(&item.path);
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                        ui.add_space(4.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&item.name)
                                                    .size(12.5)
                                                    .strong()
                                                    .color(pal.text),
                                            )
                                            .truncate(),
                                        );
                                        let meta_txt = if item.is_dir {
                                            tr.kind_name(item.kind).to_string()
                                        } else {
                                            format_bytes(item.size)
                                        };
                                        ui.label(
                                            RichText::new(meta_txt)
                                                .size(11.0)
                                                .color(pal.text_muted),
                                        );
                                    });
                                    if open_prev {
                                        self.preview_item = Some(item.clone());
                                    } else if resp.interact(Sense::click()).clicked() {
                                        if !self.selected.is_empty() {
                                            if is_sel {
                                                self.selected.remove(&item.path);
                                            } else {
                                                self.selected.insert(item.path.clone());
                                            }
                                        } else if item.is_dir {
                                            open_dir = Some(item.path.clone());
                                        } else if matches!(
                                            item.kind,
                                            crate::models::FileKind::Image
                                                | crate::models::FileKind::Video
                                                | crate::models::FileKind::Apk
                                        ) {
                                            self.preview_item = Some(item.clone());
                                        } else {
                                            open_file = Some(item.path.clone());
                                        }
                                    }
                                });
                            }
                        });
                        ui.add_space(8.0);
                    }
                } else {
                    for item in &filtered {
                        let is_sel = self.selected.contains(&item.path);
                        let tint = if is_sel { Some(pal.primary) } else { None };
                        let mut open_prev = false;
                        let resp = draw_card_box(ui, pal, tint, 11, |ui| {
                            ui.horizontal(|ui| {
                                let mut checked = is_sel;
                                if ui.checkbox(&mut checked, "").changed() {
                                    if checked {
                                        self.selected.insert(item.path.clone());
                                    } else {
                                        self.selected.remove(&item.path);
                                    }
                                }
                                if item.is_dir {
                                    draw_casilla(
                                        ui,
                                        40.0,
                                        pal.kind_color(item.kind),
                                        kind_casilla_icon(item.kind),
                                    );
                                } else if draw_item_thumb(ui, cache, pal, item, 40.0).clicked() {
                                    open_prev = true;
                                }
                                ui.add_space(6.0);
                                let tw = ui.available_width().max(80.0);
                                ui.vertical(|ui| {
                                    ui.set_width(tw);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&item.name)
                                                .font(heading_font(13.5))
                                                .strong()
                                                .color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                    let sub = if item.is_dir {
                                        format_date_ms(item.modified_ms)
                                    } else {
                                        format!(
                                            "{} · {}",
                                            format_bytes(item.size),
                                            format_date_ms(item.modified_ms)
                                        )
                                    };
                                    ui.label(RichText::new(sub).size(11.5).color(pal.text_muted));
                                });
                            });
                        });
                        if open_prev {
                            self.preview_item = Some(item.clone());
                        } else if resp.interact(Sense::click()).clicked() {
                            if !self.selected.is_empty() {
                                if is_sel {
                                    self.selected.remove(&item.path);
                                } else {
                                    self.selected.insert(item.path.clone());
                                }
                            } else if item.is_dir {
                                open_dir = Some(item.path.clone());
                            } else if matches!(
                                item.kind,
                                crate::models::FileKind::Image
                                    | crate::models::FileKind::Video
                                    | crate::models::FileKind::Apk
                            ) {
                                self.preview_item = Some(item.clone());
                            } else {
                                open_file = Some(item.path.clone());
                            }
                        }
                        ui.add_space(6.0);
                    }
                }
                ui.add_space(16.0);
            });

        if let Some(d) = open_dir {
            self.navigate_to(d);
        }
        if let Some(f) = open_file
            && !android_bridge::open_file(&f)
        {
            nav.push(UiNav::Toast(
                tr.t("No hay ninguna app para abrir este archivo.", "No app found to open file.")
                    .to_string(),
            ));
        }

        // Diálogos modales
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
        self.show_dialogs(ui, pal, tr, rutas, trash, nav);
    }

    fn show_dialogs(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        trash: &TrashStore,
        nav: &mut Vec<UiNav>,
    ) {
        if self.new_folder_open {
            egui::Window::new(tr.new_folder())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.text_edit_singleline(&mut self.new_folder_name);
                    ui.horizontal(|ui| {
                        if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                            self.new_folder_open = false;
                        }
                        if ui
                            .add(pill_btn(
                                RichText::new(tr.create()).strong().color(pal.on_primary),
                                pal.primary,
                            ))
                            .clicked()
                        {
                            let n = self.new_folder_name.trim().to_string();
                            if valid_filename(&n) {
                                let dest = self.current_dir.join(&n);
                                if fs::create_dir(&dest).is_ok() {
                                    nav.push(UiNav::Toast(
                                        tr.t("Carpeta creada", "Folder created").to_string(),
                                    ));
                                    self.reload();
                                } else {
                                    nav.push(UiNav::Toast(
                                        tr.t("No se pudo crear", "Could not create").to_string(),
                                    ));
                                }
                            }
                            self.new_folder_open = false;
                        }
                    });
                });
        }

        if let Some(target) = self.rename_target.clone() {
            egui::Window::new(tr.rename())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.text_edit_singleline(&mut self.rename_text);
                    ui.horizontal(|ui| {
                        if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                            self.rename_target = None;
                        }
                        if ui
                            .add(pill_btn(
                                RichText::new(tr.ok()).strong().color(pal.on_primary),
                                pal.primary,
                            ))
                            .clicked()
                        {
                            let new_n = self.rename_text.trim().to_string();
                            if valid_filename(&new_n)
                                && let Some(parent) = target.parent()
                            {
                                let dest = parent.join(new_n);
                                if !dest.exists() && fs::rename(&target, &dest).is_ok() {
                                    nav.push(UiNav::Toast(
                                        tr.t("Elemento renombrado", "Renamed").to_string(),
                                    ));
                                    self.selected.clear();
                                    self.reload();
                                }
                            }
                            self.rename_target = None;
                        }
                    });
                });
        }

        if let Some(info) = self.props_target.clone() {
            egui::Window::new(tr.properties())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(format!("{}: {}", tr.sort_name(), info.name));
                    ui.label(format!("{}: {}", tr.sort_type(), tr.kind_name(info.kind)));
                    ui.label(format!("{}: {}", tr.sort_size(), format_bytes(info.size)));
                    ui.label(format!("{}: {}", tr.sort_date(), format_date_ms(info.modified_ms)));
                    ui.label(format!("Ruta: {}", info.path.display()));
                    if ui
                        .add(pill_btn(
                            RichText::new(tr.close()).strong().color(pal.on_primary),
                            pal.primary,
                        ))
                        .clicked()
                    {
                        self.props_target = None;
                    }
                });
        }

        if self.confirm_trash {
            egui::Window::new(tr.t("Mover a la papelera", "Move to trash"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(format!(
                        "{} {}",
                        self.selected.len(),
                        tr.t("elemento(s) irán a la papelera.", "item(s) will go to trash.")
                    ));
                    ui.horizontal(|ui| {
                        if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                            self.confirm_trash = false;
                        }
                        if ui
                            .add(pill_btn(
                                RichText::new(tr.delete()).strong().color(pal.on_primary),
                                pal.danger,
                            ))
                            .clicked()
                        {
                            let mut ok = 0usize;
                            for p in &self.selected {
                                if trash.send_to_trash(p, rutas).is_ok() {
                                    ok += 1;
                                }
                            }
                            self.confirm_trash = false;
                            self.selected.clear();
                            self.reload();
                            nav.push(UiNav::RefreshStorage);
                            nav.push(UiNav::Toast(format!("{ok} enviado(s) a papelera")));
                        }
                    });
                });
        }

        if let Some(mut dlg) = self.compress_dlg.take() {
            let mut keep_open = true;
            egui::Window::new(tr.compress())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(tr.sort_name());
                    ui.text_edit_singleline(&mut dlg.name);
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut dlg.format, ArchiveFormat::Zip, "ZIP (AES-256)");
                        ui.radio_value(&mut dlg.format, ArchiveFormat::TarGz, "TAR.GZ");
                    });
                    if dlg.format.supports_password() {
                        ui.label(tr.password_opt());
                        ui.add(egui::TextEdit::singleline(&mut dlg.password).password(true));
                    }
                    ui.horizontal(|ui| {
                        if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                            keep_open = false;
                        }
                        if ui
                            .add(pill_btn(
                                RichText::new(tr.compress()).strong().color(pal.on_primary),
                                pal.primary,
                            ))
                            .clicked()
                        {
                            keep_open = false;
                            let dest_dir = self.current_dir.clone();
                            let sources = dlg.sources.clone();
                            let d_name = dlg.name.clone();
                            let fmt = dlg.format;
                            let pw = if fmt.supports_password() && !dlg.password.is_empty() {
                                Some(dlg.password.clone())
                            } else {
                                None
                            };
                            self.busy = true;
                            let (tx, rx) = mpsc::channel();
                            self.rx = Some(rx);
                            let ctx_c = ui.ctx().clone();
                            std::thread::spawn(move || {
                                let res = match compress_paths(
                                    &sources,
                                    &dest_dir,
                                    &d_name,
                                    fmt,
                                    pw.as_deref(),
                                ) {
                                    ArchiveOutcome::Ok(p) => Ok(format!(
                                        "Creado {}",
                                        p.file_name().unwrap_or_default().to_string_lossy()
                                    )),
                                    ArchiveOutcome::Failed(e) => Err(e),
                                    _ => Err("Error al comprimir".to_string()),
                                };
                                let _ = tx.send(res);
                                ctx_c.request_repaint();
                            });
                        }
                    });
                });
            if keep_open {
                self.compress_dlg = Some(dlg);
            }
        }

        if let Some(mut ep) = self.extract_prompt.take()
            && !self.busy
        {
            let mut keep = true;
            egui::Window::new(tr.password())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    if ep.wrong {
                        ui.label(
                            RichText::new(tr.t("Contraseña incorrecta", "Wrong password"))
                                .color(pal.danger),
                        );
                    } else {
                        ui.label(tr.t("El archivo está protegido:", "Archive is password-protected:"));
                    }
                    ui.add(egui::TextEdit::singleline(&mut ep.password).password(true));
                    ui.horizontal(|ui| {
                        if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                            keep = false;
                        }
                        if ui
                            .add(pill_btn(
                                RichText::new(tr.ok()).strong().color(pal.on_primary),
                                pal.primary,
                            ))
                            .clicked()
                        {
                            let arch = ep.archive.clone();
                            let pw = ep.password.clone();
                            self.extract_prompt = Some(ep.clone_with_pw(&pw));
                            self.start_extract(ui.ctx(), arch, Some(pw));
                            keep = false;
                        }
                    });
                });
            if keep && self.extract_prompt.is_none() {
                self.extract_prompt = Some(ep);
            }
        }
    }

    fn run_paste(&mut self, ctx: &egui::Context, clip: Clipboard, rutas: Rutas) {
        let dest_dir = self.current_dir.clone();
        self.busy = true;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let mut ok = 0usize;
            for src in clip.paths {
                let Some(clean_src) = rutas.can_edit(&src) else {
                    continue;
                };
                let name = clean_src
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "item".to_string());
                let dest = unique_dest(&dest_dir, &name);
                let res = if clip.is_move {
                    move_robust(&clean_src, &dest)
                } else {
                    copy_recursive(&clean_src, &dest)
                };
                if res.is_ok() {
                    ok += 1;
                }
            }
            let _ = tx.send(Ok(format!("{ok} elemento(s) pegados")));
            ctx_c.request_repaint();
        });
    }

    fn start_extract(&mut self, ctx: &egui::Context, archive: PathBuf, pw: Option<String>) {
        self.busy = true;
        if self.extract_prompt.is_none() {
            self.extract_prompt = Some(ExtractPrompt {
                archive: archive.clone(),
                password: String::new(),
                wrong: false,
            });
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let res = match extract_archive(&archive, pw.as_deref()) {
                ArchiveOutcome::Ok(dest) => {
                    let n = strip_archive_ext(
                        &archive.file_name().unwrap_or_default().to_string_lossy(),
                    );
                    Ok(format!("Extraído en {n} ({})", dest.display()))
                }
                ArchiveOutcome::NeedPassword => Err("NEED_PASSWORD".to_string()),
                ArchiveOutcome::WrongPassword => Err("WRONG_PASSWORD".to_string()),
                ArchiveOutcome::Unsupported => Err("Formato no soportado".to_string()),
                ArchiveOutcome::Failed(e) => Err(e),
            };
            let _ = tx.send(res);
            ctx_c.request_repaint();
        });
    }
}

impl ExtractPrompt {
    fn clone_with_pw(&self, pw: &str) -> Self {
        Self {
            archive: self.archive.clone(),
            password: pw.to_string(),
            wrong: self.wrong,
        }
    }
}
