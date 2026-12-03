use std::path::PathBuf;

use egui::{CornerRadius, Margin, RichText, Stroke};

use crate::i18n::Tr;
use crate::platform::drives::DriveInfo;
use crate::theme::{Palette, draw_bar, draw_pill, usage_color};
use crate::ui::AppCommand;
use crate::utils::format_bytes;

pub fn show_overview(
    ui: &mut egui::Ui,
    drives: &[DriveInfo],
    home_dir: &PathBuf,
    tr: &Tr,
    palette: Palette,
    cmds: &mut Vec<AppCommand>,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.add_space(4.0);

        // Quick 1-Click style hero banner (Glary Utilities Overview inspired)
        egui::Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(tr.quick_actions())
                                .size(17.0)
                                .strong()
                                .color(palette.text),
                        );
                        ui.label(
                            RichText::new(tr.app_subtitle())
                                .size(12.5)
                                .color(palette.text_muted),
                        );
                    });
                    ui.add_space(16.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "  {} ({})  ",
                                    tr.tab_analyzer(),
                                    home_dir.file_name().and_then(|n| n.to_str()).unwrap_or("~")
                                ))
                                .strong()
                                .color(egui::Color32::WHITE),
                            )
                            .fill(palette.accent)
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        cmds.push(AppCommand::SwitchToAnalyzerAndScan(home_dir.clone()));
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("  {}  ", tr.tab_cleaner()))
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(palette.success)
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        cmds.push(AppCommand::SwitchToCleanerAndScan);
                    }
                    if ui
                        .add(
                            egui::Button::new(format!("  {}  ", tr.tab_duplicates()))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        cmds.push(AppCommand::SwitchToDuplicatesAndScan(home_dir.clone()));
                    }
                    if ui
                        .add(
                            egui::Button::new(format!("  {}  ", tr.tab_empty()))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        cmds.push(AppCommand::SwitchToEmptyAndScan(home_dir.clone()));
                    }
                });
            });

        ui.add_space(12.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tr.drives_title())
                    .size(15.5)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(8.0);
            if ui.button(tr.analyze_folder()).clicked()
                && let Some(folder) = crate::platform::actions::pick_folder()
            {
                cmds.push(AppCommand::SwitchToAnalyzerAndScan(folder));
            }
        });

        ui.add_space(6.0);

        let avail_w = ui.available_width();
        let card_w = if avail_w > 780.0 {
            (avail_w - 24.0) / 2.0
        } else {
            avail_w - 4.0
        };

        // Render drives in responsive 2-col or 1-col grid
        for chunk in drives.chunks(if avail_w > 780.0 { 2 } else { 1 }) {
            ui.horizontal(|ui| {
                for drive in chunk {
                    egui::Frame::new()
                        .fill(palette.surface)
                        .stroke(Stroke::new(1.0, palette.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_width((card_w - 28.0).max(200.0));
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&drive.name)
                                        .size(14.5)
                                        .strong()
                                        .color(palette.text),
                                );
                                if drive.is_cloud_or_virtual {
                                    draw_pill(
                                        ui,
                                        "CLOUD / NET",
                                        palette.accent_soft,
                                        palette.accent,
                                    );
                                } else if drive.is_removable {
                                    draw_pill(
                                        ui,
                                        "USB / EXT",
                                        palette.surface_alt,
                                        palette.warning,
                                    );
                                }
                            });

                            ui.label(
                                RichText::new(format!(
                                    "{}  |  FS: {}",
                                    drive.mount_point.display(),
                                    drive.fs_type
                                ))
                                .size(11.5)
                                .color(palette.text_muted),
                            );

                            ui.add_space(6.0);
                            let frac = drive.used_fraction();
                            let bar_w = ui.available_width().max(120.0);
                            if drive.total_bytes > 0 {
                                let label = format!(
                                    "{:.0}%  ({} / {})",
                                    frac * 100.0,
                                    format_bytes(drive.used_bytes()),
                                    format_bytes(drive.total_bytes)
                                );
                                draw_bar(
                                    ui,
                                    frac,
                                    bar_w,
                                    18.0,
                                    usage_color(frac, palette),
                                    palette,
                                    Some(&label),
                                );
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{}: {}",
                                            match tr.lang {
                                                crate::i18n::Lang::Es => "Libre",
                                                crate::i18n::Lang::En => "Free",
                                            },
                                            format_bytes(drive.available_bytes)
                                        ))
                                        .size(12.0)
                                        .strong()
                                        .color(palette.success),
                                    );
                                });
                            }
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if ui.button(tr.tab_analyzer()).clicked() {
                                    cmds.push(AppCommand::SwitchToAnalyzerAndScan(
                                        drive.mount_point.clone(),
                                    ));
                                }
                                if ui.button(tr.tab_duplicates()).clicked() {
                                    cmds.push(AppCommand::SwitchToDuplicatesAndScan(
                                        drive.mount_point.clone(),
                                    ));
                                }
                            });
                        });
                }
            });
            ui.add_space(8.0);
        }
    });
}
