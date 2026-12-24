pub mod cleaner;
pub mod files;
pub mod home;
pub mod preview;
pub mod settings;
pub mod splash;
pub mod tools;
pub mod transfer;

use std::path::PathBuf;

use crate::models::FileKind;
use crate::theme::CasillaIcon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopTab {
    Home,
    Files,
    Clean,
    Transfer,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Top(TopTab),
    LargeFiles(Option<FileKind>),
    Duplicates,
    SimilarPhotos,
    Whatsapp,
    Apps,
    Trash,
    Recover,
    Shredder,
    Permissions,
    TransferSend,
    TransferReceive,
}

impl Route {
    pub fn top_tab(&self) -> Option<TopTab> {
        match self {
            Route::Top(t) => Some(*t),
            _ => None,
        }
    }
}

pub enum UiNav {
    Go(Route),
    Back,
    OpenFilesAt(PathBuf),
    Toast(String),
    RefreshStorage,
}

pub fn kind_casilla_icon(kind: FileKind) -> CasillaIcon {
    match kind {
        FileKind::Image => CasillaIcon::Image,
        FileKind::Video => CasillaIcon::Video,
        FileKind::Audio => CasillaIcon::Audio,
        FileKind::Doc => CasillaIcon::Doc,
        FileKind::Apk => CasillaIcon::Apps,
        FileKind::Zip => CasillaIcon::Archive,
        FileKind::Folder => CasillaIcon::Folder,
        FileKind::Other => CasillaIcon::Doc,
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use crate::core::rutas::Rutas;
    use crate::core::trash::TrashStore;
    use crate::i18n::{Lang, Tr};
    use crate::models::{
        AppPrefs, Arch, Category, InstalledAppInfo, PermissionsState, RamStats, StorageStats,
    };
    use crate::theme::{Palette, install_fonts};

    fn run_screen(
        w: f32,
        h: f32,
        name: &str,
        errs: &mut Vec<String>,
        mut draw: impl FnMut(&mut egui::Ui, &Palette, &Tr, &mut Vec<UiNav>),
    ) {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let pal = Palette::from_dark(true);
        let tr = Tr::new(Lang::Es);
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)));
        let mut nav = Vec::new();
        let mut out = ctx.run_ui(raw, |ui| {
            let content_rect = egui::Rect::from_min_size(
                egui::pos2(14.0, 12.0),
                egui::vec2(w - 28.0, h - 24.0),
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(content_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.set_width(content_rect.width());
                    ui.set_min_height(content_rect.height());
                    draw(ui, &pal, &tr, &mut nav);
                },
            );
        });
        out.textures_delta.clear();
        let mut max_x = 0.0_f32;
        let mut max_y = 0.0_f32;
        let mut overflow_shapes = 0usize;
        let mut samples = Vec::new();
        let content_limit = (w - 14.0) + 2.0;
        for cs in &out.shapes {
            let bb = cs.shape.visual_bounding_rect();
            if bb.is_positive() {
                max_x = max_x.max(bb.max.x);
                max_y = max_y.max(bb.max.y);
                if bb.max.x > content_limit {
                    overflow_shapes += 1;
                    if samples.len() < 12 {
                        let desc = match &cs.shape {
                            egui::epaint::Shape::Text(t) => {
                                Some(format!("Text({:?})", t.galley.text()))
                            }
                            egui::epaint::Shape::Vec(v) => v.iter().find_map(|s| {
                                if let egui::epaint::Shape::Text(t) = s {
                                    Some(format!("VecText({:?})", t.galley.text()))
                                } else {
                                    None
                                }
                            }),
                            _ => None,
                        };
                        if let Some(d) = desc {
                            samples.push(format!("{:.1}..{:.1} {d}", bb.min.x, bb.max.x));
                        }
                    }
                }
            }
        }
        if overflow_shapes > 0 {
            for cs in &out.shapes {
                let bb = cs.shape.visual_bounding_rect();
                if bb.max.x > content_limit && samples.len() < 6 {
                    samples.push(format!("{:.1}..{:.1} y={:.1}..{:.1}", bb.min.x, bb.max.x, bb.min.y, bb.max.y));
                }
            }
        }
        eprintln!(
            "[{w:.0}x{h:.0}] {name:<18} shapes={:<4} max_x={max_x:>6.1} max_y={max_y:>6.1} overflow={overflow_shapes}",
            out.shapes.len()
        );
        if !samples.is_empty() {
            eprintln!("   overflow details: {}", samples.join(" | "));
        }
        if out.shapes.is_empty() {
            errs.push(format!("{name} rendered 0 shapes at {w}x{h}"));
        }
        if overflow_shapes > 0 {
            errs.push(format!(
                "{name} overflowed {w}x{h} (max_x={max_x:.1}): {}",
                samples.join(" | ")
            ));
        }
    }

    #[test]
    fn mobile_screens_fit_portrait_widths() {
        let rutas = Rutas::new(PathBuf::from("/tmp"), Vec::new());
        let trash = TrashStore::new(PathBuf::from("/tmp/diskpulse_test_trash"));
        let perms = PermissionsState {
            all_files: true,
            media: true,
            usage: true,
            notifications: true,
        };
        let mut prefs = AppPrefs::default();
        let mut errs = Vec::new();

        for (w, h) in [(412.0, 880.0), (360.0, 780.0)] {
            let mut sp = splash::SplashState::default();
            run_screen(w, h, "Splash", &mut errs, |ui, pal, tr, _| {
                sp.show(ui, pal, tr)
            });

            run_screen(w, h, "Permissions", &mut errs, |ui, pal, tr, nav| {
                settings::show_permissions(ui, pal, tr, perms, &mut prefs, nav);
            });

            let mut home = home::HomeState::default();
            home.storage = StorageStats {
                total: 128_000_000_000,
                free: 54_000_000_000,
            };
            home.ram = RamStats {
                total: 8_589_934_592,
                available: 3_221_225_472,
                app_rss: 94_371_840,
            };
            home.categories.insert(Category::Images, Some(12_000_000_000));
            home.categories.insert(Category::Videos, Some(24_000_000_000));
            home.categories.insert(Category::Audio, Some(3_000_000_000));
            home.categories.insert(Category::Docs, Some(5_000_000_000));
            home.categories.insert(Category::Apps, Some(8_000_000_000));
            home.categories.insert(Category::Downloads, Some(4_000_000_000));
            run_screen(w, h, "Home", &mut errs, |ui, pal, tr, nav| {
                home.show(ui, pal, tr, perms, nav);
            });

            let mut cache = preview::AsyncImageCache::default();
            let mut cleaner = cleaner::CleanerState::default();
            run_screen(w, h, "Cleaner", &mut errs, |ui, pal, tr, nav| {
                cleaner.show(ui, pal, tr, perms, &rutas, &trash, &mut cache, nav);
            });

            let mut files = files::FilesState::new(PathBuf::from("/tmp"));
            files.entries = vec![Arch::new(
                PathBuf::from("/tmp/documento_muy_largo_de_prueba_2026_final_v2.pdf"),
                "documento_muy_largo_de_prueba_2026_final_v2.pdf".into(),
                4_520_000,
                1_750_000_000_000,
                false,
            )];
            run_screen(w, h, "Files(list)", &mut errs, |ui, pal, tr, nav| {
                files.show(ui, pal, tr, &rutas, &trash, &[], &mut cache, nav);
            });
            files.grid_mode = true;
            run_screen(w, h, "Files(grid)", &mut errs, |ui, pal, tr, nav| {
                files.show(ui, pal, tr, &rutas, &trash, &[], &mut cache, nav);
            });

            let mut xfer = transfer::TransferState::default();
            run_screen(w, h, "Transfer(home)", &mut errs, |ui, pal, tr, nav| {
                xfer.show_overview(ui, pal, tr, nav);
            });
            run_screen(w, h, "Transfer(send)", &mut errs, |ui, pal, tr, nav| {
                xfer.show_send(ui, pal, tr, nav);
            });
            run_screen(w, h, "Transfer(recv)", &mut errs, |ui, pal, tr, nav| {
                xfer.show_receive(ui, pal, tr, nav);
            });

            let mut tools = tools::ToolsState::default();
            let long_item = Arch::new(
                PathBuf::from("/storage/emulated/0/Download/Archivo_Super_Largo_Video_2026_Final_v2_FullHD.mp4"),
                "Archivo_Super_Largo_Video_2026_Final_v2_FullHD.mp4".into(),
                450_000_000,
                1_750_000_000_000,
                false,
            );
            tools.large_items = vec![long_item.clone()];
            tools.rec_items = vec![long_item.clone()];
            tools.wa_groups = vec![crate::models::WaGroup {
                kind: crate::models::WaType::Photos,
                files: vec![long_item.clone()],
            }];
            tools.dup_groups = vec![crate::models::DuplicateGroup {
                hash: "deadbeef".into(),
                file_size: 450_000_000,
                files: vec![long_item.clone(), long_item],
            }];
            tools.dup_sel.insert(PathBuf::from(
                "/storage/emulated/0/Download/Archivo_Super_Largo_Video_2026_Final_v2_FullHD.mp4",
            ));
            tools.apps = vec![
                InstalledAppInfo {
                    pkg: "com.example.big".into(),
                    name: "Aplicación de Prueba Muy Larga".into(),
                    app_bytes: 1_200_000_000,
                    data_bytes: 450_000_000,
                    cache_bytes: 18_000_000,
                    ext_cache_bytes: None,
                    is_system: false,
                    launchable: true,
                    first_install_ms: 1_700_000_000_000,
                    last_used_ms: 1_740_000_000_000,
                },
                InstalledAppInfo {
                    pkg: "com.example.small".into(),
                    name: "Mini App".into(),
                    app_bytes: 45_000_000,
                    data_bytes: 12_000_000,
                    cache_bytes: 4_000_000,
                    ext_cache_bytes: None,
                    is_system: false,
                    launchable: true,
                    first_install_ms: 1_700_000_000_000,
                    last_used_ms: 1_740_000_000_000,
                },
            ];
            run_screen(w, h, "LargeFiles", &mut errs, |ui, pal, tr, nav| {
                tools.show_large(ui, pal, tr, perms, &rutas, &trash, &mut cache, nav);
            });
            run_screen(w, h, "Duplicates", &mut errs, |ui, pal, tr, nav| {
                tools.show_duplicates(ui, pal, tr, perms, &rutas, &trash, &mut cache, nav);
            });
            run_screen(w, h, "SimilarPhotos", &mut errs, |ui, pal, tr, nav| {
                tools.show_similar(ui, pal, tr, &rutas, &trash, &mut cache, nav);
            });
            run_screen(w, h, "Whatsapp", &mut errs, |ui, pal, tr, nav| {
                tools.show_whatsapp(ui, pal, tr, perms, &rutas, &trash, &mut cache, nav);
            });
            run_screen(w, h, "Apps", &mut errs, |ui, pal, tr, nav| {
                tools.show_apps(ui, pal, tr, &mut cache, nav);
            });
            run_screen(w, h, "Trash", &mut errs, |ui, pal, tr, nav| {
                tools.show_trash(ui, pal, tr, &rutas, &trash, nav);
            });
            run_screen(w, h, "Recover", &mut errs, |ui, pal, tr, nav| {
                tools.show_recover(ui, pal, tr, &rutas, &mut cache, nav);
            });
            run_screen(w, h, "Shredder", &mut errs, |ui, pal, tr, nav| {
                tools.show_shredder(ui, pal, tr, &rutas, &mut cache, nav);
            });
            run_screen(w, h, "Settings", &mut errs, |ui, pal, tr, nav| {
                settings::show_settings(ui, pal, tr, &mut prefs, perms, nav);
            });
        }
        assert!(errs.is_empty(), "Layout errors:\n{}", errs.join("\n"));
    }
}
