use egui::{self, RichText};
use crate::app::ProxmoxApp;
use crate::theme::{self, Colors};

// Column widths for consistent alignment
const COL_NAME: f32 = 120.0;
const COL_TYPE: f32 = 80.0;
const COL_CONTENT: f32 = 140.0;
const COL_USAGE: f32 = 130.0;
const COL_TOTAL: f32 = 80.0;
const COL_AVAIL: f32 = 80.0;
const COL_STATUS: f32 = 70.0;

pub fn show(ui: &mut egui::Ui, app: &mut ProxmoxApp) {
    ui.horizontal(|ui| {
        ui.heading(RichText::new("Storage").color(Colors::TEXT_PRIMARY));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if app.loading_storage {
                ui.spinner();
                ui.label(RichText::new("Loading...").color(Colors::TEXT_MUTED));
            } else if app.connected {
                if ui.button("Refresh").clicked() {
                    app.refresh_storage();
                }
            }
        });
    });
    ui.add_space(16.0);

    if !app.connected {
        ui.label(RichText::new("Connect to a server to view storage").color(Colors::TEXT_MUTED));
        return;
    }

    if app.storages.is_empty() && !app.loading_storage {
        theme::card_frame(ui, |ui| {
            ui.label(RichText::new("No storage found").color(Colors::TEXT_SECONDARY));
            ui.add_space(8.0);
            ui.label(RichText::new("Click Refresh to load storage data").color(Colors::TEXT_MUTED).small());
        });
        return;
    }

    // Summary cards
    ui.horizontal(|ui| {
        let total_storage = app.storages.len();
        let active_storage = app.storages.iter()
            .filter(|s| s.active.unwrap_or(0) == 1)
            .count();
        let total_space: u64 = app.storages.iter()
            .filter_map(|s| s.total)
            .sum();
        let used_space: u64 = app.storages.iter()
            .filter_map(|s| s.used)
            .sum();

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Total Storages").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(total_storage.to_string()).color(Colors::ACCENT).size(24.0).strong());
        });

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Active").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(active_storage.to_string()).color(Colors::SUCCESS).size(24.0).strong());
        });

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Total Space").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(format_bytes(total_space)).color(Colors::INFO).size(24.0).strong());
        });

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Used").color(Colors::TEXT_SECONDARY).small());
            let usage_percent = if total_space > 0 {
                (used_space as f64 / total_space as f64) * 100.0
            } else {
                0.0
            };
            let color = if usage_percent > 90.0 {
                Colors::ERROR
            } else if usage_percent > 75.0 {
                Colors::WARNING
            } else {
                Colors::SUCCESS
            };
            ui.label(RichText::new(format!("{:.1}%", usage_percent)).color(color).size(24.0).strong());
        });
    });

    ui.add_space(16.0);

    // Storage table
    theme::card_frame(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            // Header
            egui::Frame::none()
                .fill(Colors::BG_LIGHT)
                .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized([COL_NAME, 18.0], egui::Label::new(
                            RichText::new("Name").color(Colors::TEXT_SECONDARY).strong()
                        ));
                        ui.add_sized([COL_TYPE, 18.0], egui::Label::new(
                            RichText::new("Type").color(Colors::TEXT_SECONDARY).strong()
                        ));
                        ui.add_sized([COL_CONTENT, 18.0], egui::Label::new(
                            RichText::new("Content").color(Colors::TEXT_SECONDARY).strong()
                        ));
                        ui.add_sized([COL_USAGE, 18.0], egui::Label::new(
                            RichText::new("Usage").color(Colors::TEXT_SECONDARY).strong()
                        ));
                        ui.add_sized([COL_TOTAL, 18.0], egui::Label::new(
                            RichText::new("Total").color(Colors::TEXT_SECONDARY).strong()
                        ));
                        ui.add_sized([COL_AVAIL, 18.0], egui::Label::new(
                            RichText::new("Available").color(Colors::TEXT_SECONDARY).strong()
                        ));
                        ui.add_sized([COL_STATUS, 18.0], egui::Label::new(
                            RichText::new("Status").color(Colors::TEXT_SECONDARY).strong()
                        ));
                    });
                });

            ui.add_space(4.0);

            for storage in &app.storages {
                egui::Frame::none()
                    .fill(Colors::BG_MEDIUM)
                    .rounding(egui::Rounding::same(4.0))
                    .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            // Name
                            ui.add_sized([COL_NAME, 18.0], egui::Label::new(
                                RichText::new(&storage.storage).color(Colors::TEXT_PRIMARY).strong()
                            ));

                            // Type
                            let type_color = match storage.storage_type.as_str() {
                                "lvmthin" | "lvm" => Colors::INFO,
                                "dir" => Colors::SUCCESS,
                                "nfs" | "cifs" => Colors::WARNING,
                                "zfspool" | "zfs" => Colors::ACCENT,
                                _ => Colors::TEXT_SECONDARY,
                            };
                            ui.add_sized([COL_TYPE, 18.0], egui::Label::new(
                                RichText::new(&storage.storage_type).color(type_color)
                            ));

                            // Content types
                            let content = storage.content.as_deref().unwrap_or("-");
                            let content_display = if content.len() > 18 {
                                format!("{}...", &content[..15])
                            } else {
                                content.to_string()
                            };
                            let content_response = ui.add_sized([COL_CONTENT, 18.0], egui::Label::new(
                                RichText::new(&content_display).color(Colors::TEXT_SECONDARY).small()
                            ));
                            if content.len() > 18 {
                                content_response.on_hover_text(content);
                            }

                            // Usage bar
                            let usage = storage.used_fraction.unwrap_or(0.0);
                            let bar_color = if usage > 0.9 {
                                Colors::ERROR
                            } else if usage > 0.75 {
                                Colors::WARNING
                            } else {
                                Colors::SUCCESS
                            };

                            let (rect, _response) = ui.allocate_exact_size(egui::vec2(COL_USAGE, 16.0), egui::Sense::hover());
                            if ui.is_rect_visible(rect) {
                                ui.painter().rect_filled(rect, 4.0, Colors::BG_DARK);
                                let fill_width = rect.width() * usage as f32;
                                let fill_rect = egui::Rect::from_min_size(
                                    rect.min,
                                    egui::vec2(fill_width, rect.height())
                                );
                                ui.painter().rect_filled(fill_rect, 4.0, bar_color);
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    format!("{:.1}%", usage * 100.0),
                                    egui::FontId::proportional(11.0),
                                    Colors::TEXT_PRIMARY
                                );
                            }

                            // Total
                            ui.add_sized([COL_TOTAL, 18.0], egui::Label::new(
                                RichText::new(storage.total_human()).color(Colors::TEXT_PRIMARY)
                            ));

                            // Available
                            ui.add_sized([COL_AVAIL, 18.0], egui::Label::new(
                                RichText::new(storage.avail_human()).color(Colors::TEXT_SECONDARY)
                            ));

                            // Status
                            let (status_text, status_color) = if storage.active.unwrap_or(0) == 1 {
                                ("Active", Colors::SUCCESS)
                            } else {
                                ("Inactive", Colors::TEXT_MUTED)
                            };

                            ui.add_sized([COL_STATUS, 18.0], |ui: &mut egui::Ui| {
                                ui.horizontal(|ui| {
                                    theme::status_dot(ui, status_color, status_text);
                                    ui.label(RichText::new(status_text).color(status_color).small());
                                });
                                ui.response()
                            });
                        });
                    });

                ui.add_space(2.0);
            }
        });
    });
}

fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    const TB: u64 = GB * 1024;

    if bytes >= TB {
        format!("{:.1} TB", bytes as f64 / TB as f64)
    } else if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}
