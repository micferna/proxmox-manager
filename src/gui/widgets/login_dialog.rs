use egui::{self, RichText};
use poll_promise::Promise;

use crate::app::{ProxmoxApp, NotificationLevel};
use crate::theme::{self, Colors};
use proxmox_manager::api::ProxmoxClient;
use proxmox_manager::config::AppConfig;

pub fn show(ctx: &egui::Context, app: &mut ProxmoxApp) {
    egui::Window::new("Connect to Proxmox")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([400.0, 0.0])
        .frame(
            egui::Frame::none()
                .fill(Colors::BG_MEDIUM)
                .rounding(egui::Rounding::same(12.0))
                .stroke(egui::Stroke::new(1.0, Colors::BORDER))
                .inner_margin(egui::Margin::same(24.0)),
        )
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("⬡")
                        .size(48.0)
                        .color(Colors::ACCENT),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Connect to Proxmox Server")
                        .size(18.0)
                        .color(Colors::TEXT_PRIMARY)
                        .strong(),
                );
            });

            ui.add_space(20.0);

            // Error message
            if let Some(ref error) = app.login_form.error {
                egui::Frame::none()
                    .fill(Colors::ERROR.linear_multiply(0.2))
                    .rounding(egui::Rounding::same(4.0))
                    .inner_margin(egui::Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(error).color(Colors::ERROR));
                    });
                ui.add_space(8.0);
            }

            // Host
            ui.label(RichText::new("Server Host").color(Colors::TEXT_SECONDARY));
            ui.add_sized(
                [ui.available_width(), 28.0],
                egui::TextEdit::singleline(&mut app.login_form.host)
                    .hint_text("192.168.1.100:8006"),
            );
            ui.add_space(8.0);

            // Auth method toggle
            ui.horizontal(|ui| {
                ui.selectable_value(&mut app.login_form.use_token, false, "Password");
                ui.selectable_value(&mut app.login_form.use_token, true, "API Token");
            });
            ui.add_space(8.0);

            if app.login_form.use_token {
                // Token auth
                ui.label(RichText::new("Token ID").color(Colors::TEXT_SECONDARY));
                ui.add_sized(
                    [ui.available_width(), 28.0],
                    egui::TextEdit::singleline(&mut app.login_form.token_id)
                        .hint_text("user@pam!token-name"),
                );
                ui.add_space(8.0);

                ui.label(RichText::new("Token Secret").color(Colors::TEXT_SECONDARY));
                ui.add_sized(
                    [ui.available_width(), 28.0],
                    egui::TextEdit::singleline(&mut app.login_form.token_secret)
                        .password(true)
                        .hint_text("xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"),
                );
            } else {
                // Password auth
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Username").color(Colors::TEXT_SECONDARY));
                        ui.add_sized(
                            [180.0, 28.0],
                            egui::TextEdit::singleline(&mut app.login_form.username)
                                .hint_text("root"),
                        );
                    });

                    ui.vertical(|ui| {
                        ui.label(RichText::new("Realm").color(Colors::TEXT_SECONDARY));
                        ui.add_sized(
                            [100.0, 28.0],
                            egui::TextEdit::singleline(&mut app.login_form.realm)
                                .hint_text("pam"),
                        );
                    });
                });
                ui.add_space(8.0);

                ui.label(RichText::new("Password").color(Colors::TEXT_SECONDARY));
                ui.add_sized(
                    [ui.available_width(), 28.0],
                    egui::TextEdit::singleline(&mut app.login_form.password)
                        .password(true),
                );
            }

            ui.add_space(8.0);

            ui.checkbox(
                &mut app.login_form.verify_ssl,
                RichText::new("Verify SSL Certificate").color(Colors::TEXT_SECONDARY),
            );

            ui.add_space(16.0);

            // Buttons
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    app.dialogs.show_login = false;
                    app.login_form.error = None;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::accent_button(ui, "Connect").clicked() {
                        connect(app);
                    }
                });
            });
        });
}

fn connect(app: &mut ProxmoxApp) {
    let host = app.login_form.host.clone();
    let verify_ssl = app.login_form.verify_ssl;

    // Create client
    let client = match ProxmoxClient::new(&host, verify_ssl) {
        Ok(c) => c,
        Err(e) => {
            app.login_form.error = Some(format!("Failed to create client: {}", e));
            return;
        }
    };

    let runtime = app.runtime.clone();

    if app.login_form.use_token {
        // Token auth
        let token_id = app.login_form.token_id.clone();
        let token_secret = app.login_form.token_secret.clone();

        let mut client = client;
        client.login_with_token(&token_id, &token_secret);

        app.client = Some(client);
        app.connected = true;
        app.dialogs.show_login = false;
        app.login_form.error = None;

        // Save config
        let mut config = app.config.clone().unwrap_or_else(|| {
            AppConfig::default_with_host(&host, "")
        });
        config.server.host = host;
        config.server.token_id = Some(token_id);
        config.server.token_secret = Some(token_secret);
        config.server.verify_ssl = verify_ssl;

        if let Err(e) = config.save() {
            app.add_notification(&format!("Failed to save config: {}", e), NotificationLevel::Warning);
        }

        app.config = Some(config);
        app.add_notification("Connected successfully", NotificationLevel::Success);
        app.refresh_all();
    } else {
        // Password auth - need async
        let username = app.login_form.username.clone();
        let password = app.login_form.password.clone();
        let realm = app.login_form.realm.clone();

        let result = runtime.block_on(async {
            let mut client = client;
            client.login(&username, &password, &realm).await?;
            Ok::<_, anyhow::Error>(client)
        });

        match result {
            Ok(client) => {
                app.client = Some(client);
                app.connected = true;
                app.dialogs.show_login = false;
                app.login_form.error = None;
                app.login_form.password.clear();

                // Save config (without password)
                let mut config = app.config.clone().unwrap_or_else(|| {
                    AppConfig::default_with_host(&host, &username)
                });
                config.server.host = host;
                config.server.username = username;
                config.server.realm = realm;
                config.server.verify_ssl = verify_ssl;

                if let Err(e) = config.save() {
                    app.add_notification(&format!("Failed to save config: {}", e), NotificationLevel::Warning);
                }

                app.config = Some(config);
                app.add_notification("Connected successfully", NotificationLevel::Success);
                app.refresh_all();
            }
            Err(e) => {
                app.login_form.error = Some(format!("Authentication failed: {}", e));
            }
        }
    }
}
