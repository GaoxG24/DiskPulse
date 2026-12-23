use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};

use egui::{ColorImage, RichText, TextureHandle, TextureOptions};

use crate::core::rutas::{Rutas, move_robust, unique_dest};
use crate::core::scanner::{
    find_duplicates, scan_large_files, scan_recoverable, scan_similar_photos, scan_whatsapp,
};
use crate::core::shredder::{overwrite_free_space, overwritable_free_bytes, shred_file};
use crate::core::trash::TrashStore;
use crate::core::{format_bytes, format_date_ms};
use crate::i18n::Tr;
use crate::models::{
    Arch, DuplicateGroup, FileKind, InstalledAppInfo, SimilarGroup, TrashItem, WaGroup,
};
use crate::platform::android_bridge;
use crate::theme::{
    CasillaIcon, Palette, draw_badge, draw_card_box, draw_casilla, draw_tarjeta_hero, heading_font,
    outline_pill_btn, pill_btn,
};
use crate::ui::{UiNav, kind_casilla_icon};

pub struct ToolsState {
    // Archivos grandes
    pub large_filter: Option<FileKind>,
    pub large_min_mb: u64,
    pub large_items: Vec<Arch>,
    pub large_sel: HashSet<PathBuf>,
    large_rx: Option<Receiver<Vec<Arch>>>,
    large_busy: bool,

    // Duplicados
    pub dup_groups: Vec<DuplicateGroup>,
    pub dup_sel: HashSet<PathBuf>,
    dup_rx: Option<Receiver<Vec<DuplicateGroup>>>,
    dup_busy: bool,

    // Fotos parecidas + miniaturas
    pub sim_groups: Vec<SimilarGroup>,
    pub sim_sel: HashSet<PathBuf>,
    sim_rx: Option<Receiver<Vec<SimilarGroup>>>,
    sim_busy: bool,
    thumbs: HashMap<PathBuf, Option<TextureHandle>>,

    // WhatsApp
    pub wa_groups: Vec<WaGroup>,
    pub wa_sel: HashSet<PathBuf>,
    pub wa_expanded: usize,
    wa_rx: Option<Receiver<Vec<WaGroup>>>,
    wa_busy: bool,

    // Apps instaladas
    pub apps: Vec<InstalledAppInfo>,
    pub apps_err: Option<String>,
    pub apps_days_filter: i64,
    pub apps_show_system: bool,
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
    rec_rx: Option<Receiver<Vec<Arch>>>,
    rec_busy: bool,

    // Borrado seguro
    pub shred_list: Vec<PathBuf>,
    pub shred_input: String,
    pub shred_working: bool,
    shred_written: Arc<AtomicU64>,
    shred_cancel: Option<Arc<AtomicBool>>,
    shred_rx: Option<Receiver<String>>,
}

impl Default for ToolsState {
    fn default() -> Self {
        Self {
            large_filter: None,
            large_min_mb: 1,
            large_items: Vec::new(),
            large_sel: HashSet::new(),
            large_rx: None,
            large_busy: false,
            dup_groups: Vec::new(),
            dup_sel: HashSet::new(),
            dup_rx: None,
            dup_busy: false,
            sim_groups: Vec::new(),
            sim_sel: HashSet::new(),
            sim_rx: None,
            sim_busy: false,
            thumbs: HashMap::new(),
            wa_groups: Vec::new(),
            wa_sel: HashSet::new(),
            wa_expanded: 0,
            wa_rx: None,
            wa_busy: false,
            apps: Vec::new(),
            apps_err: None,
            apps_days_filter: 0,
            apps_show_system: false,
            apps_rx: None,
            apps_busy: false,
            trash_items: Vec::new(),
            trash_sel: HashSet::new(),
            confirm_empty_trash: false,
            rec_filter: None,
            rec_items: Vec::new(),
            rec_sel: HashSet::new(),
            rec_rx: None,
            rec_busy: false,
            shred_list: Vec::new(),
            shred_input: String::new(),
            shred_working: false,
            shred_written: Arc::new(AtomicU64::new(0)),
            shred_cancel: None,
            shred_rx: None,
        }
    }
}

impl ToolsState {
    pub fn trigger_large(&mut self, ctx: &egui::Context, rutas: Rutas) {
        self.large_busy = true;
        self.large_sel.clear();
        let kind = self.large_filter;
        let min_b = self.large_min_mb * 1024 * 1024;
        let (tx, rx) = mpsc::channel();
        self.large_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(scan_large_files(&rutas, kind, min_b));
            ctx_c.request_repaint();
        });
    }

    pub fn trigger_duplicates(&mut self, ctx: &egui::Context, rutas: Rutas) {
        self.dup_busy = true;
        self.dup_sel.clear();
        let (tx, rx) = mpsc::channel();
        self.dup_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let files = scan_large_files(&rutas, None, 1024);
            let cancel = AtomicBool::new(false);
            let _ = tx.send(find_duplicates(&files, 1024, &cancel));
            ctx_c.request_repaint();
        });
    }

    pub fn trigger_similar(&mut self, ctx: &egui::Context, rutas: Rutas) {
        self.sim_busy = true;
        self.sim_sel.clear();
        let (tx, rx) = mpsc::channel();
        self.sim_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let cancel = AtomicBool::new(false);
            let _ = tx.send(scan_similar_photos(&rutas, &cancel));
            ctx_c.request_repaint();
        });
    }

    pub fn trigger_whatsapp(&mut self, ctx: &egui::Context, rutas: Rutas) {
        self.wa_busy = true;
        self.wa_sel.clear();
        let (tx, rx) = mpsc::channel();
        self.wa_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(scan_whatsapp(&rutas));
            ctx_c.request_repaint();
        });
    }

    pub fn trigger_apps(&mut self, ctx: &egui::Context) {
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

    pub fn trigger_recover(&mut self, ctx: &egui::Context, rutas: Rutas) {
        self.rec_busy = true;
        self.rec_sel.clear();
        let filter = self.rec_filter;
        let (tx, rx) = mpsc::channel();
        self.rec_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(scan_recoverable(&rutas, filter));
            ctx_c.request_repaint();
        });
    }

    fn poll_all(&mut self, nav: &mut Vec<UiNav>) {
        if let Some(rx) = &self.large_rx
            && let Ok(v) = rx.try_recv()
        {
            self.large_items = v;
            self.large_busy = false;
            self.large_rx = None;
        }
        if let Some(rx) = &self.dup_rx
            && let Ok(v) = rx.try_recv()
        {
            self.dup_groups = v;
            self.dup_busy = false;
            self.dup_rx = None;
        }
        if let Some(rx) = &self.sim_rx
            && let Ok(v) = rx.try_recv()
        {
            self.sim_groups = v;
            self.sim_busy = false;
            self.sim_rx = None;
        }
        if let Some(rx) = &self.wa_rx
            && let Ok(v) = rx.try_recv()
        {
            self.wa_groups = v;
            self.wa_busy = false;
            self.wa_rx = None;
        }
        if let Some(rx) = &self.apps_rx
            && let Ok(res) = rx.try_recv()
        {
            self.apps_busy = false;
            self.apps_rx = None;
            match res {
                Ok(list) => self.apps = list,
                Err(e) => self.apps_err = Some(e),
            }
        }
        if let Some(rx) = &self.rec_rx
            && let Ok(v) = rx.try_recv()
        {
            self.rec_items = v;
            self.rec_busy = false;
            self.rec_rx = None;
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

    pub fn show_large(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        trash: &TrashStore,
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
                    self.trigger_large(ui.ctx(), rutas.clone());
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
                    self.trigger_large(ui.ctx(), rutas.clone());
                }
            }
        });

        if !self.large_sel.is_empty()
            && ui
                .add(pill_btn(
                    RichText::new(format!("{} ({})", tr.delete(), self.large_sel.len()))
                        .strong()
                        .color(pal.on_primary),
                    pal.danger,
                ))
                .clicked()
        {
            let mut n = 0usize;
            for p in &self.large_sel {
                if trash.send_to_trash(p, rutas).is_ok() {
                    n += 1;
                }
            }
            self.large_sel.clear();
            self.trigger_large(ui.ctx(), rutas.clone());
            nav.push(UiNav::RefreshStorage);
            nav.push(UiNav::Toast(format!("{n} enviados a papelera")));
        }

        if self.large_busy {
            ui.spinner();
            return;
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
            for item in self.large_items.iter().take(120) {
                let mut ch = self.large_sel.contains(&item.path);
                let resp = draw_card_box(ui, pal, None, 10, |ui| {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut ch, "").changed() {
                            if ch {
                                self.large_sel.insert(item.path.clone());
                            } else {
                                self.large_sel.remove(&item.path);
                            }
                        }
                        draw_casilla(
                            ui,
                            38.0,
                            pal.kind_color(item.kind),
                            kind_casilla_icon(item.kind),
                        );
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
                if resp.interact(egui::Sense::click()).clicked() {
                    let _ = android_bridge::open_file(&item.path);
                }
                ui.add_space(6.0);
            }
        });
    }

    pub fn show_duplicates(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        trash: &TrashStore,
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
                    "Tamaño exacto -> Huella parcial -> SHA-256 completo.",
                    "Exact size -> Partial hash -> Full SHA-256.",
                ))
                .size(12.5)
                .color(pal.text_muted),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if self.dup_busy {
                    ui.spinner();
                    ui.label(RichText::new(tr.analyzing()).color(pal.primary));
                } else {
                    if ui
                        .add(pill_btn(
                            RichText::new(tr.analyze()).strong().color(pal.on_primary),
                            pal.primary,
                        ))
                        .clicked()
                    {
                        self.trigger_duplicates(ui.ctx(), rutas.clone());
                    }
                    if !self.dup_groups.is_empty()
                        && ui
                            .add(outline_pill_btn(tr.t("Marcar sobrantes", "Auto-mark copies"), pal))
                            .clicked()
                    {
                        self.dup_sel.clear();
                        for g in &self.dup_groups {
                            for f in g.files.iter().skip(1) {
                                self.dup_sel.insert(f.path.clone());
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
                        let mut ok = 0;
                        for p in &self.dup_sel {
                            if trash.send_to_trash(p, rutas).is_ok() {
                                ok += 1;
                            }
                        }
                        self.dup_sel.clear();
                        self.trigger_duplicates(ui.ctx(), rutas.clone());
                        nav.push(UiNav::RefreshStorage);
                        nav.push(UiNav::Toast(format!("{ok} duplicado(s) a papelera")));
                    }
                }
            });
        });
        ui.add_space(10.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            for (gi, g) in self.dup_groups.iter().take(60).enumerate() {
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
                            if fi == 0 {
                                draw_badge(
                                    ui,
                                    "Original",
                                    pal.secondary_container,
                                    pal.on_secondary_container,
                                );
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(f.path.to_string_lossy().as_ref())
                                        .size(12.0)
                                        .color(pal.text_muted),
                                )
                                .truncate(),
                            );
                        });
                    }
                });
                ui.add_space(8.0);
            }
        });
    }

    pub fn show_similar(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        trash: &TrashStore,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll_all(nav);
        header_back(ui, pal, tr, tr.similar_photos(), nav);

        ui.horizontal_wrapped(|ui| {
            if self.sim_busy {
                ui.spinner();
                ui.label(RichText::new(tr.analyzing()).color(pal.primary));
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
                    let mut ok = 0;
                    for p in &self.sim_sel {
                        if trash.send_to_trash(p, rutas).is_ok() {
                            ok += 1;
                        }
                    }
                    self.sim_sel.clear();
                    self.trigger_similar(ui.ctx(), rutas.clone());
                    nav.push(UiNav::RefreshStorage);
                    nav.push(UiNav::Toast(format!("{ok} fotos a papelera")));
                }
            }
        });
        ui.add_space(8.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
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
                                let tex = self.get_or_load_thumb(ui.ctx(), &p.path);
                                if let Some(t) = tex {
                                    ui.image((t.id(), egui::vec2(88.0, 88.0)));
                                } else {
                                    draw_casilla(ui, 88.0, pal.cat_color(crate::models::Category::Images), CasillaIcon::Image);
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
        });
    }

    fn get_or_load_thumb(&mut self, ctx: &egui::Context, path: &Path) -> Option<TextureHandle> {
        if let Some(cached) = self.thumbs.get(path) {
            return cached.clone();
        }
        let tex = image::open(path).ok().map(|img| {
            let thumb = img.thumbnail(140, 140).to_rgba8();
            let size = [thumb.width() as usize, thumb.height() as usize];
            let ci = ColorImage::from_rgba_unmultiplied(size, thumb.as_raw());
            ctx.load_texture(
                path.to_string_lossy().to_string(),
                ci,
                TextureOptions::LINEAR,
            )
        });
        self.thumbs.insert(path.to_path_buf(), tex.clone());
        tex
    }

    pub fn show_whatsapp(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        trash: &TrashStore,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll_all(nav);
        header_back(ui, pal, tr, tr.whatsapp_clean(), nav);
        ui.label(
            RichText::new(tr.t(
                "Los chats y sus copias de seguridad no se tocan. Lo que elimines va a la papelera.",
                "Chats & backups are untouched. Deleted items go to Trash.",
            ))
            .size(12.5)
            .color(pal.text_muted),
        );
        ui.add_space(6.0);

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
            let mut ok = 0;
            for p in &self.wa_sel {
                if trash.send_to_trash(p, rutas).is_ok() {
                    ok += 1;
                }
            }
            self.wa_sel.clear();
            self.trigger_whatsapp(ui.ctx(), rutas.clone());
            nav.push(UiNav::RefreshStorage);
            nav.push(UiNav::Toast(format!("{ok} elemento(s) de WhatsApp a papelera")));
        }

        if self.wa_busy {
            ui.spinner();
            return;
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.wa_groups.is_empty() {
                draw_card_box(ui, pal, None, 18, |ui| {
                    ui.label(
                        RichText::new(tr.t(
                            "No hay archivos de WhatsApp detectados.",
                            "No WhatsApp media found.",
                        ))
                        .color(pal.text_muted),
                    );
                });
                return;
            }
            for (gi, g) in self.wa_groups.iter().enumerate() {
                draw_card_box(ui, pal, None, 12, |ui| {
                    ui.horizontal(|ui| {
                        draw_casilla(ui, 38.0, pal.secondary, CasillaIcon::Whatsapp);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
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
                                self.wa_expanded = if self.wa_expanded == gi { usize::MAX } else { gi };
                            }
                        });
                    });
                    if self.wa_expanded == gi {
                        ui.add_space(6.0);
                        for f in g.files.iter().take(40) {
                            let mut ch = self.wa_sel.contains(&f.path);
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut ch, "").changed() {
                                    if ch {
                                        self.wa_sel.insert(f.path.clone());
                                    } else {
                                        self.wa_sel.remove(&f.path);
                                    }
                                }
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "{} ({})",
                                            f.name,
                                            format_bytes(f.size)
                                        ))
                                        .size(12.0)
                                        .color(pal.text),
                                    )
                                    .truncate(),
                                );
                            });
                        }
                    }
                });
                ui.add_space(8.0);
            }
        });
    }

    pub fn show_apps(&mut self, ui: &mut egui::Ui, pal: &Palette, tr: &Tr, nav: &mut Vec<UiNav>) {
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
                ui.label(
                    RichText::new(tr.t(
                        "Android pide este permiso para ver cuánto ocupa cada app.",
                        "Android requires Usage Access to query per-app storage.",
                    ))
                    .size(12.5)
                    .color(pal.text_muted),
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
            ui.checkbox(
                &mut self.apps_show_system,
                tr.t("Mostrar sistema", "Show system"),
            );
        });

        if self.apps_busy {
            ui.spinner();
            return;
        }

        let now = crate::core::now_ms();
        let day_ms = 24 * 60 * 60 * 1000;
        let filtered: Vec<InstalledAppInfo> = self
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

        egui::ScrollArea::vertical().show(ui, |ui| {
            for a in filtered.iter().take(120) {
                draw_card_box(ui, pal, None, 12, |ui| {
                    ui.horizontal(|ui| {
                        draw_casilla(ui, 38.0, pal.cat_color(crate::models::Category::Apps), CasillaIcon::Apps);
                        ui.add_space(8.0);
                        let tw = ui.available_width().max(80.0);
                        ui.vertical(|ui| {
                            ui.set_width(tw);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&a.name)
                                        .font(heading_font(14.0))
                                        .strong()
                                        .color(pal.text),
                                )
                                .truncate(),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} · App {} · Datos {} · Caché {}",
                                        format_bytes(a.total_bytes()),
                                        format_bytes(a.app_bytes),
                                        format_bytes(a.data_bytes),
                                        format_bytes(a.cache_bytes)
                                    ))
                                    .size(11.5)
                                    .color(pal.text_muted),
                                )
                                .wrap(),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !a.is_system
                            && ui.add(outline_pill_btn(tr.delete(), pal)).clicked()
                        {
                            android_bridge::uninstall_app(&a.pkg);
                        }
                        if ui.add(outline_pill_btn("Info", pal)).clicked() {
                            android_bridge::open_app_info(&a.pkg);
                        }
                    });
                });
                ui.add_space(6.0);
            }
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
        egui::ScrollArea::vertical().show(ui, |ui| {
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
                        RichText::new(format!("{} ({})", tr.t("Restaurar", "Restore"), self.rec_sel.len()))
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
            ui.spinner();
            return;
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
            for it in self.rec_items.iter().take(100) {
                let mut ch = self.rec_sel.contains(&it.path);
                draw_card_box(ui, pal, None, 10, |ui| {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut ch, "").changed() {
                            if ch {
                                self.rec_sel.insert(it.path.clone());
                            } else {
                                self.rec_sel.remove(&it.path);
                            }
                        }
                        draw_casilla(
                            ui,
                            36.0,
                            pal.kind_color(it.kind),
                            kind_casilla_icon(it.kind),
                        );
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
                ui.add_space(6.0);
            }
        });
    }

    pub fn show_shredder(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        tr: &Tr,
        rutas: &Rutas,
        nav: &mut Vec<UiNav>,
    ) {
        self.poll_all(nav);
        header_back(ui, pal, tr, tr.shred(), nav);

        draw_tarjeta_hero(ui, pal, 16, |ui| {
            ui.label(
                RichText::new(tr.t("Borrado a bajo nivel", "Low-level erase"))
                    .font(heading_font(17.0))
                    .strong()
                    .color(pal.text),
            );
            ui.label(
                RichText::new(tr.t(
                    "Sobrescribe cada archivo con datos aleatorios y ceros antes de eliminarlo. Acción irreversible.",
                    "Overwrites files with random bytes and zeros before unlinking. Irreversible.",
                ))
                .size(12.5)
                .color(pal.text_muted),
            );
        });
        ui.add_space(10.0);

        draw_card_box(ui, pal, None, 14, |ui| {
            ui.label(
                RichText::new(tr.t("Agregar ruta de archivo a destruir", "Add file path to shred"))
                    .size(13.0)
                    .color(pal.text_muted),
            );
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 80.0).max(120.0);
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
                    if let Some(clean) = rutas.can_edit(&p)
                        && clean.is_file()
                    {
                        self.shred_list.push(clean);
                        self.shred_input.clear();
                    }
                }
            });
            #[cfg(not(target_os = "android"))]
            if ui
                .add(outline_pill_btn(tr.t("Elegir archivo...", "Pick files..."), pal))
                .clicked()
                && let Some(files) = rfd::FileDialog::new().pick_files()
            {
                self.shred_list.extend(files);
            }
        });

        for p in &self.shred_list {
            let sz = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            ui.label(
                RichText::new(format!("• {} ({})", p.display(), format_bytes(sz)))
                    .size(12.0)
                    .color(pal.text),
            );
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
                    .add(pill_btn(
                        RichText::new(tr.t("Destruir seleccionados", "Shred selected"))
                            .strong()
                            .color(pal.on_primary),
                        pal.danger,
                    ))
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
                ui.label(
                    RichText::new(format!(
                        "Se escribirán hasta {} de datos aleatorios temporales y se liberarán al terminar.",
                        format_bytes(free_target)
                    ))
                    .size(12.0)
                    .color(pal.text_muted),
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
                        let done = overwrite_free_space(&work, free_target, cancel, written);
                        let _ = tx.send(format!(
                            "Se sobrescribieron {} de espacio libre",
                            format_bytes(done)
                        ));
                        ctx_c.request_repaint();
                    });
                }
            });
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
