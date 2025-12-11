use egui::{self, RichText};
use poll_promise::Promise;
use std::collections::HashMap;

use crate::app::{ProxmoxApp, NotificationLevel};
use crate::theme::{self, Colors};
use proxmox_manager::models::{CloudInitConfig, IpConfiguration};

pub fn show(ctx: &egui::Context, app: &mut ProxmoxApp) {
    egui::Window::new("Cloud-Init Configuration")
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_size([500.0, 600.0])
        .frame(
            egui::Frame::none()
                .fill(Colors::BG_MEDIUM)
                .rounding(egui::Rounding::same(12.0))
                .stroke(egui::Stroke::new(1.0, Colors::BORDER))
                .inner_margin(egui::Margin::same(24.0)),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!("☁ Cloud-Init for VM {}", app.cloud_init_form.vmid))
                    .size(18.0)
                    .color(Colors::TEXT_PRIMARY)
                    .strong(),
            );

            ui.add_space(16.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .max_height(450.0)
                .show(ui, |ui| {
                    // User settings
                    theme::section_header(ui, "User Settings");

                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Username").color(Colors::TEXT_SECONDARY));
                            ui.add_sized(
                                [200.0, 28.0],
                                egui::TextEdit::singleline(&mut app.cloud_init_form.user)
                                    .hint_text("admin"),
                            );
                        });

                        ui.vertical(|ui| {
                            ui.label(RichText::new("Password (optional)").color(Colors::TEXT_SECONDARY));
                            ui.add_sized(
                                [200.0, 28.0],
                                egui::TextEdit::singleline(&mut app.cloud_init_form.password)
                                    .password(true),
                            );
                        });
                    });

                    ui.add_space(8.0);

                    ui.label(RichText::new("SSH Public Key").color(Colors::TEXT_SECONDARY));
                    ui.add_sized(
                        [ui.available_width(), 80.0],
                        egui::TextEdit::multiline(&mut app.cloud_init_form.ssh_key)
                            .hint_text("ssh-rsa AAAA... or ssh-ed25519 AAAA...")
                            .font(egui::TextStyle::Monospace),
                    );

                    // Load from file button
                    ui.horizontal(|ui| {
                        if ui.small_button("📂 Load from ~/.ssh/id_rsa.pub").clicked() {
                            if let Some(home) = dirs::home_dir() {
                                let path = home.join(".ssh").join("id_rsa.pub");
                                if let Ok(key) = std::fs::read_to_string(&path) {
                                    app.cloud_init_form.ssh_key = key.trim().to_string();
                                }
                            }
                        }

                        if ui.small_button("📂 Load from ~/.ssh/id_ed25519.pub").clicked() {
                            if let Some(home) = dirs::home_dir() {
                                let path = home.join(".ssh").join("id_ed25519.pub");
                                if let Ok(key) = std::fs::read_to_string(&path) {
                                    app.cloud_init_form.ssh_key = key.trim().to_string();
                                }
                            }
                        }
                    });

                    ui.add_space(12.0);

                    // Network settings
                    theme::section_header(ui, "Network Configuration");

                    ui.checkbox(
                        &mut app.cloud_init_form.use_dhcp,
                        RichText::new("Use DHCP").color(Colors::TEXT_PRIMARY),
                    );

                    if !app.cloud_init_form.use_dhcp {
                        ui.add_space(8.0);

                        // IPv4
                        ui.label(RichText::new("IPv4 Configuration").color(Colors::TEXT_SECONDARY).strong());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("IP Address").color(Colors::TEXT_MUTED).small());
                                ui.add_sized(
                                    [150.0, 28.0],
                                    egui::TextEdit::singleline(&mut app.cloud_init_form.ipv4)
                                        .hint_text("192.168.1.100"),
                                );
                            });

                            ui.vertical(|ui| {
                                ui.label(RichText::new("Netmask (CIDR)").color(Colors::TEXT_MUTED).small());
                                ui.add_sized(
                                    [80.0, 28.0],
                                    egui::TextEdit::singleline(&mut app.cloud_init_form.netmask)
                                        .hint_text("24"),
                                );
                            });

                            ui.vertical(|ui| {
                                ui.label(RichText::new("Gateway").color(Colors::TEXT_MUTED).small());
                                ui.add_sized(
                                    [150.0, 28.0],
                                    egui::TextEdit::singleline(&mut app.cloud_init_form.gateway)
                                        .hint_text("192.168.1.1"),
                                );
                            });
                        });

                        ui.add_space(8.0);

                        // IPv6 (collapsible)
                        ui.collapsing("IPv6 Configuration (optional)", |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("IPv6 Address").color(Colors::TEXT_MUTED).small());
                                    ui.add_sized(
                                        [200.0, 28.0],
                                        egui::TextEdit::singleline(&mut app.cloud_init_form.ipv6)
                                            .hint_text("2001:db8::1"),
                                    );
                                });

                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Prefix").color(Colors::TEXT_MUTED).small());
                                    ui.add_sized(
                                        [60.0, 28.0],
                                        egui::TextEdit::singleline(&mut app.cloud_init_form.prefix6)
                                            .hint_text("64"),
                                    );
                                });

                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Gateway").color(Colors::TEXT_MUTED).small());
                                    ui.add_sized(
                                        [150.0, 28.0],
                                        egui::TextEdit::singleline(&mut app.cloud_init_form.gateway6),
                                    );
                                });
                            });
                        });
                    }

                    ui.add_space(12.0);

                    // DNS settings
                    theme::section_header(ui, "DNS Configuration");

                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("DNS Servers (space separated)").color(Colors::TEXT_SECONDARY));
                            ui.add_sized(
                                [250.0, 28.0],
                                egui::TextEdit::singleline(&mut app.cloud_init_form.dns)
                                    .hint_text("1.1.1.1 8.8.8.8"),
                            );
                        });

                        ui.vertical(|ui| {
                            ui.label(RichText::new("Search Domain").color(Colors::TEXT_SECONDARY));
                            ui.add_sized(
                                [180.0, 28.0],
                                egui::TextEdit::singleline(&mut app.cloud_init_form.search_domain)
                                    .hint_text("local.domain"),
                            );
                        });
                    });
                });

            ui.add_space(16.0);

            // Buttons
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    app.dialogs.show_cloud_init = false;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::accent_button(ui, "Apply").clicked() {
                        apply_cloud_init(app);
                    }

                    if ui.button("Regenerate Drive").clicked() {
                        regenerate_cloud_init(app);
                    }
                });
            });
        });
}

fn apply_cloud_init(app: &mut ProxmoxApp) {
    let vmid = app.cloud_init_form.vmid;

    // Find VM node
    let node = match app.vms.iter().find(|v| v.vmid == vmid) {
        Some(vm) => vm.node.clone(),
        None => {
            app.add_notification("VM not found", NotificationLevel::Error);
            return;
        }
    };

    // Build cloud-init config
    let mut ci_config = CloudInitConfig::new();

    if !app.cloud_init_form.user.is_empty() {
        ci_config.user = Some(app.cloud_init_form.user.clone());
    }

    if !app.cloud_init_form.password.is_empty() {
        ci_config.password = Some(app.cloud_init_form.password.clone());
    }

    if !app.cloud_init_form.ssh_key.is_empty() {
        ci_config.add_ssh_key(&app.cloud_init_form.ssh_key);
    }

    if !app.cloud_init_form.dns.is_empty() {
        ci_config.nameservers = app.cloud_init_form.dns
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();
    }

    if !app.cloud_init_form.search_domain.is_empty() {
        ci_config.searchdomains.push(app.cloud_init_form.search_domain.clone());
    }

    // IP config
    let ip_config = if app.cloud_init_form.use_dhcp {
        IpConfiguration::dhcp()
    } else {
        let mut config = IpConfiguration::default();

        if !app.cloud_init_form.ipv4.is_empty() {
            let mask = if app.cloud_init_form.netmask.is_empty() {
                "24".to_string()
            } else {
                app.cloud_init_form.netmask.clone()
            };
            config.ipv4 = Some(format!("{}/{}", app.cloud_init_form.ipv4, mask));
        }

        if !app.cloud_init_form.gateway.is_empty() {
            config.gateway4 = Some(app.cloud_init_form.gateway.clone());
        }

        if !app.cloud_init_form.ipv6.is_empty() {
            let prefix = if app.cloud_init_form.prefix6.is_empty() {
                "64".to_string()
            } else {
                app.cloud_init_form.prefix6.clone()
            };
            config.ipv6 = Some(format!("{}/{}", app.cloud_init_form.ipv6, prefix));
        }

        if !app.cloud_init_form.gateway6.is_empty() {
            config.gateway6 = Some(app.cloud_init_form.gateway6.clone());
        }

        config
    };

    ci_config.set_ip_config("0", ip_config);

    if let Some(ref client) = app.client {
        let client = client.clone();
        let runtime = app.runtime.clone();

        app.set_status(&format!("Configuring cloud-init for VM {}...", vmid));
        app.dialogs.show_cloud_init = false;

        app.action_promise = Some(Promise::spawn_thread("cloud_init", move || {
            runtime.block_on(async {
                client
                    .configure_cloud_init(&node, vmid, &ci_config)
                    .await
                    .map(|_| format!("Cloud-init configured for VM {}", vmid))
                    .map_err(|e| e.to_string())
            })
        }));
    }
}

fn regenerate_cloud_init(app: &mut ProxmoxApp) {
    let vmid = app.cloud_init_form.vmid;

    let node = match app.vms.iter().find(|v| v.vmid == vmid) {
        Some(vm) => vm.node.clone(),
        None => {
            app.add_notification("VM not found", NotificationLevel::Error);
            return;
        }
    };

    if let Some(ref client) = app.client {
        let client = client.clone();
        let runtime = app.runtime.clone();

        app.set_status(&format!("Regenerating cloud-init for VM {}...", vmid));

        app.action_promise = Some(Promise::spawn_thread("regen_cloudinit", move || {
            runtime.block_on(async {
                client
                    .regenerate_cloud_init(&node, vmid)
                    .await
                    .map(|_| format!("Cloud-init regenerated for VM {}", vmid))
                    .map_err(|e| e.to_string())
            })
        }));
    }
}
