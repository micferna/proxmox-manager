use egui::{self, RichText};
use crate::app::ProxmoxApp;
use crate::theme::{self, Colors};
use proxmox_manager::models::VmStatus;

pub fn show(ui: &mut egui::Ui, app: &mut ProxmoxApp) {
    ui.heading(RichText::new("Dashboard").color(Colors::TEXT_PRIMARY));
    ui.add_space(16.0);

    if !app.connected {
        show_not_connected(ui, app);
        return;
    }

    // Stats cards - count VMs and templates separately
    let templates = app.vms.iter().filter(|v| v.template).count();
    let total_vms = app.vms.iter().filter(|v| !v.template).count();  // Only real VMs
    let running = app.vms.iter().filter(|v| v.status == VmStatus::Running && !v.template).count();
    let stopped = app.vms.iter().filter(|v| v.status == VmStatus::Stopped && !v.template).count();

    ui.horizontal(|ui| {
        stat_card(ui, "Total VMs", &total_vms.to_string(), "🖥", Colors::INFO);
        ui.add_space(16.0);
        stat_card(ui, "Running", &running.to_string(), "▶", Colors::SUCCESS);
        ui.add_space(16.0);
        stat_card(ui, "Stopped", &stopped.to_string(), "⏹", Colors::ERROR);
        ui.add_space(16.0);
        stat_card(ui, "Templates", &templates.to_string(), "📋", Colors::VM_TEMPLATE);
    });

    ui.add_space(24.0);

    // Collect VM data for display (exclude templates from "Recent VMs")
    // Sort by: running first, then by vmid (higher = more recent)
    let mut recent_vms: Vec<_> = app.vms.iter()
        .filter(|vm| !vm.template)  // Only real VMs, not templates
        .collect::<Vec<_>>();

    // Sort: running VMs first, then by vmid descending (newer VMs first)
    recent_vms.sort_by(|a, b| {
        let a_running = a.status == VmStatus::Running;
        let b_running = b.status == VmStatus::Running;
        match (a_running, b_running) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => b.vmid.cmp(&a.vmid),  // Higher vmid = more recent
        }
    });

    let recent_vms: Vec<_> = recent_vms.iter().take(8).map(|vm| {
        (vm.vmid, vm.name.clone(), vm.node.clone(), vm.status.clone(), vm.template)
    }).collect();

    let running_vms: Vec<_> = app.vms.iter()
        .filter(|v| v.status == VmStatus::Running && !v.template)  // Exclude templates
        .take(5)
        .map(|vm| (vm.vmid, vm.name.clone()))
        .collect();

    // Track actions
    let mut action_start: Option<u32> = None;
    let mut action_stop: Option<u32> = None;
    let mut action_reboot: Option<u32> = None;
    let mut show_clone = false;
    let mut show_create = false;
    let mut do_refresh = false;

    // Two columns layout
    ui.columns(2, |columns| {
        // Left column - Recent VMs
        columns[0].vertical(|ui| {
            theme::section_header(ui, "Recent VMs");

            for (vmid, name, node, status, is_template) in &recent_vms {
                theme::card_frame(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (color, status_text) = match status {
                            VmStatus::Running => (Colors::VM_RUNNING, "Running"),
                            VmStatus::Stopped => (Colors::VM_STOPPED, "Stopped"),
                            VmStatus::Paused => (Colors::VM_PAUSED, "Paused"),
                            VmStatus::Unknown => (Colors::TEXT_MUTED, "Unknown"),
                        };
                        theme::status_dot(ui, color, status_text);

                        ui.add_space(8.0);

                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{}", vmid))
                                        .color(Colors::ACCENT)
                                        .strong(),
                                );
                                ui.label(
                                    RichText::new(name.as_deref().unwrap_or("-"))
                                        .color(Colors::TEXT_PRIMARY),
                                );

                                if *is_template {
                                    ui.label(
                                        RichText::new("[Template]")
                                            .color(Colors::VM_TEMPLATE)
                                            .small(),
                                    );
                                }
                            });
                            ui.label(
                                RichText::new(node)
                                    .color(Colors::TEXT_MUTED)
                                    .small(),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if *status == VmStatus::Running {
                                if ui.small_button("⏹").on_hover_text("Stop").clicked() {
                                    action_stop = Some(*vmid);
                                }
                            } else if !*is_template {
                                if ui.small_button("▶").on_hover_text("Start").clicked() {
                                    action_start = Some(*vmid);
                                }
                            }
                        });
                    });
                });
                ui.add_space(4.0);
            }
        });

        // Right column - Quick Actions
        columns[1].vertical(|ui| {
            theme::section_header(ui, "Quick Actions");

            theme::card_frame(ui, |ui| {
                ui.vertical(|ui| {
                    if theme::accent_button(ui, "🔄 Refresh VMs").clicked() {
                        do_refresh = true;
                    }

                    ui.add_space(8.0);

                    if ui.button("➕ Create New VM").clicked() {
                        show_create = true;
                    }

                    ui.add_space(8.0);

                    if ui.button("📋 Clone from Template").clicked() {
                        show_clone = true;
                    }
                });
            });

            ui.add_space(16.0);

            theme::section_header(ui, "Running VMs");

            if running_vms.is_empty() {
                ui.label(RichText::new("No running VMs").color(Colors::TEXT_MUTED));
            } else {
                for (vmid, name) in &running_vms {
                    ui.horizontal(|ui| {
                        theme::status_dot(ui, Colors::VM_RUNNING, "Running");
                        ui.label(
                            RichText::new(format!("{} - {}",
                                vmid,
                                name.as_deref().unwrap_or("-")
                            )).color(Colors::TEXT_PRIMARY)
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("🔄").on_hover_text("Reboot").clicked() {
                                action_reboot = Some(*vmid);
                            }
                            if ui.small_button("⏹").on_hover_text("Stop").clicked() {
                                action_stop = Some(*vmid);
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            }
        });
    });

    // Process actions after UI
    if let Some(vmid) = action_start {
        app.start_vm(vmid);
    }
    if let Some(vmid) = action_stop {
        app.stop_vm(vmid, false);
    }
    if let Some(vmid) = action_reboot {
        app.reboot_vm(vmid);
    }
    if do_refresh {
        app.refresh_vms();
    }
    if show_clone {
        app.dialogs.show_clone = true;
    }
    if show_create {
        app.dialogs.show_create_vm = true;
    }
}

fn show_not_connected(ui: &mut egui::Ui, app: &mut ProxmoxApp) {
    let mut show_login = false;

    ui.vertical_centered(|ui| {
        ui.add_space(100.0);

        ui.label(
            RichText::new("⬡")
                .size(80.0)
                .color(Colors::ACCENT),
        );

        ui.add_space(20.0);

        ui.label(
            RichText::new("Welcome to Proxmox Manager")
                .size(28.0)
                .color(Colors::TEXT_PRIMARY)
                .strong(),
        );

        ui.add_space(10.0);

        ui.label(
            RichText::new("Connect to your Proxmox server to get started")
                .size(16.0)
                .color(Colors::TEXT_SECONDARY),
        );

        ui.add_space(30.0);

        if theme::accent_button(ui, "🔗 Connect to Server").clicked() {
            show_login = true;
        }
    });

    if show_login {
        app.dialogs.show_login = true;
    }
}

fn stat_card(ui: &mut egui::Ui, title: &str, value: &str, icon: &str, color: egui::Color32) {
    egui::Frame::none()
        .fill(Colors::BG_MEDIUM)
        .rounding(egui::Rounding::same(8.0))
        .stroke(egui::Stroke::new(1.0, Colors::BORDER))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_min_width(150.0);

            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon).size(24.0).color(color));
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(value)
                            .size(32.0)
                            .color(Colors::TEXT_PRIMARY)
                            .strong(),
                    );
                });

                ui.label(
                    RichText::new(title)
                        .color(Colors::TEXT_SECONDARY)
                        .size(14.0),
                );
            });
        });
}
