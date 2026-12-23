use egui::{CornerRadius, Margin, RichText, Sense, Stroke, Vec2};

use crate::core::prefs::{load_prefs, save_prefs};
use crate::core::rutas::Rutas;
use crate::core::trash::TrashStore;
use crate::i18n::{Lang, Tr};
use crate::models::{AppPrefs, PermissionsState};
use crate::platform::android_bridge;
use crate::theme::{
    CasillaIcon, Palette, alpha, draw_vector_icon, heading_font, install_fonts, is_dark_resolved,
};
use crate::ui::cleaner::CleanerState;
use crate::ui::files::FilesState;
use crate::ui::home::HomeState;
use crate::ui::preview::AsyncImageCache;
use crate::ui::settings::{show_permissions, show_settings};
use crate::ui::splash::SplashState;
use crate::ui::tools::ToolsState;
use crate::ui::transfer::TransferState;
use crate::ui::{Route, TopTab, UiNav};

pub struct DiskPulseMobileApp {
    prefs: AppPrefs,
    perms: PermissionsState,
    last_resume_seq: i32,
    last_back_seq: i32,
    rutas: Rutas,
    trash: TrashStore,

    splash: SplashState,
    current_route: Route,
    back_stack: Vec<Route>,

    home: HomeState,
    files: FilesState,
    cleaner: CleanerState,
    tools: ToolsState,
    transfer: TransferState,
    img_cache: AsyncImageCache,

    toast: Option<(String, f64)>,
    fonts_installed: bool,
    last_applied_dark: Option<bool>,
    splash_handled: bool,
    startup_perm_prompted: bool,
}

impl DiskPulseMobileApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        let prefs = load_prefs();
        let perms = android_bridge::read_permissions();
        let root = android_bridge::internal_root();
        let extras: Vec<_> = android_bridge::list_extra_volumes()
            .into_iter()
            .map(|v| v.root)
            .collect();
        let rutas = Rutas::new(root.clone(), extras);
        let trash = TrashStore::new(android_bridge::files_dir());
        let dark = is_dark_resolved(prefs.theme, &cc.egui_ctx);
        Palette::from_dark(dark).apply(&cc.egui_ctx);
        android_bridge::set_system_bar_appearance(dark);

        let mut home = HomeState::default();
        home.refresh(&cc.egui_ctx);

        let (initial_route, back_stack) = if !prefs.intro_done || !perms.all_files {
            (Route::Permissions, vec![Route::Top(TopTab::Home)])
        } else {
            (Route::Top(TopTab::Home), Vec::new())
        };

        Self {
            prefs,
            perms,
            last_resume_seq: android_bridge::resume_counter(),
            last_back_seq: android_bridge::back_counter(),
            rutas,
            trash,
            splash: SplashState::default(),
            current_route: initial_route,
            back_stack,
            home,
            files: FilesState::new(root),
            cleaner: CleanerState::default(),
            tools: ToolsState::default(),
            transfer: TransferState::default(),
            img_cache: AsyncImageCache::default(),
            toast: None,
            fonts_installed: true,
            last_applied_dark: Some(dark),
            splash_handled: false,
            startup_perm_prompted: false,
        }
    }

    #[cfg(target_os = "android")]
    pub fn new_android(
        cc: &eframe::CreationContext<'_>,
        app: winit::platform::android::activity::AndroidApp,
    ) -> Self {
        android_bridge::init(app);
        Self::new(cc)
    }

    fn safe_insets(&self, ctx: &egui::Context) -> (f32, f32, f32, f32) {
        let sa = ctx.input(|i| i.safe_area_insets());
        let (bt, bb, bl, br) = android_bridge::system_bar_insets_dp();
        (
            sa.0.top.max(bt).max(0.0),
            sa.0.bottom.max(bb).max(0.0),
            sa.0.left.max(bl).max(0.0),
            sa.0.right.max(br).max(0.0),
        )
    }

    fn refresh_volumes_and_perms(&mut self, ctx: &egui::Context) {
        self.perms = android_bridge::read_permissions();
        let extras: Vec<_> = android_bridge::list_extra_volumes()
            .into_iter()
            .map(|v| v.root)
            .collect();
        self.rutas = Rutas::new(android_bridge::internal_root(), extras);
        self.home.refresh(ctx);
    }

    fn navigate(&mut self, ctx: &egui::Context, route: Route) {
        if route == self.current_route {
            return;
        }
        match &route {
            Route::Top(_) => {
                self.back_stack.clear();
            }
            _ => {
                self.back_stack.push(self.current_route.clone());
            }
        }
        match &route {
            Route::Top(TopTab::Files) => self.files.reload(),
            Route::LargeFiles(kind) => {
                if kind.is_some() {
                    self.tools.large_min_mb = 0;
                }
                self.tools.large_filter = *kind;
                self.tools.ensure_large(ctx, self.rutas.clone(), self.perms);
            }
            Route::Duplicates => {
                self.tools.ensure_duplicates(ctx, self.rutas.clone(), self.perms);
            }
            Route::SimilarPhotos => self.tools.ensure_similar(ctx, self.rutas.clone()),
            Route::Whatsapp => self.tools.ensure_whatsapp(ctx, self.rutas.clone()),
            Route::Apps => self.tools.ensure_apps(ctx),
            Route::Trash => self.tools.reload_trash(&self.trash, &self.rutas),
            Route::Recover => self.tools.ensure_recover(ctx, self.rutas.clone()),
            _ => {}
        }
        self.current_route = route;
    }

    fn go_back(&mut self) {
        if self.tools.close_top_modal() {
            return;
        }
        if matches!(self.current_route, Route::Top(TopTab::Files)) {
            if self.files.close_top_modal() || self.files.go_up(&self.rutas) {
                return;
            }
        }
        if matches!(self.current_route, Route::Top(TopTab::Clean))
            && self.cleaner.close_top_modal()
        {
            return;
        }
        if let Some(prev) = self.back_stack.pop() {
            self.current_route = prev;
        } else {
            self.current_route = Route::Top(TopTab::Home);
        }
    }

    fn can_handle_back(&self) -> bool {
        self.tools.has_modal_open()
            || self.cleaner.has_modal_open()
            || (matches!(self.current_route, Route::Top(TopTab::Files))
                && (self.files.has_modal_open() || self.files.can_go_up(&self.rutas)))
            || !self.back_stack.is_empty()
            || self.current_route != Route::Top(TopTab::Home)
    }

    fn refresh_active_route(&mut self, ctx: &egui::Context) {
        match self.current_route {
            Route::Top(TopTab::Files) => self.files.reload(),
            Route::Apps => self.tools.trigger_apps(ctx),
            Route::LargeFiles(_) => self.tools.trigger_large(ctx, self.rutas.clone(), self.perms),
            Route::Duplicates => self.tools.trigger_duplicates(ctx, self.rutas.clone(), self.perms),
            Route::SimilarPhotos => self.tools.trigger_similar(ctx, self.rutas.clone()),
            Route::Whatsapp => self.tools.trigger_whatsapp(ctx, self.rutas.clone()),
            Route::Recover => self.tools.trigger_recover(ctx, self.rutas.clone()),
            _ => {}
        }
    }
}

impl eframe::App for DiskPulseMobileApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.fonts_installed {
            install_fonts(&ctx);
            self.fonts_installed = true;
        }

        self.img_cache.poll(&ctx);

        let seq = android_bridge::resume_counter();
        if seq != self.last_resume_seq {
            let old_perms = self.perms;
            self.last_resume_seq = seq;
            self.refresh_volumes_and_perms(&ctx);
            let picked = android_bridge::take_picked_shred_paths();
            if !picked.is_empty() {
                let n = self.tools.add_shred_paths(picked, &self.rutas);
                if n > 0 {
                    let now = ctx.input(|i| i.time);
                    self.toast = Some((format!("{n} archivo(s) añadidos"), now + 2.5));
                }
            }
            if (!old_perms.all_files && self.perms.all_files)
                || (!old_perms.media && self.perms.media)
                || (!old_perms.usage && self.perms.usage)
            {
                self.refresh_active_route(&ctx);
            }
        }

        if let Some(dups) = self.cleaner.poll() {
            self.tools.set_duplicates_from_clean(dups);
        }

        let bseq = android_bridge::back_counter();
        let hw_back = ctx.input(|i| {
            i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::BrowserBack)
        });
        if bseq != self.last_back_seq || (hw_back && self.can_handle_back()) {
            self.last_back_seq = bseq;
            self.go_back();
        }
        android_bridge::set_can_go_back(self.splash.finished && self.can_handle_back());

        let dark = is_dark_resolved(self.prefs.theme, &ctx);
        let pal = Palette::from_dark(dark);
        if self.last_applied_dark != Some(dark) {
            pal.apply(&ctx);
            android_bridge::set_system_bar_appearance(dark);
            self.last_applied_dark = Some(dark);
        }

        let sys_lang = android_bridge::system_lang();
        let lang = Lang::resolve(self.prefs.lang, &sys_lang);
        let tr = Tr::new(lang);

        let (safe_top, safe_bottom, safe_left, safe_right) = self.safe_insets(&ctx);

        if !self.splash.finished {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin::ZERO))
                .show(ui, |ui| {
                    self.splash.show(ui, &pal, &tr);
                });
            return;
        }

        if !self.splash_handled {
            self.splash_handled = true;
            self.refresh_volumes_and_perms(&ctx);
            if !self.perms.all_files && !self.prefs.intro_done {
                self.current_route = Route::Permissions;
            }
            if !self.startup_perm_prompted
                && (!self.perms.media || !self.perms.notifications)
            {
                self.startup_perm_prompted = true;
                android_bridge::request_startup_runtime_perms();
            }
        }

        if safe_top > 0.0 {
            egui::Panel::top("safe_top_inset")
                .exact_size(safe_top)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin::ZERO))
                .show(ui, |_| {});
        }
        if safe_bottom > 0.0 {
            egui::Panel::bottom("safe_bottom_inset")
                .exact_size(safe_bottom)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin::ZERO))
                .show(ui, |_| {});
        }
        if safe_left > 0.0 {
            egui::Panel::left("safe_left_inset")
                .exact_size(safe_left)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin::ZERO))
                .show(ui, |_| {});
        }
        if safe_right > 0.0 {
            egui::Panel::right("safe_right_inset")
                .exact_size(safe_right)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin::ZERO))
                .show(ui, |_| {});
        }

        let wide = ui.available_width() >= 600.0;
        let active_top = self.current_route.top_tab();
        let mut nav_actions: Vec<UiNav> = Vec::new();

        // Barra lateral en tablets/desktop o Barra flotante píldora inferior en teléfonos
        if wide && let Some(cur_top) = active_top {
            egui::Panel::left("nav_rail")
                .exact_size(94.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(pal.surface)
                        .stroke(Stroke::new(1.0, alpha(pal.border, 0.5)))
                        .inner_margin(Margin::symmetric(8, 14)),
                )
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        for tab in [
                            TopTab::Home,
                            TopTab::Files,
                            TopTab::Clean,
                            TopTab::Transfer,
                            TopTab::Settings,
                        ] {
                            let selected = tab == cur_top;
                            if rail_tab_item(ui, &pal, &tr, tab, selected) {
                                nav_actions.push(UiNav::Go(Route::Top(tab)));
                            }
                            ui.add_space(6.0);
                        }
                    });
                });
        } else if !wide && let Some(cur_top) = active_top {
            egui::Panel::bottom("floating_pill_bar")
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(pal.bg)
                        .inner_margin(Margin::symmetric(12, 8)),
                )
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        egui::Frame::new()
                            .fill(pal.surface_high)
                            .stroke(Stroke::new(1.0, alpha(pal.border, 0.6)))
                            .corner_radius(CornerRadius::same(28))
                            .inner_margin(Margin::symmetric(8, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    for tab in [
                                        TopTab::Home,
                                        TopTab::Files,
                                        TopTab::Clean,
                                        TopTab::Transfer,
                                        TopTab::Settings,
                                    ] {
                                        let selected = tab == cur_top;
                                        if pill_nav_item(ui, &pal, &tr, tab, selected) {
                                            nav_actions.push(UiNav::Go(Route::Top(tab)));
                                        }
                                    }
                                });
                            });
                    });
                });
        }

        // Contenido principal centrado (máx 840dp como en Centrado.kt)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(pal.bg)
                    .inner_margin(Margin::symmetric(14, 6)),
            )
            .show(ui, |ui| {
                let avail_rect = ui.available_rect_before_wrap();
                let max_w = avail_rect.width().min(840.0);
                let side_pad = ((avail_rect.width() - max_w) * 0.5).max(0.0);
                let content_rect = egui::Rect::from_min_size(
                    egui::Pos2::new(avail_rect.left() + side_pad, avail_rect.top()),
                    Vec2::new(max_w, avail_rect.height()),
                );
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(content_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                    |ui| {
                        ui.set_width(max_w);
                        ui.set_min_height(avail_rect.height());
                        match &self.current_route {
                            Route::Top(TopTab::Home) => {
                                self.home.show(ui, &pal, &tr, self.perms, &mut nav_actions);
                            }
                            Route::Top(TopTab::Files) => {
                                self.files.show(
                                    ui,
                                    &pal,
                                    &tr,
                                    &self.rutas,
                                    &self.trash,
                                    &self.home.volumes,
                                    &mut self.img_cache,
                                    &mut nav_actions,
                                );
                            }
                            Route::Top(TopTab::Clean) => {
                                self.cleaner.show(
                                    ui,
                                    &pal,
                                    &tr,
                                    self.perms,
                                    &self.rutas,
                                    &self.trash,
                                    &mut self.img_cache,
                                    &mut nav_actions,
                                );
                            }
                            Route::Top(TopTab::Transfer) => {
                                self.transfer.show_overview(ui, &pal, &tr, &mut nav_actions);
                            }
                            Route::Top(TopTab::Settings) => {
                                show_settings(
                                    ui,
                                    &pal,
                                    &tr,
                                    &mut self.prefs,
                                    self.perms,
                                    &mut nav_actions,
                                );
                            }
                            Route::LargeFiles(_) => {
                                self.tools.show_large(
                                    ui,
                                    &pal,
                                    &tr,
                                    self.perms,
                                    &self.rutas,
                                    &self.trash,
                                    &mut self.img_cache,
                                    &mut nav_actions,
                                );
                            }
                            Route::Duplicates => {
                                self.tools.show_duplicates(
                                    ui,
                                    &pal,
                                    &tr,
                                    self.perms,
                                    &self.rutas,
                                    &self.trash,
                                    &mut self.img_cache,
                                    &mut nav_actions,
                                );
                            }
                            Route::SimilarPhotos => {
                                self.tools.show_similar(
                                    ui,
                                    &pal,
                                    &tr,
                                    &self.rutas,
                                    &self.trash,
                                    &mut self.img_cache,
                                    &mut nav_actions,
                                );
                            }
                            Route::Whatsapp => {
                                self.tools.show_whatsapp(
                                    ui,
                                    &pal,
                                    &tr,
                                    self.perms,
                                    &self.rutas,
                                    &self.trash,
                                    &mut self.img_cache,
                                    &mut nav_actions,
                                );
                            }
                            Route::Apps => {
                                self.tools.show_apps(
                                    ui,
                                    &pal,
                                    &tr,
                                    &mut self.img_cache,
                                    &mut nav_actions,
                                );
                            }
                            Route::Trash => {
                                self.tools.show_trash(
                                    ui,
                                    &pal,
                                    &tr,
                                    &self.rutas,
                                    &self.trash,
                                    &mut nav_actions,
                                );
                            }
                            Route::Recover => {
                                self.tools.show_recover(
                                    ui,
                                    &pal,
                                    &tr,
                                    &self.rutas,
                                    &mut self.img_cache,
                                    &mut nav_actions,
                                );
                            }
                            Route::Shredder => {
                                self.tools.show_shredder(
                                    ui,
                                    &pal,
                                    &tr,
                                    &self.rutas,
                                    &mut self.img_cache,
                                    &mut nav_actions,
                                );
                            }
                            Route::Permissions => {
                                show_permissions(
                                    ui,
                                    &pal,
                                    &tr,
                                    self.perms,
                                    &mut self.prefs,
                                    &mut nav_actions,
                                );
                            }
                            Route::TransferSend => {
                                self.transfer.show_send(ui, &pal, &tr, &mut nav_actions);
                            }
                            Route::TransferReceive => {
                                self.transfer.show_receive(ui, &pal, &tr, &mut nav_actions);
                            }
                        }
                    },
                );
            });

        // Toast flotante (Snackbar estilo Alan)
        let now = ctx.input(|i| i.time);
        if let Some((msg, until)) = &self.toast {
            if now < *until {
                egui::Area::new(ui.make_persistent_id("snackbar_toast"))
                    .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -(safe_bottom + 78.0)])
                    .show(&ctx, |ui| {
                        egui::Frame::new()
                            .fill(pal.surface_highest)
                            .stroke(Stroke::new(1.0, pal.primary))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::symmetric(14, 9))
                            .show(ui, |ui| {
                                ui.label(RichText::new(msg).size(13.0).strong().color(pal.text));
                            });
                    });
                ctx.request_repaint();
            } else {
                self.toast = None;
            }
        }

        for act in nav_actions {
            match act {
                UiNav::Go(r) => {
                    if matches!(self.current_route, Route::Permissions) && !self.prefs.intro_done {
                        self.prefs.intro_done = true;
                        save_prefs(&self.prefs);
                    }
                    self.navigate(&ctx, r);
                }
                UiNav::Back => self.go_back(),
                UiNav::OpenFilesAt(dir) => {
                    self.files.navigate_to(dir);
                    self.navigate(&ctx, Route::Top(TopTab::Files));
                }
                UiNav::Toast(msg) => {
                    self.toast = Some((msg, now + 3.0));
                }
                UiNav::RefreshStorage => {
                    self.home.refresh(&ctx);
                }
            }
        }
    }
}

fn tab_icon(tab: TopTab) -> CasillaIcon {
    match tab {
        TopTab::Home => CasillaIcon::Home,
        TopTab::Files => CasillaIcon::Folder,
        TopTab::Clean => CasillaIcon::Clean,
        TopTab::Transfer => CasillaIcon::Swap,
        TopTab::Settings => CasillaIcon::Settings,
    }
}

fn tab_label<'a>(tr: &'a Tr, tab: TopTab) -> &'a str {
    match tab {
        TopTab::Home => tr.nav_home(),
        TopTab::Files => tr.nav_files(),
        TopTab::Clean => tr.nav_clean(),
        TopTab::Transfer => tr.nav_transfer(),
        TopTab::Settings => tr.nav_settings(),
    }
}

fn pill_nav_item(
    ui: &mut egui::Ui,
    pal: &Palette,
    tr: &Tr,
    tab: TopTab,
    selected: bool,
) -> bool {
    let fill = if selected {
        pal.primary_container
    } else {
        egui::Color32::TRANSPARENT
    };
    let ink = if selected {
        pal.on_primary_container
    } else {
        pal.text_muted
    };
    let resp = egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(22))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                draw_vector_icon(ui.painter(), icon_r.center(), 18.0, ink, tab_icon(tab));
                if tab == TopTab::Transfer && !selected {
                    ui.painter().circle_filled(
                        egui::Pos2::new(icon_r.right(), icon_r.top() + 2.0),
                        3.5,
                        pal.tertiary,
                    );
                }
                if selected {
                    ui.label(
                        RichText::new(tab_label(tr, tab))
                            .font(heading_font(12.5))
                            .strong()
                            .color(ink),
                    );
                }
            });
        })
        .response;
    resp.interact(Sense::click()).clicked()
}

fn rail_tab_item(
    ui: &mut egui::Ui,
    pal: &Palette,
    tr: &Tr,
    tab: TopTab,
    selected: bool,
) -> bool {
    let fill = if selected {
        pal.primary_container
    } else {
        egui::Color32::TRANSPARENT
    };
    let ink = if selected {
        pal.on_primary_container
    } else {
        pal.text_muted
    };
    let resp = egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(8, 8))
        .show(ui, |ui| {
            ui.set_width(70.0);
            ui.vertical_centered(|ui| {
                let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                draw_vector_icon(ui.painter(), icon_r.center(), 19.0, ink, tab_icon(tab));
                ui.add_space(2.0);
                ui.label(
                    RichText::new(tab_label(tr, tab))
                        .size(11.0)
                        .strong()
                        .color(ink),
                );
            });
        })
        .response;
    resp.interact(Sense::click()).clicked()
}
