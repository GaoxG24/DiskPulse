use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use egui::{ColorImage, CornerRadius, Margin, RichText, Sense, Stroke, TextureHandle, TextureOptions, Vec2};

use crate::core::{format_bytes, format_date_ms};
use crate::i18n::Tr;
use crate::models::{Arch, FileKind};
use crate::platform::android_bridge;
use crate::theme::{Palette, draw_casilla, heading_font, outline_pill_btn, pill_btn};
use crate::ui::kind_casilla_icon;

#[derive(Clone)]
enum LoadKind {
    Thumb { path: PathBuf, is_video: bool, max_dim: u32 },
    AppIcon { pkg: String },
    ApkIcon { path: PathBuf },
}

struct LoadResult {
    key: String,
    rgba: Option<(u32, u32, Vec<u8>)>,
}

/// Non-blocking LIFO background loader & GPU texture cache for file thumbnails, large previews, and Android app icons.
pub struct AsyncImageCache {
    textures: HashMap<String, Option<TextureHandle>>,
    in_flight: HashSet<String>,
    queue: Arc<Mutex<VecDeque<(String, LoadKind)>>>,
    rx: Receiver<LoadResult>,
    tx: Sender<LoadResult>,
    worker_started: bool,
}

impl Default for AsyncImageCache {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            textures: HashMap::new(),
            in_flight: HashSet::new(),
            queue: Arc::new(Mutex::new(VecDeque::new())),
            rx,
            tx,
            worker_started: false,
        }
    }
}

impl AsyncImageCache {
    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(res) = self.rx.try_recv() {
            self.in_flight.remove(&res.key);
            let tex = res.rgba.map(|(w, h, pixels)| {
                let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels);
                ctx.load_texture(res.key.clone(), ci, TextureOptions::LINEAR)
            });
            if self.textures.len() > 600 {
                self.textures.clear();
            }
            self.textures.insert(res.key, tex);
        }
    }

    pub fn thumb_for(&mut self, ctx: &egui::Context, item: &Arch) -> Option<TextureHandle> {
        if item.is_dir {
            return None;
        }
        match item.kind {
            FileKind::Image | FileKind::Video => {
                let key = format!("t128:{}", item.path.display());
                self.request_or_get(
                    ctx,
                    key,
                    LoadKind::Thumb {
                        path: item.path.clone(),
                        is_video: item.kind == FileKind::Video,
                        max_dim: 128,
                    },
                )
            }
            FileKind::Apk => {
                let key = format!("apk128:{}", item.path.display());
                self.request_or_get(
                    ctx,
                    key,
                    LoadKind::ApkIcon {
                        path: item.path.clone(),
                    },
                )
            }
            _ => None,
        }
    }

    pub fn large_preview_for(&mut self, ctx: &egui::Context, item: &Arch) -> Option<TextureHandle> {
        if item.is_dir {
            return None;
        }
        match item.kind {
            FileKind::Image | FileKind::Video => {
                let key = format!("p512:{}", item.path.display());
                self.request_or_get(
                    ctx,
                    key,
                    LoadKind::Thumb {
                        path: item.path.clone(),
                        is_video: item.kind == FileKind::Video,
                        max_dim: 512,
                    },
                )
            }
            FileKind::Apk => {
                let key = format!("apk128:{}", item.path.display());
                self.request_or_get(
                    ctx,
                    key,
                    LoadKind::ApkIcon {
                        path: item.path.clone(),
                    },
                )
            }
            _ => None,
        }
    }

    pub fn app_icon_for(&mut self, ctx: &egui::Context, pkg: &str) -> Option<TextureHandle> {
        let key = format!("app:{pkg}");
        self.request_or_get(
            ctx,
            key,
            LoadKind::AppIcon {
                pkg: pkg.to_string(),
            },
        )
    }

    fn request_or_get(
        &mut self,
        ctx: &egui::Context,
        key: String,
        kind: LoadKind,
    ) -> Option<TextureHandle> {
        if let Some(cached) = self.textures.get(&key) {
            return cached.clone();
        }
        if !self.in_flight.contains(&key) {
            self.in_flight.insert(key.clone());
            self.ensure_worker(ctx);
            if let Ok(mut q) = self.queue.lock() {
                if q.len() > 80 {
                    q.pop_front();
                }
                q.push_back((key, kind));
            }
        }
        None
    }

    fn ensure_worker(&mut self, ctx: &egui::Context) {
        if self.worker_started {
            return;
        }
        self.worker_started = true;
        let q = self.queue.clone();
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            loop {
                let job = {
                    let Ok(mut guard) = q.lock() else {
                        std::thread::sleep(std::time::Duration::from_millis(25));
                        continue;
                    };
                    guard.pop_back()
                };
                let Some((key, kind)) = job else {
                    std::thread::sleep(std::time::Duration::from_millis(35));
                    continue;
                };
                let rgba = match kind {
                    LoadKind::Thumb {
                        path,
                        is_video,
                        max_dim,
                    } => decode_media_thumb(&path, is_video, max_dim),
                    LoadKind::AppIcon { pkg } => android_bridge::load_app_icon_rgba(&pkg),
                    LoadKind::ApkIcon { path } => android_bridge::load_apk_icon_rgba(&path),
                };
                if tx.send(LoadResult { key, rgba }).is_err() {
                    break;
                }
                ctx_c.request_repaint();
            }
        });
    }
}

fn decode_media_thumb(path: &Path, is_video: bool, max_dim: u32) -> Option<(u32, u32, Vec<u8>)> {
    if !is_video
        && let Ok(img) = image::open(path)
    {
        let thumb = img.thumbnail(max_dim, max_dim).to_rgba8();
        return Some((thumb.width(), thumb.height(), thumb.into_raw()));
    }
    android_bridge::load_media_thumb_rgba(path, is_video, max_dim)
}

/// Draws a rounded clickable thumbnail (`size x size`) for photos/videos or colored category badge fallback.
pub fn draw_item_thumb(
    ui: &mut egui::Ui,
    cache: &mut AsyncImageCache,
    pal: &Palette,
    item: &Arch,
    size: f32,
) -> egui::Response {
    if let Some(tex) = cache.thumb_for(ui.ctx(), item) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(10), pal.surface_high);
        p.image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        if item.kind == FileKind::Video {
            p.circle_filled(rect.center(), (size * 0.22).max(8.0), egui::Color32::from_black_alpha(150));
            let c = rect.center();
            let r = (size * 0.12).max(4.5);
            p.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(c.x - r * 0.55, c.y - r),
                    egui::pos2(c.x - r * 0.55, c.y + r),
                    egui::pos2(c.x + r * 0.95, c.y),
                ],
                egui::Color32::WHITE,
                Stroke::NONE,
            ));
        }
        return resp;
    }

    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let col = pal.kind_color(item.kind);
    let bg = crate::theme::lerp_color(pal.surface_high, col, 0.18);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(10), bg);
    crate::theme::draw_vector_icon(
        ui.painter(),
        rect.center(),
        (size * 0.52).max(16.0),
        col,
        kind_casilla_icon(item.kind),
    );
    resp
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewAction {
    None,
    ToggleSelect,
    Close,
}

/// Interactive preview modal showing large photo/video frame, metadata, Open, and Select toggle before deletion.
pub fn show_preview_modal(
    ctx: &egui::Context,
    cache: &mut AsyncImageCache,
    pal: &Palette,
    tr: &Tr,
    item: &Arch,
    is_selected: Option<bool>,
) -> PreviewAction {
    let mut action = PreviewAction::None;
    let screen_w = ctx.input(|i| i.content_rect().width());
    let modal_w = (screen_w - 32.0).clamp(260.0, 420.0);

    egui::Window::new(tr.t("Vista previa", "Preview"))
        .collapsible(false)
        .resizable(false)
        .max_width(modal_w)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::new()
                .fill(pal.surface)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(18))
                .inner_margin(Margin::same(14)),
        )
        .show(ctx, |ui| {
            ui.set_width(modal_w - 28.0);
            if let Some(tex) = cache.large_preview_for(ctx, item) {
                let sz = tex.resolution_vec2();
                let max_side = (modal_w - 32.0).min(if item.kind == FileKind::Apk { 128.0 } else { 240.0 });
                let max_scale = if item.kind == FileKind::Apk { 1.35 } else { 2.0 };
                let scale = (max_side / sz.x.max(1.0))
                    .min(220.0 / sz.y.max(1.0))
                    .min(max_scale);
                let disp = Vec2::new(sz.x * scale, sz.y * scale);
                ui.vertical_centered(|ui| {
                    ui.image((tex.id(), disp));
                });
            } else {
                ui.vertical_centered(|ui| {
                    draw_casilla(
                        ui,
                        72.0,
                        pal.kind_color(item.kind),
                        kind_casilla_icon(item.kind),
                    );
                });
            }
            ui.add_space(10.0);
            ui.add(
                egui::Label::new(
                    RichText::new(&item.name)
                        .font(heading_font(15.5))
                        .strong()
                        .color(pal.text),
                )
                .wrap(),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "{} · {} · {}",
                        tr.kind_name(item.kind),
                        format_bytes(item.size),
                        format_date_ms(item.modified_ms)
                    ))
                    .size(12.5)
                    .color(pal.text_muted),
                )
                .wrap(),
            );
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(item.path.display().to_string())
                        .size(11.0)
                        .color(pal.text_muted),
                )
                .wrap(),
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(outline_pill_btn(tr.open(), pal))
                    .clicked()
                {
                    let _ = android_bridge::open_file(&item.path);
                }
                if let Some(sel) = is_selected {
                    let lbl = if sel {
                        tr.t("Quitar selección", "Unselect")
                    } else {
                        tr.t("Seleccionar", "Select")
                    };
                    if ui
                        .add(pill_btn(
                            RichText::new(lbl).strong().color(pal.on_primary),
                            if sel { pal.danger } else { pal.primary },
                        ))
                        .clicked()
                    {
                        action = PreviewAction::ToggleSelect;
                    }
                }
                if ui
                    .add(outline_pill_btn(tr.close(), pal))
                    .clicked()
                {
                    action = PreviewAction::Close;
                }
            });
        });

    action
}
