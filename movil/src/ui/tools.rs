use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};

use egui::RichText;

use crate::core::rutas::{Rutas, move_robust, unique_dest};
use crate::core::scanner::{
    find_duplicates, mtime_ms, scan_large_files_with_progress, scan_recoverable_cancellable,
    scan_similar_photos, scan_whatsapp_cancellable,
};
use crate::core::shredder::{overwrite_free_space, overwritable_free_bytes, shred_file};
use crate::core::trash::TrashStore;
use crate::core::{format_bytes, format_date_ms};
use crate::i18n::Tr;
use crate::models::{
    Arch, DuplicateGroup, FileKind, InstalledAppInfo, PermissionsState, SimilarGroup, TrashItem,
    WaGroup,
};
use crate::platform::android_bridge;
use crate::theme::{
    CasillaIcon, Palette, draw_badge, draw_barra, draw_card_box, draw_casilla, draw_tarjeta_hero,
    heading_font, outline_pill_btn, pill_btn,
};
use crate::ui::preview::{AsyncImageCache, PreviewAction, draw_item_thumb, show_preview_modal};
use crate::ui::{Route, UiNav, kind_casilla_icon};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewTarget {
    Large,
    Duplicates,
    Similar,
    Whatsapp,
    Recover,
}

pub struct ToolsState {
    // Archivos grandes (escaneo único + filtrado instantáneo en memoria)
    pub large_filter: Option<FileKind>,
    pub large_min_mb: u64,
    pub large_all: Vec<Arch>,
    pub large_items: Vec<Arch>,
    pub large_sel: HashSet<PathBuf>,
    pub large_scanned: bool,
    large_rx: Option<Receiver<Vec<Arch>>>,
    large_busy: bool,
    large_cancel: Arc<AtomicBool>,
    large_progress: Arc<AtomicU64>,

    // Duplicados
    pub dup_groups: Vec<DuplicateGroup>,
    pub dup_sel: HashSet<PathBuf>,
    pub dup_scanned: bool,
    dup_keep_newest: bool,
    dup_rx: Option<Receiver<Vec<DuplicateGroup>>>,
    dup_busy: bool,
    dup_cancel: Arc<AtomicBool>,

    // Fotos parecidas
    pub sim_groups: Vec<SimilarGroup>,
    pub sim_sel: HashSet<PathBuf>,
    pub sim_scanned: bool,
    sim_rx: Option<Receiver<Vec<SimilarGroup>>>,
    sim_busy: bool,
    sim_cancel: Arc<AtomicBool>,

    // WhatsApp
    pub wa_groups: Vec<WaGroup>,
    pub wa_sel: HashSet<PathBuf>,
    pub wa_expanded: usize,
    pub wa_scanned: bool,
    wa_rx: Option<Receiver<Vec<WaGroup>>>,
    wa_busy: bool,
    wa_cancel: Arc<AtomicBool>,

    // Apps instaladas
    pub apps: Vec<InstalledAppInfo>,
    pub apps_err: Option<String>,
    pub apps_days_filter: i64,
    pub apps_show_system: bool,
    pub apps_scanned: bool,
    apps_rx: Option<Receiver<Result<Vec<InstalledAppInfo>, String>>>,
    apps_busy: bool,

    // Papelera
    pub trash_items: Vec<TrashItem>,
    pub trash_sel: HashSet<String>,
    confirm_empty_trash: bool,

    // Recuperar
    pub rec_filter: Option<FileKind>,
    pub rec_items: Vec<Arch>,
    pub rec_sel: HashSet<PathBuf>,
    pub rec_scanned: bool,
    rec_rx: Option<Receiver<Vec<Arch>>>,
    rec_busy: bool,
    rec_cancel: Arc<AtomicBool>,

    // Borrado seguro + selector visual integrado
    pub shred_list: Vec<PathBuf>,
    pub shred_input: String,
    pub shred_working: bool,
    shred_manual_open: bool,
    shred_picker_open: bool,
    shred_picker_dir: PathBuf,
    shred_picker_entries: Vec<Arch>,
    shred_picker_sel: HashSet<PathBuf>,
    shred_written: Arc<AtomicU64>,
    shred_cancel: Option<Arc<AtomicBool>>,
    shred_rx: Option<Receiver<String>>,

    // Vista previa compartida antes de borrar
    preview_target: Option<(Arch, PreviewTarget)>,
}

impl Default for ToolsState {
    fn default() -> Self {
        Self {
            large_filter: None,
            large_min_mb: 1,
            large_all: Vec::new(),
            large_items: Vec::new(),
            large_sel: HashSet::new(),
            large_scanned: false,
            large_rx: None,
            large_busy: false,
            large_cancel: Arc::new(AtomicBool::new(false)),
            large_progress: Arc::new(AtomicU64::new(0)),

            dup_groups: Vec::new(),
            dup_sel: HashSet::new(),
            dup_scanned: false,
            dup_keep_newest: false,
            dup_rx: None,
            dup_busy: false,
            dup_cancel: Arc::new(AtomicBool::new(false)),

            sim_groups: Vec::new(),
            sim_sel: HashSet::new(),
            sim_scanned: false,
            sim_rx: None,
            sim_busy: false,
            sim_cancel: Arc::new(AtomicBool::new(false)),

            wa_groups: Vec::new(),
            wa_sel: HashSet::new(),
            wa_expanded: 0,
            wa_scanned: false,
            wa_rx: None,
            wa_busy: false,
            wa_cancel: Arc::new(AtomicBool::new(false)),

            apps: Vec::new(),
            apps_err: None,
            apps_days_filter: 0,
            apps_show_system: false,
            apps_scanned: false,
            apps_rx: None,
            apps_busy: false,

            trash_items: Vec::new(),
            trash_sel: HashSet::new(),
            confirm_empty_trash: false,

            rec_filter: None,
            rec_items: Vec::new(),
            rec_sel: HashSet::new(),
            rec_scanned: false,
            rec_rx: None,
            rec_busy: false,
            rec_cancel: Arc::new(AtomicBool::new(false)),

            shred_list: Vec::new(),
            shred_input: String::new(),
            shred_working: false,
            shred_manual_open: false,
            shred_picker_open: false,
            shred_picker_dir: PathBuf::new(),
            shred_picker_entries: Vec::new(),
            shred_picker_sel: HashSet::new(),
            shred_written: Arc::new(AtomicU64::new(0)),
            shred_cancel: None,
            shred_rx: None,

            preview_target: None,
        }
    }
}

impl ToolsState {
    pub fn has_modal_open(&self) -> bool {
        self.preview_target.is_some() || self.shred_picker_open || self.confirm_empty_trash
    }

    pub fn close_top_modal(&mut self) -> bool {
        if self.preview_target.take().is_some() {
            return true;
        }
        if self.shred_picker_open {
            self.shred_picker_open = false;
            return true;
        }
        if self.confirm_empty_trash {
            self.confirm_empty_trash = false;
            return true;
        }
        false
    }

    pub fn refilter_large(&mut self) {
        let min_b = self.large_min_mb * 1024 * 1024;
        let kind = self.large_filter;
        let mut filtered: Vec<Arch> = self
            .large_all
            .iter()
            .filter(|a| a.size >= min_b && kind.is_none_or(|k| a.kind == k))
            .cloned()
            .collect();
        filtered.sort_by(|a, b| b.size.cmp(&a.size));
        self.large_items = filtered;
        let valid: HashSet<PathBuf> = self.large_items.iter().map(|a| a.path.clone()).collect();
        self.large_sel.retain(|p| valid.contains(p));
    }

    pub fn ensure_large(&mut self, ctx: &egui::Context, rutas: Rutas, perms: PermissionsState) {
        if self.large_scanned {
            self.refilter_large();
            return;
        }
        if !self.large_busy {
            self.trigger_large(ctx, rutas, perms);
        }
    }

    pub fn trigger_large(&mut self, ctx: &egui::Context, rutas: Rutas, perms: PermissionsState) {
        self.large_cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU64::new(0));
        self.large_cancel = cancel.clone();
        self.large_progress = progress.clone();
        self.large_busy = true;
        self.large_sel.clear();
        let (tx, rx) = mpsc::channel();
        self.large_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let mut items = if !perms.all_files && perms.media {
                android_bridge::query_mediastore_files(&rutas)
            } else {
                scan_large_files_with_progress(&rutas, None, 0, &cancel, &progress)
            };
            if !cancel.load(Ordering::Relaxed) && items.is_empty() && perms.media {
                items = android_bridge::query_mediastore_files(&rutas);
            }
            let _ = tx.send(items);
            ctx_c.request_repaint();
        });
    }

    pub fn set_duplicates_from_clean(&mut self, dups: Vec<DuplicateGroup>) {
        if !self.dup_busy {
            self.dup_groups = dups;
            self.dup_scanned = true;
            self.dup_sel.clear();
        }
    }

    pub fn ensure_duplicates(&mut self, ctx: &egui::Context, rutas: Rutas, perms: PermissionsState) {
        if !self.dup_scanned && !self.dup_busy {
            self.trigger_duplicates(ctx, rutas, perms);
        }
    }

    pub fn trigger_duplicates(&mut self, ctx: &egui::Context, rutas: Rutas, perms: PermissionsState) {
        self.dup_cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.dup_cancel = cancel.clone();
        self.dup_busy = true;
        self.dup_sel.clear();
        let (tx, rx) = mpsc::channel();
        self.dup_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let dummy = AtomicU64::new(0);
            let mut files = if !perms.all_files && perms.media {
                android_bridge::query_mediastore_files(&rutas)
            } else {
                scan_large_files_with_progress(&rutas, None, 1024, &cancel, &dummy)
            };
            if !cancel.load(Ordering::Relaxed) && files.is_empty() && perms.media {
                files = android_bridge::query_mediastore_files(&rutas);
            }
            let dups = if cancel.load(Ordering::Relaxed) {
                Vec::new()
            } else {
                find_duplicates(&files, 1024, &cancel)
            };
            let _ = tx.send(dups);
            ctx_c.request_repaint();
        });
    }

    pub fn ensure_similar(&mut self, ctx: &egui::Context, rutas: Rutas) {
        if !self.sim_scanned && !self.sim_busy {
            self.trigger_similar(ctx, rutas);
        }
    }

    pub fn trigger_similar(&mut self, ctx: &egui::Context, rutas: Rutas) {
        self.sim_cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.sim_cancel = cancel.clone();
        self.sim_busy = true;
        self.sim_sel.clear();
        let (tx, rx) = mpsc::channel();
        self.sim_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(scan_similar_photos(&rutas, &cancel));
            ctx_c.request_repaint();
        });
    }

    pub fn ensure_whatsapp(&mut self, ctx: &egui::Context, rutas: Rutas) {
        if !self.wa_scanned && !self.wa_busy {
            self.trigger_whatsapp(ctx, rutas);
        }
    }

    pub fn trigger_whatsapp(&mut self, ctx: &egui::Context, rutas: Rutas) {
        self.wa_cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.wa_cancel = cancel.clone();
        self.wa_busy = true;
        self.wa_sel.clear();
        let (tx, rx) = mpsc::channel();
        self.wa_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(scan_whatsapp_cancellable(&rutas, &cancel));
            ctx_c.request_repaint();
        });
    }

    pub fn ensure_apps(&mut self, ctx: &egui::Context) {
        if (!self.apps_scanned || self.apps_err.is_some()) && !self.apps_busy {
            self.trigger_apps(ctx);
        }
    }

    pub fn trigger_apps(&mut self, ctx: &egui::Context) {
        if self.apps_busy {
            return;
        }
        self.apps_busy = true;
        self.apps_err = None;
        let (tx, rx) = mpsc::channel();
        self.apps_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(android_bridge::list_installed_apps());
            ctx_c.request_repaint();
        });
    }

    pub fn reload_trash(&mut self, trash: &TrashStore, rutas: &Rutas) {
        self.trash_items = trash.list_items(rutas);
        self.trash_sel.clear();
    }

    pub fn ensure_recover(&mut self, ctx: &egui::Context, rutas: Rutas) {
        if !self.rec_scanned && !self.rec_busy {
            self.trigger_recover(ctx, rutas);
        }
    }

    pub fn trigger_recover(&mut self, ctx: &egui::Context, rutas: Rutas) {
        self.rec_cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.rec_cancel = cancel.clone();
        self.rec_busy = true;
        self.rec_sel.clear();
        let filter = self.rec_filter;
        let (tx, rx) = mpsc::channel();
        self.rec_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(scan_recoverable_cancellable(&rutas, filter, &cancel));
            ctx_c.request_repaint();
        });
    }

    pub fn add_shred_paths(&mut self, paths: Vec<PathBuf>, rutas: &Rutas) -> usize {
        let mut added = 0usize;
        for p in paths {
            let target = rutas.can_edit(&p).unwrap_or(p);
            if target.is_file() && !self.shred_list.contains(&target) {
                self.shred_list.push(target);
                added += 1;
            }
        }
        added
    }

    fn reload_shred_picker(&mut self, dir: PathBuf) {
        self.shred_picker_dir = dir.clone();
        self.shred_picker_entries.clear();
        let Ok(rd) = fs::read_dir(&dir) else {
            return;
        };
        let mut out = Vec::new();
        for entry in rd.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name == ".DiskPulse" || name.starts_with('.') {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let is_dir = meta.is_dir();
            let size = if is_dir { 0 } else { meta.len() };
            out.push(Arch::new(p, name, size, mtime_ms(&meta), is_dir));
        }
        out.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        self.shred_picker_entries = out;
    }

    fn poll_all(&mut self, nav: &mut Vec<UiNav>) {
        if let Some(rx) = &self.large_rx
            && let Ok(v) = rx.try_recv()
        {
            let cancelled = self.large_cancel.load(Ordering::Relaxed);
            self.large_busy = false;
            self.large_rx = None;
            if !cancelled {
                self.large_all = v;
                self.large_scanned = true;
                self.refilter_large();
            }
        }
        if let Some(rx) = &self.dup_rx
            && let Ok(v) = rx.try_recv()
        {
            let cancelled = self.dup_cancel.load(Ordering::Relaxed);
            self.dup_busy = false;
            self.dup_rx = None;
            if !cancelled {
                self.dup_groups = v;
                self.dup_scanned = true;
            }
        }
        if let Some(rx) = &self.sim_rx
            && let Ok(v) = rx.try_recv()
        {
            let cancelled = self.sim_cancel.load(Ordering::Relaxed);
            self.sim_busy = false;
            self.sim_rx = None;
            if !cancelled {
                self.sim_groups = v;
                self.sim_scanned = true;
            }
        }
        if let Some(rx) = &self.wa_rx
            && let Ok(v) = rx.try_recv()
        {
            let cancelled = self.wa_cancel.load(Ordering::Relaxed);
            self.wa_busy = false;
            self.wa_rx = None;
            if !cancelled {
                self.wa_groups = v;
                self.wa_scanned = true;
            }
        }
        if let Some(rx) = &self.apps_rx
            && let Ok(res) = rx.try_recv()
        {
            self.apps_busy = false;
            self.apps_rx = None;
            self.apps_scanned = true;
            match res {
                Ok(mut list) => {
                    list.sort_by(|a, b| {
                        b.total_bytes()
                            .cmp(&a.total_bytes())
                            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                    });
                    self.apps = list;
                    self.apps_err = None;
                }
                Err(e) => self.apps_err = Some(e),
            }
        }
        if let Some(rx) = &self.rec_rx
            && let Ok(v) = rx.try_recv()
        {
            let cancelled = self.rec_cancel.load(Ordering::Relaxed);
            self.rec_busy = false;
            self.rec_rx = None;
            if !cancelled {
                self.rec_items = v;
                self.rec_scanned = true;
            }
        }
        if let Some(rx) = &self.shred_rx
            && let Ok(msg) = rx.try_recv()
        {
            self.shred_working = false;
            self.shred_rx = None;
            self.shred_cancel = None;
            self.shred_list.clear();
            nav.push(UiNav::RefreshStorage);
            nav.push(UiNav::Toast(msg));
        }
    }

    fn show_active_preview(
        &mut self,
        ctx: &egui::Context,
        cache: &mut AsyncImageCache,
        pal: &Palette,
        tr: &Tr,
    ) {
        let Some((item, kind)) = self.preview_target.clone() else {
            return;
        };
        let is_sel = match kind {
            PreviewTarget::Large => Some(self.large_sel.contains(&item.path)),
            PreviewTarget::Duplicates => Some(self.dup_sel.contains(&item.path)),
            PreviewTarget::Similar => Some(self.sim_sel.contains(&item.path)),
            PreviewTarget::Whatsapp => Some(self.wa_sel.contains(&item.path)),
            PreviewTarget::Recover => Some(self.rec_sel.contains(&item.path)),
        };
        match show_preview_modal(ctx, cache, pal, tr, &item, is_sel) {
            PreviewAction::ToggleSelect => {
                let set = match kind {
                    PreviewTarget::Large => &mut self.large_sel,
                    PreviewTarget::Duplicates => &mut self.dup_sel,
                    PreviewTarget::Similar => &mut self.sim_sel,
                    PreviewTarget::Whatsapp => &mut self.wa_sel,
                    PreviewTarget::Recover => &mut self.rec_sel,
                };
                if !set.remove(&item.path) {
                    set.insert(item.path);
                }
            }
            PreviewAction::Close => self.preview_target = None,
            PreviewAction::None => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show_large(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        perms: PermissionsState,
        rutas: &Rutas,
        trash: &TrashStore,
        cache: &mut AsyncImageCache,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll_all(nav);
        header_back(ui, pal, tr, tr.large_files(), nav);

        ui.horizontal_wrapped(|ui| {
            for (lbl, k) in [
                (tr.all(), None),
                (tr.kind_name(FileKind::Image), Some(FileKind::Image)),
                (tr.kind_name(FileKind::Video), Some(FileKind::Video)),
                (tr.kind_name(FileKind::Audio), Some(FileKind::Audio)),
                (tr.kind_name(FileKind::Doc), Some(FileKind::Doc)),
                ("APK", Some(FileKind::Apk)),
                (tr.kind_name(FileKind::Zip), Some(FileKind::Zip)),
            ] {
                let active = self.large_filter == k;
                if ui
                    .add(if active {
                        pill_btn(RichText::new(lbl).strong().color(pal.on_primary), pal.primary)
                    } else {
                        outline_pill_btn(lbl, pal)
                    })
                    .clicked()
                {
                    self.large_filter = k;
                    if self.large_scanned {
                        self.refilter_large();
                    } else if !self.large_busy {
                        self.trigger_large(ui.ctx(), rutas.clone(), perms);
                    }
                }
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("Mín: {} MB", self.large_min_mb))
                    .size(12.5)
                    .color(pal.text_muted),
            );
            for mb in [0u64, 1, 10, 50, 100] {
                let act = self.large_min_mb == mb;
                if ui
                    .add(if act {
                        pill_btn(
                            RichText::new(format!("{mb}M")).strong().color(pal.on_primary),
                            pal.primary,
                        )
                    } else {
                        outline_pill_btn(format!("{mb}M"), pal)
                    })
                    .clicked()
                {
                    self.large_min_mb = mb;
                    if self.large_scanned {
                        self.refilter_large();
                    } else if !self.large_busy {
                        self.trigger_large(ui.ctx(), rutas.clone(), perms);
                    }
                }
            }
            if !self.large_busy && ui.add(outline_pill_btn("↻", pal)).clicked() {
                self.trigger_large(ui.ctx(), rutas.clone(), perms);
            }
        });

        if !self.large_items.is_empty() || !self.large_sel.is_empty() {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if !self.large_items.is_empty()
                    && ui.add(outline_pill_btn(tr.select_all(), pal)).clicked()
                {
                    for it in self.large_items.iter().take(150) {
                        self.large_sel.insert(it.path.clone());
                    }
                }
                if !self.large_sel.is_empty() {
                    if ui.add(outline_pill_btn(tr.clear_sel(), pal)).clicked() {
                        self.large_sel.clear();
                    }
                    if ui
                        .add(pill_btn(
                            RichText::new(format!("{} ({})", tr.delete(), self.large_sel.len()))
                                .strong()
                                .color(pal.on_primary),
                            pal.danger,
                        ))
                        .clicked()
                    {
                        let mut removed = HashSet::new();
                        for p in &self.large_sel {
                            if trash.send_to_trash(p, rutas).is_ok() {
                                removed.insert(p.clone());
                            }
                        }
                        let n = removed.len();
                        self.large_all.retain(|a| !removed.contains(&a.path));
                        self.large_sel.clear();
                        self.refilter_large();
                        nav.push(UiNav::RefreshStorage);
                        nav.push(UiNav::Toast(format!("{n} enviados a papelera")));
                    }
                }
            });
        }

        if self.large_busy {
            ui.add_space(8.0);
            draw_card_box(ui, pal, None, 14, |ui| {
                let count = self.large_progress.load(Ordering::Relaxed);
                ui.horizontal_wrapped(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new(format!(
                            "{} ({count} archivos)",
                            tr.t("Buscando archivos…", "Scanning files…")
                        ))
                        .color(pal.primary),
                    );
                    if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                        self.large_cancel.store(true, Ordering::Relaxed);
                        self.large_busy = false;
                    }
                });
            });
            ui.ctx().request_repaint();
            return;
        }

        ui.add_space(6.0);
        if self.large_items.is_empty() {
            draw_card_box(ui, pal, None, 18, |ui| {
                if !perms.all_files && !perms.media {
                    ui.label(
                        RichText::new(tr.t("Permiso requerido", "Permission required"))
                            .font(heading_font(15.0))
                            .strong()
                            .color(pal.text),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(tr.t(
                                "Concede acceso a archivos o multimedia para listar tus archivos.",
                                "Grant storage or media permission to list files.",
                            ))
                            .size(12.5)
                            .color(pal.text_muted),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);
                    if ui
                        .add(pill_btn(
                            RichText::new(tr.grant_access()).strong().color(pal.on_primary),
                            pal.primary,
                        ))
                        .clicked()
                    {
                        nav.push(UiNav::Go(Route::Permissions));
                    }
                } else {
                    ui.label(
                        RichText::new(tr.t(
                            "No se encontraron archivos con este filtro",
                            "No files found for this filter",
                        ))
                        .font(heading_font(14.5))
                        .strong()
                        .color(pal.text),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(tr.t(
                                "Prueba bajar el mínimo a 0M o elegir otro tipo de archivo.",
                                "Try lowering the threshold to 0M or changing the type filter.",
                            ))
                            .size(12.0)
                            .color(pal.text_muted),
                        )
                        .wrap(),
                    );
                }
            });
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("large_scroll")
            .show(ui, |ui| {
                for item in self.large_items.iter().take(200) {
                    let mut ch = self.large_sel.contains(&item.path);
                    let mut open_preview = false;
                    let resp = draw_card_box(ui, pal, None, 10, |ui| {
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut ch, "").changed() {
                                if ch {
                                    self.large_sel.insert(item.path.clone());
                                } else {
                                    self.large_sel.remove(&item.path);
                                }
                            }
                            if draw_item_thumb(ui, cache, pal, item, 46.0).clicked() {
                                open_preview = true;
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
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "{} · {}",
                                            format_bytes(item.size),
                                            item.path.display()
                                        ))
                                        .size(11.5)
                                        .color(pal.text_muted),
                                    )
                                    .truncate(),
                                );
                            });
                        });
                    });
                    if open_preview || resp.interact(egui::Sense::click()).clicked() {
                        self.preview_target = Some((item.clone(), PreviewTarget::Large));
                    }
                    ui.add_space(6.0);
                }
                ui.add_space(16.0);
            });

        self.show_active_preview(ui.ctx(), cache, pal, tr);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show_duplicates(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        perms: PermissionsState,
        rutas: &Rutas,
        trash: &TrashStore,
        cache: &mut AsyncImageCache,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll_all(nav);
        header_back(ui, pal, tr, tr.duplicates(), nav);

        draw_tarjeta_hero(ui, pal, 16, |ui| {
            ui.label(
                RichText::new(tr.t("Encuentra copias repetidas", "Find repeated files"))
                    .font(heading_font(16.0))
                    .strong()
                    .color(pal.text),
            );
            ui.label(
                RichText::new(tr.t(
                    "Tamaño exacto -> Huella parcial -> SHA-256 completo (min 1 KB).",
                    "Exact size -> Partial hash -> Full SHA-256 (min 1 KB).",
                ))
                .size(12.5)
                .color(pal.text_muted),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if self.dup_busy {
                    ui.spinner();
                    ui.label(RichText::new(tr.analyzing()).color(pal.primary));
                    if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                        self.dup_cancel.store(true, Ordering::Relaxed);
                        self.dup_busy = false;
                    }
                } else {
                    if ui
                        .add(pill_btn(
                            RichText::new(tr.analyze()).strong().color(pal.on_primary),
                            pal.primary,
                        ))
                        .clicked()
                    {
                        self.trigger_duplicates(ui.ctx(), rutas.clone(), perms);
                    }
                    if !self.dup_groups.is_empty() {
                        if ui
                            .add(outline_pill_btn(
                                if self.dup_keep_newest {
                                    tr.t("Conservar reciente", "Keep newest")
                                } else {
                                    tr.t("Conservar antiguo", "Keep oldest")
                                },
                                pal,
                            ))
                            .clicked()
                        {
                            self.dup_keep_newest = !self.dup_keep_newest;
                        }
                        if ui
                            .add(outline_pill_btn(tr.t("Marcar sobrantes", "Auto-mark copies"), pal))
                            .clicked()
                        {
                            self.dup_sel.clear();
                            for g in &self.dup_groups {
                                let keep_idx = if self.dup_keep_newest {
                                    g.files
                                        .iter()
                                        .enumerate()
                                        .max_by_key(|(_, f)| f.modified_ms)
                                        .map(|(i, _)| i)
                                        .unwrap_or(0)
                                } else {
                                    g.files
                                        .iter()
                                        .enumerate()
                                        .min_by_key(|(_, f)| f.modified_ms)
                                        .map(|(i, _)| i)
                                        .unwrap_or(0)
                                };
                                for (i, f) in g.files.iter().enumerate() {
                                    if i != keep_idx {
                                        self.dup_sel.insert(f.path.clone());
                                    }
                                }
                            }
                        }
                    }
                    if !self.dup_sel.is_empty()
                        && ui
                            .add(pill_btn(
                                RichText::new(format!("{} ({})", tr.delete(), self.dup_sel.len()))
                                    .strong()
                                    .color(pal.on_primary),
                                pal.danger,
                            ))
                            .clicked()
                    {
                        let mut removed = HashSet::new();
                        for p in &self.dup_sel {
                            if trash.send_to_trash(p, rutas).is_ok() {
                                removed.insert(p.clone());
                            }
                        }
                        let ok = removed.len();
                        for g in &mut self.dup_groups {
                            g.files.retain(|f| !removed.contains(&f.path));
                        }
                        self.dup_groups.retain(|g| g.files.len() > 1);
                        self.dup_sel.clear();
                        nav.push(UiNav::RefreshStorage);
                        nav.push(UiNav::Toast(format!("{ok} duplicado(s) a papelera")));
                    }
                }
            });
        });
        ui.add_space(10.0);

        if !self.dup_busy && self.dup_scanned && self.dup_groups.is_empty() {
            draw_card_box(ui, pal, None, 16, |ui| {
                ui.label(
                    RichText::new(tr.t("No se encontraron duplicados", "No duplicates found"))
                        .font(heading_font(14.5))
                        .strong()
                        .color(pal.text),
                );
            });
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("dup_scroll")
            .show(ui, |ui| {
                for (gi, g) in self.dup_groups.iter().take(80).enumerate() {
                    draw_card_box(ui, pal, None, 12, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "Grupo {} · {} copias · {} c/u",
                                gi + 1,
                                g.files.len(),
                                format_bytes(g.file_size)
                            ))
                            .font(heading_font(13.5))
                            .strong()
                            .color(pal.text),
                        );
                        ui.add_space(4.0);
                        for (fi, f) in g.files.iter().enumerate() {
                            let mut ch = self.dup_sel.contains(&f.path);
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut ch, "").changed() {
                                    if ch {
                                        self.dup_sel.insert(f.path.clone());
                                    } else {
                                        self.dup_sel.remove(&f.path);
                                    }
                                }
                                if draw_item_thumb(ui, cache, pal, f, 36.0).clicked() {
                                    self.preview_target =
                                        Some((f.clone(), PreviewTarget::Duplicates));
                                }
                                if fi == 0 {
                                    draw_badge(
                                        ui,
                                        "Original",
                                        pal.secondary_container,
                                        pal.on_secondary_container,
                                    );
                                }
                                let r = ui.add(
                                    egui::Label::new(
                                        RichText::new(f.path.to_string_lossy().as_ref())
                                            .size(12.0)
                                            .color(pal.text_muted),
                                    )
                                    .truncate()
                                    .sense(egui::Sense::click()),
                                );
                                if r.clicked() {
                                    self.preview_target =
                                        Some((f.clone(), PreviewTarget::Duplicates));
                                }
                            });
                        }
                    });
                    ui.add_space(8.0);
                }
                ui.add_space(16.0);
            });

        self.show_active_preview(ui.ctx(), cache, pal, tr);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show_similar(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        trash: &TrashStore,
        cache: &mut AsyncImageCache,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll_all(nav);
        header_back(ui, pal, tr, tr.similar_photos(), nav);

        ui.horizontal_wrapped(|ui| {
            if self.sim_busy {
                ui.spinner();
                ui.label(RichText::new(tr.analyzing()).color(pal.primary));
                if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                    self.sim_cancel.store(true, Ordering::Relaxed);
                    self.sim_busy = false;
                }
            } else {
                if ui
                    .add(pill_btn(
                        RichText::new(tr.t("Comparar fotos", "Compare photos"))
                            .strong()
                            .color(pal.on_primary),
                        pal.primary,
                    ))
                    .clicked()
                {
                    self.trigger_similar(ui.ctx(), rutas.clone());
                }
                if !self.sim_groups.is_empty()
                    && ui
                        .add(outline_pill_btn(
                            tr.t("Marcar repetidas (deja la mejor)", "Mark copies (keep best)"),
                            pal,
                        ))
                        .clicked()
                {
                    self.sim_sel.clear();
                    for g in &self.sim_groups {
                        for p in g.photos.iter().skip(1) {
                            self.sim_sel.insert(p.path.clone());
                        }
                    }
                }
                if !self.sim_sel.is_empty()
                    && ui
                        .add(pill_btn(
                            RichText::new(format!("{} ({})", tr.delete(), self.sim_sel.len()))
                                .strong()
                                .color(pal.on_primary),
                            pal.danger,
                        ))
                        .clicked()
                {
                    let mut removed = HashSet::new();
                    for p in &self.sim_sel {
                        if trash.send_to_trash(p, rutas).is_ok() {
                            removed.insert(p.clone());
                        }
                    }
                    let ok = removed.len();
                    for g in &mut self.sim_groups {
                        g.photos.retain(|p| !removed.contains(&p.path));
                    }
                    self.sim_groups.retain(|g| g.photos.len() > 1);
                    self.sim_sel.clear();
                    nav.push(UiNav::RefreshStorage);
                    nav.push(UiNav::Toast(format!("{ok} fotos a papelera")));
                }
            }
        });
        ui.add_space(8.0);

        if !self.sim_busy && self.sim_scanned && self.sim_groups.is_empty() {
            draw_card_box(ui, pal, None, 16, |ui| {
                ui.label(
                    RichText::new(tr.t("Sin fotos parecidas detectadas", "No similar photos found"))
                        .color(pal.text_muted),
                );
            });
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("sim_scroll")
            .show(ui, |ui| {
                for g in self.sim_groups.clone() {
                    draw_card_box(ui, pal, None, 12, |ui| {
                        ui.label(
                            RichText::new(format!("{} fotos parecidas", g.photos.len()))
                                .font(heading_font(14.0))
                                .strong()
                                .color(pal.text),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (idx, p) in g.photos.iter().enumerate() {
                                let is_sel = self.sim_sel.contains(&p.path);
                                ui.vertical(|ui| {
                                    if draw_item_thumb(ui, cache, pal, p, 84.0).clicked() {
                                        self.preview_target =
                                            Some((p.clone(), PreviewTarget::Similar));
                                    }
                                    if idx == 0 {
                                        draw_badge(
                                            ui,
                                            tr.t("Mejor", "Best"),
                                            pal.secondary_container,
                                            pal.on_secondary_container,
                                        );
                                    }
                                    let mut ch = is_sel;
                                    if ui.checkbox(&mut ch, format_bytes(p.size)).changed() {
                                        if ch {
                                            self.sim_sel.insert(p.path.clone());
                                        } else {
                                            self.sim_sel.remove(&p.path);
                                        }
                                    }
                                });
                            }
                        });
                    });
                    ui.add_space(8.0);
                }
                ui.add_space(16.0);
            });

        self.show_active_preview(ui.ctx(), cache, pal, tr);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show_whatsapp(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        perms: PermissionsState,
        rutas: &Rutas,
        trash: &TrashStore,
        cache: &mut AsyncImageCache,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll_all(nav);
        header_back(ui, pal, tr, tr.whatsapp_clean(), nav);

        let total_wa: u64 = self.wa_groups.iter().map(|g| g.total_bytes()).sum();
        draw_tarjeta_hero(ui, pal, 14, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr.t("Archivos multimedia de WhatsApp", "WhatsApp media"))
                            .size(12.5)
                            .color(pal.text_muted),
                    );
                    ui.label(
                        RichText::new(format_bytes(total_wa))
                            .font(heading_font(24.0))
                            .strong()
                            .color(pal.primary),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.wa_busy {
                        if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                            self.wa_cancel.store(true, Ordering::Relaxed);
                            self.wa_busy = false;
                        }
                    } else if ui.add(outline_pill_btn("↻", pal)).clicked() {
                        self.trigger_whatsapp(ui.ctx(), rutas.clone());
                    }
                });
            });
            ui.add(
                egui::Label::new(
                    RichText::new(tr.t(
                        "Nunca toca chats ni copias de seguridad (.crypt).",
                        "Never touches chats or message database backups.",
                    ))
                    .size(12.0)
                    .color(pal.text_muted),
                )
                .wrap(),
            );
        });
        ui.add_space(8.0);

        if !self.wa_sel.is_empty()
            && ui
                .add(pill_btn(
                    RichText::new(format!("{} ({})", tr.delete(), self.wa_sel.len()))
                        .strong()
                        .color(pal.on_primary),
                    pal.danger,
                ))
                .clicked()
        {
            let mut removed = HashSet::new();
            for p in &self.wa_sel {
                if trash.send_to_trash(p, rutas).is_ok() {
                    removed.insert(p.clone());
                }
            }
            let ok = removed.len();
            for g in &mut self.wa_groups {
                g.files.retain(|f| !removed.contains(&f.path));
            }
            self.wa_groups.retain(|g| !g.files.is_empty());
            self.wa_sel.clear();
            nav.push(UiNav::RefreshStorage);
            nav.push(UiNav::Toast(format!("{ok} elemento(s) de WhatsApp a papelera")));
        }

        if self.wa_busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(tr.analyzing()).color(pal.primary));
            });
            ui.ctx().request_repaint();
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("wa_scroll")
            .show(ui, |ui| {
                if self.wa_groups.is_empty() {
                    draw_card_box(ui, pal, None, 18, |ui| {
                        ui.label(
                            RichText::new(tr.t(
                                "No hay archivos de WhatsApp detectados.",
                                "No WhatsApp media found.",
                            ))
                            .font(heading_font(14.5))
                            .strong()
                            .color(pal.text),
                        );
                        if !perms.all_files {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(tr.t(
                                        "Android requiere «Acceso a todos los archivos» para leer Android/media/com.whatsapp.",
                                        "Android requires All Files access to scan Android/media/com.whatsapp.",
                                    ))
                                    .size(12.0)
                                    .color(pal.text_muted),
                                )
                                .wrap(),
                            );
                            ui.add_space(6.0);
                            if ui
                                .add(pill_btn(
                                    RichText::new(tr.grant_access()).strong().color(pal.on_primary),
                                    pal.primary,
                                ))
                                .clicked()
                            {
                                nav.push(UiNav::Go(Route::Permissions));
                            }
                        }
                    });
                    return;
                }
                for (gi, g) in self.wa_groups.iter().enumerate() {
                    draw_card_box(ui, pal, None, 12, |ui| {
                        ui.horizontal(|ui| {
                            draw_casilla(ui, 38.0, pal.secondary, CasillaIcon::Whatsapp);
                            ui.add_space(8.0);
                            let tw = (ui.available_width() - 48.0).max(80.0);
                            ui.vertical(|ui| {
                                ui.set_width(tw);
                                ui.label(
                                    RichText::new(tr.wa_type_name(g.kind))
                                        .font(heading_font(14.5))
                                        .strong()
                                        .color(pal.text),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} archivos · {}",
                                        g.files.len(),
                                        format_bytes(g.total_bytes())
                                    ))
                                    .size(12.0)
                                    .color(pal.text_muted),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(outline_pill_btn(
                                        if self.wa_expanded == gi { "-" } else { "+" },
                                        pal,
                                    ))
                                    .clicked()
                                {
                                    self.wa_expanded =
                                        if self.wa_expanded == gi { usize::MAX } else { gi };
                                }
                            });
                        });
                        if self.wa_expanded == gi {
                            ui.add_space(6.0);
                            for f in g.files.iter().take(120) {
                                let mut ch = self.wa_sel.contains(&f.path);
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut ch, "").changed() {
                                        if ch {
                                            self.wa_sel.insert(f.path.clone());
                                        } else {
                                            self.wa_sel.remove(&f.path);
                                        }
                                    }
                                    if draw_item_thumb(ui, cache, pal, f, 40.0).clicked() {
                                        self.preview_target =
                                            Some((f.clone(), PreviewTarget::Whatsapp));
                                    }
                                    let tw = ui.available_width().max(80.0);
                                    ui.vertical(|ui| {
                                        ui.set_width(tw);
                                        let r = ui.add(
                                            egui::Label::new(
                                                RichText::new(&f.name).size(12.5).color(pal.text),
                                            )
                                            .truncate()
                                            .sense(egui::Sense::click()),
                                        );
                                        if r.clicked() {
                                            self.preview_target =
                                                Some((f.clone(), PreviewTarget::Whatsapp));
                                        }
                                        ui.label(
                                            RichText::new(format_bytes(f.size))
                                                .size(11.0)
                                                .color(pal.text_muted),
                                        );
                                    });
                                });
                                ui.add_space(3.0);
                            }
                        }
                    });
                    ui.add_space(8.0);
                }
                ui.add_space(16.0);
            });

        self.show_active_preview(ui.ctx(), cache, pal, tr);
    }

    pub fn show_apps(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        cache: &mut AsyncImageCache,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll_all(nav);
        header_back(ui, pal, tr, tr.app_usage(), nav);

        if self.apps_err.as_deref() == Some("NO_USAGE") {
            draw_card_box(ui, pal, Some(pal.primary), 16, |ui| {
                ui.label(
                    RichText::new(tr.t("Acceso de uso necesario", "Usage access required"))
                        .font(heading_font(15.0))
                        .strong()
                        .color(pal.text),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(tr.t(
                            "Android pide este permiso para medir cuánto ocupa cada app y su último uso.",
                            "Android requires Usage Access to query per-app storage and usage history.",
                        ))
                        .size(12.5)
                        .color(pal.text_muted),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);
                if ui
                    .add(pill_btn(
                        RichText::new(tr.t("Abrir ajustes", "Open settings"))
                            .strong()
                            .color(pal.on_primary),
                        pal.primary,
                    ))
                    .clicked()
                {
                    android_bridge::request_usage();
                }
            });
            return;
        }

        ui.horizontal_wrapped(|ui| {
            for (lbl, days) in [
                (tr.all(), 0),
                (tr.t("Sin usar 1 mes", "1m unused"), 30),
                (tr.t("3 meses", "3 months"), 90),
                (tr.t("6 meses", "6 months"), 180),
            ] {
                if ui
                    .add(if self.apps_days_filter == days {
                        pill_btn(RichText::new(lbl).strong().color(pal.on_primary), pal.primary)
                    } else {
                        outline_pill_btn(lbl, pal)
                    })
                    .clicked()
                {
                    self.apps_days_filter = days;
                }
            }
            if ui
                .add(if self.apps_show_system {
                    pill_btn(
                        RichText::new(tr.t("Con sistema", "With system"))
                            .strong()
                            .color(pal.on_secondary_container),
                        pal.secondary_container,
                    )
                } else {
                    outline_pill_btn(tr.t("Sistema", "System"), pal)
                })
                .clicked()
            {
                self.apps_show_system = !self.apps_show_system;
            }
        });
        ui.add_space(8.0);

        if self.apps_busy {
            draw_card_box(ui, pal, None, 16, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new(tr.t(
                            "Analizando aplicaciones y uso…",
                            "Analyzing installed apps & usage…",
                        ))
                        .color(pal.primary),
                    );
                });
            });
            ui.ctx().request_repaint();
            return;
        }

        let now = crate::core::now_ms();
        let day_ms = 24 * 60 * 60 * 1000;
        let mut filtered: Vec<InstalledAppInfo> = self
            .apps
            .iter()
            .filter(|a| {
                if !self.apps_show_system && a.is_system {
                    return false;
                }
                if self.apps_days_filter > 0 {
                    let cutoff = now.saturating_sub((self.apps_days_filter as u64) * day_ms);
                    return !a.is_system
                        && a.launchable
                        && a.pkg != "com.diskpulse.app"
                        && a.first_install_ms < cutoff
                        && a.last_used_ms < cutoff;
                }
                true
            })
            .cloned()
            .collect();
        filtered.sort_by(|a, b| {
            b.total_bytes()
                .cmp(&a.total_bytes())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });

        let total_apps_bytes: u64 = filtered.iter().map(|a| a.total_bytes()).sum();
        let max_bytes = filtered
            .iter()
            .map(|a| a.total_bytes())
            .max()
            .unwrap_or(1)
            .max(1);

        egui::ScrollArea::vertical()
            .id_salt("apps_scroll")
            .show(ui, |ui| {
                draw_tarjeta_hero(ui, pal, 16, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(if self.apps_days_filter == 0 {
                                    tr.t("Espacio ocupado por apps", "Space used by apps")
                                } else {
                                    tr.t("Apps sin usar", "Unused apps")
                                })
                                .size(12.5)
                                .color(pal.text_muted),
                            );
                            ui.label(
                                RichText::new(format_bytes(total_apps_bytes))
                                    .font(heading_font(28.0))
                                    .strong()
                                    .color(pal.primary),
                            );
                            ui.label(
                                RichText::new(format!("{} aplicaciones", filtered.len()))
                                    .size(12.0)
                                    .color(pal.text_muted),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(outline_pill_btn("↻", pal)).clicked() {
                                self.trigger_apps(ui.ctx());
                            }
                        });
                    });
                });
                ui.add_space(10.0);

                if filtered.is_empty() {
                    draw_card_box(ui, pal, None, 16, |ui| {
                        ui.label(
                            RichText::new(if self.apps_days_filter > 0 {
                                tr.t(
                                    "Has usado todas tus aplicaciones recientemente.",
                                    "All your apps have been used recently.",
                                )
                            } else {
                                tr.t(
                                    "No se encontraron aplicaciones en este filtro.",
                                    "No applications found for this filter.",
                                )
                            })
                            .color(pal.text_muted),
                        );
                    });
                    return;
                }

                for a in filtered.iter().take(150) {
                    let frac = (a.total_bytes() as f32 / max_bytes as f32).clamp(0.02, 1.0);
                    draw_card_box(ui, pal, None, 12, |ui| {
                        ui.horizontal(|ui| {
                            if let Some(tex) = cache.app_icon_for(ui.ctx(), &a.pkg) {
                                ui.image((tex.id(), egui::vec2(44.0, 44.0)));
                            } else {
                                draw_casilla(
                                    ui,
                                    44.0,
                                    pal.cat_color(crate::models::Category::Apps),
                                    CasillaIcon::Apps,
                                );
                            }
                            ui.add_space(8.0);
                            let col_w = ui.available_width().max(110.0);
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                ui.horizontal(|ui| {
                                    let name_w = (col_w - 78.0).max(70.0);
                                    ui.add_sized(
                                        [name_w, 18.0],
                                        egui::Label::new(
                                            RichText::new(&a.name)
                                                .font(heading_font(14.0))
                                                .strong()
                                                .color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format_bytes(a.total_bytes()))
                                                    .font(heading_font(13.5))
                                                    .strong()
                                                    .color(pal.primary),
                                            );
                                        },
                                    );
                                });
                                ui.add_space(4.0);
                                draw_barra(ui, frac, pal.primary, 6.0, pal);
                                ui.add_space(4.0);
                                let sub = if self.apps_days_filter == 0 {
                                    format!(
                                        "App {} · Datos {} · Caché {}",
                                        format_bytes(a.app_bytes),
                                        format_bytes(a.data_bytes),
                                        format_bytes(a.cache_bytes)
                                    )
                                } else if a.last_used_ms == 0 {
                                    tr.t("Sin registro de uso reciente", "No recent usage recorded")
                                        .to_string()
                                } else {
                                    format!("Último uso: {}", format_date_ms(a.last_used_ms))
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(sub).size(11.5).color(pal.text_muted),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if ui.add(outline_pill_btn("Info", pal)).clicked() {
                                        android_bridge::open_app_info(&a.pkg);
                                    }
                                    if !a.is_system
                                        && ui
                                            .add(pill_btn(
                                                RichText::new(tr.delete())
                                                    .size(12.0)
                                                    .strong()
                                                    .color(pal.on_primary),
                                                pal.danger,
                                            ))
                                            .clicked()
                                    {
                                        android_bridge::uninstall_app(&a.pkg);
                                    }
                                });
                            });
                        });
                    });
                    ui.add_space(6.0);
                }
                ui.add_space(16.0);
            });
    }

    pub fn show_trash(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        trash: &TrashStore,
        nav: &mut Vec<UiNav>,
    ) {
        header_back(ui, pal, tr, tr.trash(), nav);

        ui.horizontal_wrapped(|ui| {
            if !self.trash_items.is_empty()
                && ui.add(outline_pill_btn(tr.select_all(), pal)).clicked()
            {
                for it in &self.trash_items {
                    self.trash_sel.insert(it.id.clone());
                }
            }
            if !self.trash_sel.is_empty() {
                if ui
                    .add(pill_btn(
                        RichText::new(tr.t("Restaurar", "Restore"))
                            .strong()
                            .color(pal.on_primary),
                        pal.primary,
                    ))
                    .clicked()
                {
                    let mut ok = 0;
                    for it in &self.trash_items {
                        if self.trash_sel.contains(&it.id) && trash.restore(it, rutas).is_ok() {
                            ok += 1;
                        }
                    }
                    self.reload_trash(trash, rutas);
                    nav.push(UiNav::RefreshStorage);
                    nav.push(UiNav::Toast(format!("{ok} restaurado(s)")));
                }
                if ui
                    .add(pill_btn(
                        RichText::new(tr.t("Eliminar para siempre", "Delete forever"))
                            .strong()
                            .color(pal.on_primary),
                        pal.danger,
                    ))
                    .clicked()
                {
                    let mut ok = 0;
                    for it in &self.trash_items {
                        if self.trash_sel.contains(&it.id)
                            && trash.delete_forever(it, rutas).is_ok()
                        {
                            ok += 1;
                        }
                    }
                    self.reload_trash(trash, rutas);
                    nav.push(UiNav::RefreshStorage);
                    nav.push(UiNav::Toast(format!("{ok} eliminado(s)")));
                }
            } else if !self.trash_items.is_empty()
                && ui
                    .add(outline_pill_btn(tr.t("Vaciar papelera", "Empty trash"), pal))
                    .clicked()
            {
                self.confirm_empty_trash = true;
            }
        });

        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .id_salt("trash_scroll")
            .show(ui, |ui| {
                if self.trash_items.is_empty() {
                    draw_card_box(ui, pal, None, 18, |ui| {
                        ui.label(
                            RichText::new(tr.t("La papelera está vacía", "Trash is empty"))
                                .color(pal.text_muted),
                        );
                    });
                    return;
                }
                for it in &self.trash_items {
                    let mut ch = self.trash_sel.contains(&it.id);
                    draw_card_box(ui, pal, None, 10, |ui| {
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut ch, "").changed() {
                                if ch {
                                    self.trash_sel.insert(it.id.clone());
                                } else {
                                    self.trash_sel.remove(&it.id);
                                }
                            }
                            draw_casilla(ui, 36.0, pal.text_muted, CasillaIcon::Trash);
                            ui.add_space(6.0);
                            let tw = ui.available_width().max(80.0);
                            ui.vertical(|ui| {
                                ui.set_width(tw);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&it.name)
                                            .font(heading_font(13.5))
                                            .strong()
                                            .color(pal.text),
                                    )
                                    .truncate(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "{} · Eliminado el {}",
                                            format_bytes(it.size),
                                            format_date_ms(it.deleted_ms)
                                        ))
                                        .size(11.5)
                                        .color(pal.text_muted),
                                    )
                                    .truncate(),
                                );
                            });
                        });
                    });
                    ui.add_space(6.0);
                }
            });

        if self.confirm_empty_trash {
            egui::Window::new(tr.t("Vaciar papelera", "Empty trash"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(tr.t(
                        "Se eliminará todo para siempre. No se puede deshacer.",
                        "All items will be deleted permanently.",
                    ));
                    ui.horizontal(|ui| {
                        if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                            self.confirm_empty_trash = false;
                        }
                        if ui
                            .add(pill_btn(
                                RichText::new(tr.delete()).strong().color(pal.on_primary),
                                pal.danger,
                            ))
                            .clicked()
                        {
                            let n = trash.empty(rutas);
                            self.confirm_empty_trash = false;
                            self.reload_trash(trash, rutas);
                            nav.push(UiNav::RefreshStorage);
                            nav.push(UiNav::Toast(format!("{n} eliminado(s)")));
                        }
                    });
                });
        }
    }

    pub fn show_recover(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        cache: &mut AsyncImageCache,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll_all(nav);
        header_back(ui, pal, tr, tr.recover(), nav);

        ui.label(
            RichText::new(tr.t(
                "Busca elementos borrados en papeleras ocultas (.trashed, .thumbnails, .hndgp).",
                "Scans hidden system trash bins & thumbnails for deleted files.",
            ))
            .size(12.5)
            .color(pal.text_muted),
        );
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            for (lbl, k) in [
                (tr.all(), None),
                (tr.kind_name(FileKind::Image), Some(FileKind::Image)),
                (tr.kind_name(FileKind::Video), Some(FileKind::Video)),
                (tr.kind_name(FileKind::Doc), Some(FileKind::Doc)),
            ] {
                if ui
                    .add(if self.rec_filter == k {
                        pill_btn(RichText::new(lbl).strong().color(pal.on_primary), pal.primary)
                    } else {
                        outline_pill_btn(lbl, pal)
                    })
                    .clicked()
                {
                    self.rec_filter = k;
                    self.trigger_recover(ui.ctx(), rutas.clone());
                }
            }
            if !self.rec_sel.is_empty()
                && ui
                    .add(pill_btn(
                        RichText::new(format!(
                            "{} ({})",
                            tr.t("Restaurar", "Restore"),
                            self.rec_sel.len()
                        ))
                        .strong()
                        .color(pal.on_primary),
                        pal.secondary,
                    ))
                    .clicked()
            {
                let mut ok = 0;
                let out_dir = rutas.primary().join("Recuperados");
                let _ = fs::create_dir_all(&out_dir);
                for it in &self.rec_items {
                    if self.rec_sel.contains(&it.path) {
                        let dest = unique_dest(&out_dir, &it.name);
                        if move_robust(&it.path, &dest).is_ok() {
                            ok += 1;
                        }
                    }
                }
                self.rec_sel.clear();
                self.trigger_recover(ui.ctx(), rutas.clone());
                nav.push(UiNav::Toast(format!("{ok} restaurado(s) en Recuperados/")));
            }
        });

        if self.rec_busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(tr.analyzing()).color(pal.primary));
                if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                    self.rec_cancel.store(true, Ordering::Relaxed);
                    self.rec_busy = false;
                }
            });
            ui.ctx().request_repaint();
            return;
        }

        if self.rec_scanned && self.rec_items.is_empty() {
            draw_card_box(ui, pal, None, 16, |ui| {
                ui.label(
                    RichText::new(tr.t(
                        "No se encontraron archivos recuperables en papeleras del sistema.",
                        "No recoverable deleted files found.",
                    ))
                    .color(pal.text_muted),
                );
            });
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("recover_scroll")
            .show(ui, |ui| {
                for it in self.rec_items.iter().take(120) {
                    let mut ch = self.rec_sel.contains(&it.path);
                    let mut open_prev = false;
                    let resp = draw_card_box(ui, pal, None, 10, |ui| {
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut ch, "").changed() {
                                if ch {
                                    self.rec_sel.insert(it.path.clone());
                                } else {
                                    self.rec_sel.remove(&it.path);
                                }
                            }
                            if draw_item_thumb(ui, cache, pal, it, 40.0).clicked() {
                                open_prev = true;
                            }
                            ui.add_space(6.0);
                            let tw = ui.available_width().max(80.0);
                            ui.vertical(|ui| {
                                ui.set_width(tw);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&it.name)
                                            .font(heading_font(13.5))
                                            .strong()
                                            .color(pal.text),
                                    )
                                    .truncate(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "{} · {}",
                                            format_bytes(it.size),
                                            format_date_ms(it.modified_ms)
                                        ))
                                        .size(11.5)
                                        .color(pal.text_muted),
                                    )
                                    .truncate(),
                                );
                            });
                        });
                    });
                    if open_prev || resp.interact(egui::Sense::click()).clicked() {
                        self.preview_target = Some((it.clone(), PreviewTarget::Recover));
                    }
                    ui.add_space(6.0);
                }
            });

        self.show_active_preview(ui.ctx(), cache, pal, tr);
    }

    pub fn show_shredder(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        cache: &mut AsyncImageCache,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll_all(nav);
        header_back(ui, pal, tr, tr.shred(), nav);

        egui::ScrollArea::vertical()
            .id_salt("shred_scroll")
            .show(ui, |ui| {
                draw_tarjeta_hero(ui, pal, 16, |ui| {
                    ui.label(
                        RichText::new(tr.t("Borrado a bajo nivel", "Low-level erase"))
                            .font(heading_font(17.0))
                            .strong()
                            .color(pal.text),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(tr.t(
                                "Sobrescribe cada archivo con datos aleatorios y ceros antes de eliminarlo. Acción irreversible.",
                                "Overwrites files with random bytes and zeros before unlinking. Irreversible.",
                            ))
                            .size(12.5)
                            .color(pal.text_muted),
                        )
                        .wrap(),
                    );
                });
                ui.add_space(10.0);

                draw_card_box(ui, pal, None, 14, |ui| {
                    ui.label(
                        RichText::new(tr.t(
                            "Selecciona archivos para destruir",
                            "Select files to shred",
                        ))
                        .font(heading_font(14.5))
                        .strong()
                        .color(pal.text),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(pill_btn(
                                RichText::new(tr.t("Elegir de DiskPulse", "Browse phone files"))
                                    .strong()
                                    .color(pal.on_primary),
                                pal.primary,
                            ))
                            .clicked()
                        {
                            self.shred_picker_sel.clear();
                            let start = android_bridge::downloads_dir();
                            let dir = if start.is_dir() {
                                start
                            } else {
                                rutas.primary().to_path_buf()
                            };
                            self.reload_shred_picker(dir);
                            self.shred_picker_open = true;
                        }
                        #[cfg(target_os = "android")]
                        if ui
                            .add(outline_pill_btn(
                                tr.t("Selector del sistema", "System picker"),
                                pal,
                            ))
                            .clicked()
                        {
                            android_bridge::launch_pick_files_for_shred();
                        }
                        #[cfg(not(target_os = "android"))]
                        if ui
                            .add(outline_pill_btn(
                                tr.t("Selector del sistema", "System picker"),
                                pal,
                            ))
                            .clicked()
                            && let Some(files) = rfd::FileDialog::new().pick_files()
                        {
                            self.add_shred_paths(files, rutas);
                        }
                        if ui
                            .add(outline_pill_btn(
                                tr.t("Ruta manual", "Manual path"),
                                pal,
                            ))
                            .clicked()
                        {
                            self.shred_manual_open = !self.shred_manual_open;
                        }
                    });

                    if self.shred_manual_open {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let w = (ui.available_width() - 56.0).max(120.0);
                            ui.add(egui::TextEdit::singleline(&mut self.shred_input).desired_width(w));
                            if ui
                                .add(pill_btn(
                                    RichText::new("+").strong().color(pal.on_primary),
                                    pal.primary,
                                ))
                                .clicked()
                                && !self.shred_input.trim().is_empty()
                            {
                                let p = PathBuf::from(self.shred_input.trim());
                                if self.add_shred_paths(vec![p], rutas) > 0 {
                                    self.shred_input.clear();
                                } else {
                                    nav.push(UiNav::Toast(
                                        tr.t("Archivo no válido o protegido", "Invalid or protected file")
                                            .to_string(),
                                    ));
                                }
                            }
                        });
                    }
                });

                if !self.shred_list.is_empty() {
                    ui.add_space(8.0);
                    let mut remove_idx: Option<usize> = None;
                    draw_card_box(ui, pal, None, 12, |ui| {
                        ui.label(
                            RichText::new(format!("{} en cola:", self.shred_list.len()))
                                .font(heading_font(13.5))
                                .strong()
                                .color(pal.text),
                        );
                        ui.add_space(4.0);
                        for (idx, p) in self.shred_list.iter().enumerate() {
                            let sz = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                            let name = p
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| p.display().to_string());
                            ui.horizontal(|ui| {
                                if ui.add(outline_pill_btn("X", pal)).clicked() {
                                    remove_idx = Some(idx);
                                }
                                let tw = ui.available_width().max(80.0);
                                ui.vertical(|ui| {
                                    ui.set_width(tw);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("{name} ({})", format_bytes(sz)))
                                                .size(12.5)
                                                .color(pal.text),
                                        )
                                        .truncate(),
                                    );
                                });
                            });
                        }
                    });
                    if let Some(i) = remove_idx {
                        self.shred_list.remove(i);
                    }
                }

                ui.add_space(8.0);
                if self.shred_working {
                    let bytes = self.shred_written.load(Ordering::Relaxed);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(format!("Sobrescribiendo: {}", format_bytes(bytes)))
                                .color(pal.warning),
                        );
                        if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked()
                            && let Some(c) = &self.shred_cancel
                        {
                            c.store(true, Ordering::Relaxed);
                        }
                    });
                    ui.ctx().request_repaint();
                } else {
                    if !self.shred_list.is_empty()
                        && ui
                            .add_sized(
                                [ui.available_width(), 44.0],
                                pill_btn(
                                    RichText::new(tr.t("Destruir seleccionados", "Shred selected"))
                                        .strong()
                                        .color(pal.on_primary),
                                    pal.danger,
                                ),
                            )
                            .clicked()
                    {
                        let list = self.shred_list.clone();
                        let cancel = Arc::new(AtomicBool::new(false));
                        let written = Arc::new(AtomicU64::new(0));
                        self.shred_cancel = Some(cancel.clone());
                        self.shred_written = written.clone();
                        self.shred_working = true;
                        let (tx, rx) = mpsc::channel();
                        self.shred_rx = Some(rx);
                        let ctx_c = ui.ctx().clone();
                        std::thread::spawn(move || {
                            let mut ok = 0;
                            for p in list {
                                if shred_file(&p, &cancel, &written).is_ok() {
                                    ok += 1;
                                }
                            }
                            let _ = tx.send(format!("Destruidos de forma segura: {ok}"));
                            ctx_c.request_repaint();
                        });
                    }

                    let stats = android_bridge::internal_storage_stats();
                    let free_target = overwritable_free_bytes(stats.free, stats.total);
                    ui.add_space(10.0);
                    draw_card_box(ui, pal, None, 14, |ui| {
                        ui.label(
                            RichText::new(tr.t("Sobrescribir espacio libre", "Overwrite free space"))
                                .font(heading_font(14.5))
                                .strong()
                                .color(pal.text),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "Se escribirán hasta {} de datos aleatorios temporales y se liberarán al terminar.",
                                    format_bytes(free_target)
                                ))
                                .size(12.0)
                                .color(pal.text_muted),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        if free_target > 0
                            && ui
                                .add(outline_pill_btn(
                                    tr.t("Sobrescribir espacio libre", "Overwrite free space"),
                                    pal,
                                ))
                                .clicked()
                        {
                            let work = android_bridge::files_dir();
                            let cancel = Arc::new(AtomicBool::new(false));
                            let written = Arc::new(AtomicU64::new(0));
                            self.shred_cancel = Some(cancel.clone());
                            self.shred_written = written.clone();
                            self.shred_working = true;
                            let (tx, rx) = mpsc::channel();
                            self.shred_rx = Some(rx);
                            let ctx_c = ui.ctx().clone();
                            std::thread::spawn(move || {
                                let done =
                                    overwrite_free_space(&work, free_target, cancel, written);
                                let _ = tx.send(format!(
                                    "Se sobrescribieron {} de espacio libre",
                                    format_bytes(done)
                                ));
                                ctx_c.request_repaint();
                            });
                        }
                    });
                }
                ui.add_space(16.0);
            });

        if self.shred_picker_open {
            self.show_shred_picker_modal(ui.ctx(), pal, tr, rutas, cache);
        }
    }

    fn show_shred_picker_modal(
        &mut self,
        ctx: &egui::Context,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        cache: &mut AsyncImageCache,
    ) {
        let screen_w = ctx.input(|i| i.content_rect().width());
        let screen_h = ctx.input(|i| i.content_rect().height());
        let modal_w = (screen_w - 28.0).clamp(260.0, 460.0);
        let modal_h = (screen_h - 80.0).clamp(320.0, 560.0);

        let mut next_dir: Option<PathBuf> = None;
        let mut confirm = false;
        let mut close = false;

        egui::Window::new(tr.t("Elegir archivos", "Select files"))
            .collapsible(false)
            .resizable(false)
            .fixed_size([modal_w, modal_h])
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if !rutas.roots.contains(&self.shred_picker_dir)
                        && let Some(par) = self.shred_picker_dir.parent().map(Path::to_path_buf)
                        && ui.add(outline_pill_btn(format!("← {}", tr.back()), pal)).clicked()
                    {
                        next_dir = Some(par);
                    }
                    let dl = android_bridge::downloads_dir();
                    let root = rutas.primary().to_path_buf();
                    for (lbl, dir) in [
                        (tr.cat_name(crate::models::Category::Downloads), dl),
                        (tr.cat_name(crate::models::Category::Images), root.join("Pictures")),
                        ("DCIM", root.join("DCIM")),
                        (tr.cat_name(crate::models::Category::Docs), root.join("Documents")),
                        (tr.t("Teléfono", "Phone"), root),
                    ] {
                        if dir.is_dir() && ui.add(outline_pill_btn(lbl, pal)).clicked() {
                            next_dir = Some(dir);
                        }
                    }
                });
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(self.shred_picker_dir.display().to_string())
                            .size(11.0)
                            .color(pal.text_muted),
                    )
                    .truncate(),
                );
                ui.add_space(6.0);

                egui::ScrollArea::vertical()
                    .id_salt("shred_picker_scroll")
                    .max_height(modal_h - 130.0)
                    .show(ui, |ui| {
                        for item in &self.shred_picker_entries {
                            ui.horizontal(|ui| {
                                if !item.is_dir {
                                    let mut ch = self.shred_picker_sel.contains(&item.path);
                                    if ui.checkbox(&mut ch, "").changed() {
                                        if ch {
                                            self.shred_picker_sel.insert(item.path.clone());
                                        } else {
                                            self.shred_picker_sel.remove(&item.path);
                                        }
                                    }
                                }
                                if item.is_dir {
                                    draw_casilla(ui, 34.0, pal.primary, kind_casilla_icon(item.kind));
                                } else {
                                    let _ = draw_item_thumb(ui, cache, pal, item, 34.0);
                                }
                                let tw = ui.available_width().max(80.0);
                                ui.vertical(|ui| {
                                    ui.set_width(tw);
                                    let resp = ui.add(
                                        egui::Label::new(
                                            RichText::new(&item.name)
                                                .size(13.0)
                                                .strong()
                                                .color(pal.text),
                                        )
                                        .truncate()
                                        .sense(egui::Sense::click()),
                                    );
                                    if resp.clicked() {
                                        if item.is_dir {
                                            next_dir = Some(item.path.clone());
                                        } else if !self.shred_picker_sel.remove(&item.path) {
                                            self.shred_picker_sel.insert(item.path.clone());
                                        }
                                    }
                                    if !item.is_dir {
                                        ui.label(
                                            RichText::new(format_bytes(item.size))
                                                .size(11.0)
                                                .color(pal.text_muted),
                                        );
                                    }
                                });
                            });
                            ui.add_space(4.0);
                        }
                    });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add(outline_pill_btn(tr.cancel(), pal)).clicked() {
                        close = true;
                    }
                    if !self.shred_picker_sel.is_empty()
                        && ui
                            .add(pill_btn(
                                RichText::new(format!(
                                    "{} ({})",
                                    tr.t("Agregar", "Add"),
                                    self.shred_picker_sel.len()
                                ))
                                .strong()
                                .color(pal.on_primary),
                                pal.primary,
                            ))
                            .clicked()
                    {
                        confirm = true;
                    }
                });
            });

        if let Some(d) = next_dir {
            self.reload_shred_picker(d);
        }
        if confirm {
            let picks: Vec<PathBuf> = self.shred_picker_sel.drain().collect();
            self.add_shred_paths(picks, rutas);
            self.shred_picker_open = false;
        } else if close {
            self.shred_picker_open = false;
        }
    }
}

fn header_back(
    ui: &mut egui::Ui,
    pal: &Palette,
    tr: &Tr,
    title: &str,
    nav: &mut Vec<UiNav>,
) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .add(outline_pill_btn(format!("← {}", tr.back()), pal))
            .clicked()
        {
            nav.push(UiNav::Back);
        }
        ui.add(
            egui::Label::new(
                RichText::new(title)
                    .font(heading_font(20.0))
                    .strong()
                    .color(pal.text),
            )
            .wrap(),
        );
    });
    ui.add_space(8.0);
}
