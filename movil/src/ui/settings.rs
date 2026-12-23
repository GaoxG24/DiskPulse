use egui::RichText;

use crate::core::prefs::save_prefs;
use crate::i18n::Tr;
use crate::models::{AppPrefs, LangPref, PermissionsState, ThemePref};
use crate::platform::android_bridge;
use crate::theme::{
    CasillaIcon, Palette, draw_badge, draw_card_box, draw_casilla, draw_ilustracion,
    draw_tarjeta_hero, draw_vector_icon, heading_font, outline_pill_btn, pill_btn,
};
use crate::ui::{Route, UiNav};

pub fn show_settings(
    ui: &mut egui::Ui,
    pal: &Palette,
    tr: &Tr,
    prefs: &mut AppPrefs,
    perms: PermissionsState,
    nav: &mut Vec<UiNav>,
) {
    let mut changed = false;
    egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr.nav_settings())
                    .font(heading_font(22.0))
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(10.0);

            // Apariencia
            ui.label(
                RichText::new(tr.t("Apariencia", "Appearance"))
                    .font(heading_font(15.0))
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(6.0);
            draw_card_box(ui, pal, None, 14, |ui| {
                ui.label(RichText::new(tr.t("Tema", "Theme")).size(13.0).color(pal.text_muted));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for t in [ThemePref::System, ThemePref::Light, ThemePref::Dark] {
                        let active = prefs.theme == t;
                        let btn = if active {
                            pill_btn(
                                RichText::new(tr.theme_label(t))
                                    .strong()
                                    .color(pal.on_primary),
                                pal.primary,
                            )
                        } else {
                            outline_pill_btn(tr.theme_label(t), pal)
                        };
                        if ui.add(btn).clicked() && prefs.theme != t {
                            prefs.theme = t;
                            changed = true;
                        }
                    }
                });
                ui.add_space(10.0);
                ui.label(RichText::new(tr.t("Idioma", "Language")).size(13.0).color(pal.text_muted));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for l in [LangPref::System, LangPref::Es, LangPref::En] {
                        let active = prefs.lang == l;
                        let btn = if active {
                            pill_btn(
                                RichText::new(tr.lang_label(l))
                                    .strong()
                                    .color(pal.on_primary),
                                pal.primary,
                            )
                        } else {
                            outline_pill_btn(tr.lang_label(l), pal)
                        };
                        if ui.add(btn).clicked() && prefs.lang != l {
                            prefs.lang = l;
                            changed = true;
                        }
                    }
                });
            });

            // Aviso de poco espacio
            ui.add_space(14.0);
            ui.label(
                RichText::new(tr.t("Avisos", "Alerts"))
                    .font(heading_font(15.0))
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(6.0);
            draw_card_box(ui, pal, None, 14, |ui| {
                ui.horizontal(|ui| {
                    draw_casilla(ui, 38.0, pal.warning, CasillaIcon::Bell);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        let mut enabled = prefs.low_space_alert;
                        if ui
                            .checkbox(
                                &mut enabled,
                                RichText::new(tr.t("Avisar cuando quede poco espacio", "Low storage alert"))
                                    .strong()
                                    .color(pal.text),
                            )
                            .changed()
                        {
                            prefs.low_space_alert = enabled;
                            prefs.last_alert_ms = 0;
                            changed = true;
                            android_bridge::sync_low_space_monitor(enabled);
                        }
                        ui.label(
                            RichText::new(tr.t("Se revisa una vez al día", "Checked once a day"))
                                .size(12.0)
                                .color(pal.text_muted),
                        );
                    });
                });
                if prefs.low_space_alert {
                    ui.add_space(8.0);
                    let mut pct = prefs.low_space_threshold as u32;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr.t("Umbral mínimo (% libre):", "Minimum threshold (% free):"))
                                .size(12.5)
                                .color(pal.text_muted),
                        );
                        if ui.add(egui::Slider::new(&mut pct, 5..=30).suffix("%")).changed() {
                            prefs.low_space_threshold = pct as u8;
                            prefs.last_alert_ms = 0;
                            changed = true;
                        }
                    });
                    if !perms.notifications {
                        ui.add_space(4.0);
                        if ui
                            .add(pill_btn(
                                RichText::new(tr.t(
                                    "Faltan notificaciones: tocar para permitir",
                                    "Allow notifications",
                                ))
                                .color(pal.on_tertiary_container),
                                pal.tertiary_container,
                            ))
                            .clicked()
                        {
                            android_bridge::request_notifications();
                        }
                    }
                }
            });

            // Accesos y Permisos
            ui.add_space(14.0);
            ui.label(
                RichText::new(tr.t("Accesos", "Permissions"))
                    .font(heading_font(15.0))
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(6.0);
            draw_card_box(ui, pal, None, 14, |ui| {
                perm_status_row(
                    ui,
                    pal,
                    tr.t("Acceso a archivos", "File access"),
                    if perms.all_files {
                        tr.t("Concedido", "Granted")
                    } else if perms.media {
                        tr.t("Solo medios", "Media only")
                    } else {
                        tr.t("No concedido", "Not granted")
                    },
                    perms.all_files,
                );
                ui.add_space(8.0);
                perm_status_row(
                    ui,
                    pal,
                    tr.t("Acceso de uso", "Usage access"),
                    if perms.usage {
                        tr.t("Concedido", "Granted")
                    } else {
                        tr.t("No concedido", "Not granted")
                    },
                    perms.usage,
                );
                ui.add_space(8.0);
                if ui
                    .add(outline_pill_btn(
                        tr.t("Configurar permisos", "Manage permissions"),
                        pal,
                    ))
                    .clicked()
                {
                    nav.push(UiNav::Go(Route::Permissions));
                }
            });

            // Acerca de
            ui.add_space(14.0);
            draw_tarjeta_hero(ui, pal, 16, |ui| {
                ui.label(
                    RichText::new(concat!("DiskPulse ", env!("CARGO_PKG_VERSION")))
                        .font(heading_font(17.0))
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(tr.t(
                        "Interfaz y motor 100% Rust (eframe/egui) • Licencia MIT",
                        "100% Rust GUI & core (eframe/egui) • MIT License",
                    ))
                    .size(12.5)
                    .color(pal.text_muted),
                );
            });
            ui.add_space(16.0);
        });

    if changed {
        save_prefs(prefs);
    }
}

fn perm_status_row(ui: &mut egui::Ui, pal: &Palette, label: &str, status: &str, ok: bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.5).color(pal.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (bg, fg) = if ok {
                (pal.secondary_container, pal.on_secondary_container)
            } else {
                (pal.surface_high, pal.text_muted)
            };
            draw_badge(ui, status, bg, fg);
        });
    });
}

pub fn show_permissions(
    ui: &mut egui::Ui,
    pal: &Palette,
    tr: &Tr,
    perms: PermissionsState,
    prefs: &mut AppPrefs,
    nav: &mut Vec<UiNav>,
) {
    egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.add(outline_pill_btn(format!("← {}", tr.back()), pal)).clicked() {
                    prefs.intro_done = true;
                    save_prefs(prefs);
                    nav.push(UiNav::Back);
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(tr.t("Acceso a tus archivos", "Access to your files"))
                            .font(heading_font(19.0))
                            .strong()
                            .color(pal.text),
                    )
                    .wrap(),
                );
            });
            ui.add_space(10.0);
            draw_ilustracion(ui, pal.primary, CasillaIcon::Folder);
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(tr.t(
                        "Para buscar archivos, limpiar basura o encontrar duplicados, DiskPulse necesita permiso sobre tu almacenamiento. Android/data y Android/obb nunca se tocan.",
                        "To browse files, clean junk, or find duplicates, DiskPulse needs storage permission. Android/data and Android/obb are never touched.",
                    ))
                    .size(13.0)
                    .color(pal.text_muted),
                );
            });
            ui.add_space(12.0);

            draw_card_box(ui, pal, Some(pal.primary), 16, |ui| {
                ui.horizontal(|ui| {
                    draw_casilla(ui, 42.0, pal.primary, CasillaIcon::Folder);
                    ui.add_space(8.0);
                    let col_w = ui.available_width().max(120.0);
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr.t("Acceso a todos los archivos", "All files access"))
                                    .font(heading_font(15.5))
                                    .strong()
                                    .color(pal.text),
                            )
                            .wrap(),
                        );
                        ui.add_space(3.0);
                        draw_badge(
                            ui,
                            if perms.all_files {
                                tr.t("Concedido", "Granted")
                            } else {
                                tr.t("Recomendado", "Recommended")
                            },
                            if perms.all_files {
                                pal.secondary_container
                            } else {
                                pal.primary_container
                            },
                            if perms.all_files {
                                pal.on_secondary_container
                            } else {
                                pal.on_primary_container
                            },
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr.t(
                                    "Desbloquea la experiencia completa de DiskPulse:",
                                    "Unlocks the complete DiskPulse experience:",
                                ))
                                .size(12.5)
                                .color(pal.text_muted),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                        for bullet in [
                            tr.t("Explorar carpetas y mover o copiar archivos", "Browse folders and move or copy files"),
                            tr.t("Limpiar miniaturas, carpetas vacías y descargas", "Clean thumbnails, empty folders and downloads"),
                            tr.t("Encontrar archivos grandes, duplicados y WhatsApp", "Find large files, duplicates and WhatsApp media"),
                        ] {
                            ui.horizontal(|ui| {
                                let (cr, _) = ui.allocate_exact_size(egui::Vec2::splat(16.0), egui::Sense::hover());
                                draw_vector_icon(ui.painter(), cr.center(), 15.0, pal.primary, CasillaIcon::Check);
                                let bw = ui.available_width().max(80.0);
                                ui.vertical(|ui| {
                                    ui.set_width(bw);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(bullet).size(12.0).color(pal.primary),
                                        )
                                        .wrap(),
                                    );
                                });
                            });
                        }
                        ui.add_space(8.0);
                        let btn_txt = if perms.all_files {
                            tr.t("Revisar en ajustes", "Review in settings")
                        } else {
                            tr.t("Continuar a los ajustes", "Continue to settings")
                        };
                        if ui
                            .add_sized(
                                [ui.available_width(), 42.0],
                                if perms.all_files {
                                    outline_pill_btn(btn_txt, pal)
                                } else {
                                    pill_btn(
                                        RichText::new(btn_txt).strong().color(pal.on_primary),
                                        pal.primary,
                                    )
                                },
                            )
                            .clicked()
                        {
                            android_bridge::request_all_files();
                        }
                    });
                });
            });

            ui.add_space(10.0);
            draw_card_box(ui, pal, None, 16, |ui| {
                ui.horizontal(|ui| {
                    draw_casilla(ui, 42.0, pal.cat_color(crate::models::Category::Images), CasillaIcon::Image);
                    ui.add_space(8.0);
                    let col_w = ui.available_width().max(120.0);
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr.t("Solo fotos, videos y audio", "Media only"))
                                    .font(heading_font(14.5))
                                    .strong()
                                    .color(pal.text),
                            )
                            .wrap(),
                        );
                        if perms.media {
                            ui.add_space(3.0);
                            draw_badge(
                                ui,
                                tr.t("Concedido", "Granted"),
                                pal.secondary_container,
                                pal.on_secondary_container,
                            );
                            ui.add_space(3.0);
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr.t(
                                    "Permite inspeccionar galería, fotos parecidas y estadísticas por tipo.",
                                    "Allows inspecting gallery, similar photos, and media usage.",
                                ))
                                .size(12.0)
                                .color(pal.text_muted),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        if !perms.media
                            && ui
                                .add(outline_pill_btn(tr.t("Permitir medios", "Allow media"), pal))
                                .clicked()
                        {
                            android_bridge::request_media();
                        }
                    });
                });
            });

            ui.add_space(10.0);
            draw_card_box(ui, pal, None, 16, |ui| {
                ui.horizontal(|ui| {
                    draw_casilla(ui, 42.0, pal.cat_color(crate::models::Category::Apps), CasillaIcon::Apps);
                    ui.add_space(8.0);
                    let col_w = ui.available_width().max(120.0);
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr.t("Acceso de uso (opcional)", "Usage access (optional)"))
                                    .font(heading_font(14.5))
                                    .strong()
                                    .color(pal.text),
                            )
                            .wrap(),
                        );
                        if perms.usage {
                            ui.add_space(3.0);
                            draw_badge(
                                ui,
                                tr.t("Concedido", "Granted"),
                                pal.secondary_container,
                                pal.on_secondary_container,
                            );
                            ui.add_space(3.0);
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr.t(
                                    "Necesario para medir cuánto ocupa cada app instalada.",
                                    "Needed to show installed app storage sizes.",
                                ))
                                .size(12.0)
                                .color(pal.text_muted),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        if !perms.usage
                            && ui
                                .add(outline_pill_btn(tr.t("Revisar en ajustes", "Open usage settings"), pal))
                                .clicked()
                        {
                            android_bridge::request_usage();
                        }
                    });
                });
            });

            ui.add_space(10.0);
            draw_card_box(ui, pal, None, 14, |ui| {
                ui.label(
                    RichText::new(tr.t("¿Android bloquea el permiso?", "Permission blocked by Android?"))
                        .font(heading_font(14.0))
                        .strong()
                        .color(pal.text),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(tr.t(
                            "En apps instaladas fuera de Play Store: abre Info de la app -> menú superior derecho (3 puntos) -> Permitir ajustes restringidos.",
                            "For sideloaded APKs: open App Info -> top-right menu (3 dots) -> Allow restricted settings.",
                        ))
                        .size(12.0)
                        .color(pal.text_muted),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                if ui
                    .add(outline_pill_btn(tr.t("Abrir información de la app", "Open App Info"), pal))
                    .clicked()
                {
                    android_bridge::request_app_details();
                }
            });

            ui.add_space(14.0);
            if ui
                .add_sized(
                    [ui.available_width(), 46.0],
                    pill_btn(
                        RichText::new(tr.t("Listo", "Done"))
                            .strong()
                            .color(pal.on_primary),
                        pal.primary,
                    ),
                )
                .clicked()
            {
                prefs.intro_done = true;
                save_prefs(prefs);
                nav.push(UiNav::Back);
            }
        });
}
