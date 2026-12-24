use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use egui::{ColorImage, CornerRadius, Margin, RichText, Sense, Stroke, TextureHandle, TextureOptions, Vec2};

use crate::i18n::Tr;
use crate::theme::{Palette, draw_file_icon, draw_folder_icon, heading_font, outline_pill_btn_fallback, solid_button};
use crate::utils::{FileCategory, format_bytes, format_unix_date};

#[derive(Clone)]
enum LoadKind {
    ImageThumb { path: PathBuf, max_dim: u32 },
    ApkIcon { path: PathBuf },
    AppIcon { path: PathBuf },
}

struct LoadResult {
    key: String,
    rgba: Option<(u32, u32, Vec<u8>)>,
}

#[derive(Debug, Clone)]
pub struct PreviewItem {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub modified_unix: i64,
    pub category: FileCategory,
}

/// Non-blocking LIFO background loader & GPU texture cache for desktop photos, `.apk` icons, and software icons.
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

pub fn is_apk_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "apk" | "apks" | "xapk"))
}

pub fn is_raster_image(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico"
        )
    })
}

pub fn supports_preview(path: &Path, is_dir: bool) -> bool {
    !is_dir && (is_raster_image(path) || is_apk_file(path))
}

impl AsyncImageCache {
    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(res) = self.rx.try_recv() {
            self.in_flight.remove(&res.key);
            let tex = res.rgba.map(|(w, h, pixels)| {
                let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels);
                ctx.load_texture(res.key.clone(), ci, TextureOptions::LINEAR)
            });
            if self.textures.len() > 700 {
                self.textures.clear();
            }
            self.textures.insert(res.key, tex);
        }
    }

    pub fn thumb_for(&mut self, ctx: &egui::Context, path: &Path, is_dir: bool) -> Option<TextureHandle> {
        if is_dir {
            return None;
        }
        if is_raster_image(path) {
            let key = format!("dt96:{}", path.display());
            return self.request_or_get(
                ctx,
                key,
                LoadKind::ImageThumb {
                    path: path.to_path_buf(),
                    max_dim: 96,
                },
            );
        }
        if is_apk_file(path) {
            let key = format!("dapk:{}", path.display());
            return self.request_or_get(
                ctx,
                key,
                LoadKind::ApkIcon {
                    path: path.to_path_buf(),
                },
            );
        }
        None
    }

    pub fn large_preview_for(&mut self, ctx: &egui::Context, path: &Path) -> Option<TextureHandle> {
        if is_raster_image(path) {
            let key = format!("dp512:{}", path.display());
            return self.request_or_get(
                ctx,
                key,
                LoadKind::ImageThumb {
                    path: path.to_path_buf(),
                    max_dim: 512,
                },
            );
        }
        if is_apk_file(path) {
            let key = format!("dapk:{}", path.display());
            return self.request_or_get(
                ctx,
                key,
                LoadKind::ApkIcon {
                    path: path.to_path_buf(),
                },
            );
        }
        None
    }

    pub fn app_icon_for(&mut self, ctx: &egui::Context, icon_path: &Path) -> Option<TextureHandle> {
        let key = format!("app:{}", icon_path.display());
        self.request_or_get(
            ctx,
            key,
            LoadKind::AppIcon {
                path: icon_path.to_path_buf(),
            },
        )
    }

    fn request_or_get(
        &mut self,
        ctx: &egui::Context,
        key: String,
        kind: LoadKind,
    ) -> Option<TextureHandle> {
        if let Some(entry) = self.textures.get(&key) {
            return entry.clone();
        }
        if !self.in_flight.contains(&key) {
            self.in_flight.insert(key.clone());
            self.ensure_worker(ctx);
            if let Ok(mut guard) = self.queue.lock() {
                if guard.len() > 200 {
                    guard.pop_front();
                }
                guard.push_back((key, kind));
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
                        std::thread::sleep(std::time::Duration::from_millis(40));
                        continue;
                    };
                    guard.pop_back()
                };
                let Some((key, kind)) = job else {
                    std::thread::sleep(std::time::Duration::from_millis(40));
                    continue;
                };
                let rgba = match kind {
                    LoadKind::ImageThumb { path, max_dim } => decode_image_thumb(&path, max_dim),
                    LoadKind::ApkIcon { path } => crate::utils::extract_apk_icon_rgba(&path),
                    LoadKind::AppIcon { path } => crate::platform::apps::load_software_icon_rgba(&path),
                };
                if tx.send(LoadResult { key, rgba }).is_err() {
                    break;
                }
                ctx_c.request_repaint();
            }
        });
    }
}

fn decode_image_thumb(path: &Path, max_dim: u32) -> Option<(u32, u32, Vec<u8>)> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > 64 * 1024 * 1024 {
        return None;
    }
    let img = image::open(path).ok()?;
    let thumb = img.thumbnail(max_dim, max_dim).to_rgba8();
    Some((thumb.width(), thumb.height(), thumb.into_raw()))
}

/// Draws a real image/.apk thumbnail if loaded, otherwise falls back to crisp folder/file vector icons.
pub fn draw_desktop_thumb(
    ui: &mut egui::Ui,
    cache: &mut AsyncImageCache,
    palette: Palette,
    path: &Path,
    is_dir: bool,
    category: FileCategory,
    size: f32,
) -> egui::Response {
    if !is_dir && let Some(tex) = cache.thumb_for(ui.ctx(), path, false) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(4), palette.surface_alt);
        p.image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        return resp;
    }
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        if is_dir {
            draw_folder_icon(ui, size, palette.folder_amber);
        } else {
            draw_file_icon(ui, size, palette.surface_alt, category.color());
        }
    });
    resp
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewAction {
    None,
    ToggleSelect,
    Close,
}

/// Modal preview window for photos and `.apk` installers before deletion.
pub fn show_preview_modal(
    ctx: &egui::Context,
    cache: &mut AsyncImageCache,
    palette: Palette,
    tr: &Tr,
    item: &PreviewItem,
    is_selected: Option<bool>,
) -> PreviewAction {
    let mut action = PreviewAction::None;
    let screen_w = ctx.input(|i| i.content_rect().width());
    let modal_w = (screen_w - 40.0).clamp(280.0, 460.0);

    egui::Window::new(tr.preview_title())
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(14)),
        )
        .show(ctx, |ui| {
            ui.set_width(modal_w - 28.0);
            if let Some(tex) = cache.large_preview_for(ctx, &item.path) {
                let sz = tex.resolution_vec2();
                let apk = is_apk_file(&item.path);
                let max_side = (modal_w - 36.0).min(if apk { 112.0 } else { 280.0 });
                let max_scale = if apk { 1.35 } else { 2.0 };
                let scale = (max_side / sz.x.max(1.0))
                    .min(260.0 / sz.y.max(1.0))
                    .min(max_scale);
                let disp = Vec2::new(sz.x * scale, sz.y * scale);
                ui.vertical_centered(|ui| {
                    ui.image((tex.id(), disp));
                });
            } else {
                ui.vertical_centered(|ui| {
                    draw_file_icon(ui, 64.0, palette.surface_alt, item.category.color());
                });
            }
            ui.add_space(10.0);
            ui.add(
                egui::Label::new(
                    RichText::new(&item.name)
                        .font(heading_font(15.0))
                        .strong()
                        .color(palette.text),
                )
                .wrap(),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "{} · {} · {}",
                        tr.category_name(item.category),
                        format_bytes(item.size),
                        format_unix_date(item.modified_unix)
                    ))
                    .size(12.0)
                    .color(palette.text_muted),
                )
                .wrap(),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(item.path.display().to_string())
                        .size(11.0)
                        .color(palette.text_muted),
                )
                .wrap(),
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if ui.add(outline_pill_btn_fallback(tr.open())).clicked() {
                    let _ = crate::platform::actions::open_item(&item.path);
                }
                if ui.add(outline_pill_btn_fallback(tr.open_system())).clicked() {
                    let _ = crate::platform::actions::open_location(&item.path);
                }
                if let Some(sel) = is_selected {
                    let lbl = if sel {
                        tr.select_none()
                    } else {
                        tr.select_all()
                    };
                    let fill = if sel { palette.warning } else { palette.accent };
                    if ui
                        .add(solid_button(
                            RichText::new(lbl).strong().color(egui::Color32::WHITE),
                            fill,
                        ))
                        .clicked()
                    {
                        action = PreviewAction::ToggleSelect;
                    }
                }
                if ui.add(outline_pill_btn_fallback(tr.close())).clicked() {
                    action = PreviewAction::Close;
                }
            });
        });
    action
}
