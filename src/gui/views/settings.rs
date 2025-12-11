use egui::{self, RichText};
use crate::app::ProxmoxApp;
use crate::theme::{self, Colors};

pub fn show(ui: &mut egui::Ui, app: &mut ProxmoxApp) {
    ui.heading(RichText::new("Settings").color(Colors::TEXT_PRIMARY));
    ui.add_space(16.0);

    // Connection settings
    theme::section_header(ui, "Connection");

    theme::card_frame(ui, |ui| {
        if let Some(ref config) = app.config {
            detail_row(ui, "Server", &config.server.host);
            detail_row(ui, "Username", &config.server.username);
            detail_row(ui, "Realm", &config.server.realm);
            detail_row(ui, "SSL Verify", if config.server.verify_ssl { "Yes" } else { "No" });

            ui.add_space(8.0);

            if ui.button("🔗 Reconnect").clicked() {
                app.dialogs.show_login = true;
            }
        } else {
            ui.label(RichText::new("No configuration loaded").color(Colors::TEXT_MUTED));

            if theme::accent_button(ui, "⚙ Configure").clicked() {
                app.dialogs.show_login = true;
            }
        }
    });

    ui.add_space(16.0);

    // Default settings
    theme::section_header(ui, "Defaults");

    theme::card_frame(ui, |ui| {
        if let Some(ref config) = app.config {
            if let Some(ref storage) = config.defaults.storage {
                detail_row(ui, "Storage", storage);
            }
            if let Some(ref bridge) = config.defaults.bridge {
                detail_row(ui, "Bridge", bridge);
            }
            if let Some(vlan) = config.defaults.vlan {
                detail_row(ui, "VLAN", &vlan.to_string());
            }
            if let Some(ref user) = config.defaults.ci_user {
                detail_row(ui, "Cloud-Init User", user);
            }
            if let Some(ref dns) = config.defaults.dns_servers {
                detail_row(ui, "DNS Servers", &dns.join(", "));
            }
        } else {
            ui.label(RichText::new("Configure defaults in ~/.config/proxmox-manager/config.toml").color(Colors::TEXT_MUTED));
        }
    });

    ui.add_space(16.0);

    // About
    theme::section_header(ui, "About");

    theme::card_frame(ui, |ui| {
        ui.label(RichText::new("Proxmox Manager").color(Colors::ACCENT).strong());
        ui.label(RichText::new("Version 0.1.0").color(Colors::TEXT_SECONDARY));
        ui.add_space(4.0);
        ui.label(RichText::new("A GUI & CLI tool for managing Proxmox VE servers").color(Colors::TEXT_MUTED));
        ui.add_space(8.0);
        ui.label(RichText::new("CLI: pvm --help").color(Colors::TEXT_MUTED).monospace().small());
    });
}

fn detail_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{}:", label)).color(Colors::TEXT_SECONDARY));
        ui.add_space(8.0);
        ui.label(RichText::new(value).color(Colors::TEXT_PRIMARY));
    });
    ui.add_space(2.0);
}
