use egui::{self, RichText};
use poll_promise::Promise;

use crate::app::{ProxmoxApp, NotificationLevel};
use crate::theme::{self, Colors};
use proxmox_manager::models::{CloneOptions, VmStatus};

pub fn show(ctx: &egui::Context, app: &mut ProxmoxApp) {
    egui::Window::new("Clone VM")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([450.0, 0.0])
        .frame(
            egui::Frame::none()
                .fill(Colors::BG_MEDIUM)
                .rounding(egui::Rounding::same(12.0))
                .stroke(egui::Stroke::new(1.0, Colors::BORDER))
                .inner_margin(egui::Margin::same(24.0)),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new("📋 Clone Virtual Machine")
                    .size(18.0)
                    .color(Colors::TEXT_PRIMARY)
                    .strong(),
            );

            ui.add_space(16.0);

            // Source VM selection
            ui.label(RichText::new("Source VM/Template").color(Colors::TEXT_SECONDARY));

            let source_vms: Vec<_> = app.vms.iter()
                .filter(|vm| vm.template || vm.status == VmStatus::Stopped)
                .collect();

            let selected_name = source_vms
                .iter()
                .find(|vm| vm.vmid == app.clone_form.source_vmid)
                .map(|vm| format!("{} - {}", vm.vmid, vm.name.as_deref().unwrap_or("-")))
                .unwrap_or_else(|| "Select source...".to_string());

            egui::ComboBox::from_id_salt("source_vm")
                .selected_text(selected_name)
                .width(ui.available_width() - 8.0)
                .show_ui(ui, |ui| {
                    for vm in &source_vms {
                        let label = format!(
                            "{} - {} {}",
                            vm.vmid,
                            vm.name.as_deref().unwrap_or("-"),
                            if vm.template { "[Template]" } else { "" }
                        );
                        if ui.selectable_label(
                            app.clone_form.source_vmid == vm.vmid,
                            label
                        ).clicked() {
                            app.clone_form.source_vmid = vm.vmid;
                            app.clone_form.name = format!("{}-clone",
                                vm.name.as_deref().unwrap_or(&format!("vm-{}", vm.vmid))
                            );
                        }
                    }
                });

            ui.add_space(12.0);

            // Target VMID
            ui.label(RichText::new("New VM ID (optional, auto-generated if empty)").color(Colors::TEXT_SECONDARY));
            ui.add_sized(
                [ui.available_width(), 28.0],
                egui::TextEdit::singleline(&mut app.clone_form.target_vmid)
                    .hint_text("Leave empty for auto"),
            );

            ui.add_space(8.0);

            // Name
            ui.label(RichText::new("New VM Name").color(Colors::TEXT_SECONDARY));
            ui.add_sized(
                [ui.available_width(), 28.0],
                egui::TextEdit::singleline(&mut app.clone_form.name),
            );

            ui.add_space(8.0);

            // Clone options
            ui.checkbox(
                &mut app.clone_form.full_clone,
                RichText::new("Full Clone (independent disk copy)").color(Colors::TEXT_PRIMARY),
            );

            ui.add_space(4.0);

            // Target storage (only for full clone)
            if app.clone_form.full_clone {
                ui.label(RichText::new("Target Storage").color(Colors::TEXT_SECONDARY));
                ui.add_sized(
                    [ui.available_width(), 28.0],
                    egui::TextEdit::singleline(&mut app.clone_form.target_storage)
                        .hint_text("local-lvm"),
                );
                ui.add_space(8.0);
            }

            ui.checkbox(
                &mut app.clone_form.configure_cloud_init,
                RichText::new("Configure Cloud-Init after clone").color(Colors::TEXT_PRIMARY),
            );

            ui.add_space(16.0);

            // Buttons
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    app.dialogs.show_clone = false;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::accent_button(ui, "Clone").clicked() {
                        perform_clone(app);
                    }
                });
            });
        });
}

fn perform_clone(app: &mut ProxmoxApp) {
    if app.clone_form.source_vmid == 0 {
        app.add_notification("Please select a source VM", NotificationLevel::Error);
        return;
    }

    if app.clone_form.name.is_empty() {
        app.add_notification("Please enter a name for the new VM", NotificationLevel::Error);
        return;
    }

    let source_vmid = app.clone_form.source_vmid;
    let target_vmid = app.clone_form.target_vmid.parse().ok();
    let name = app.clone_form.name.clone();
    let full_clone = app.clone_form.full_clone;
    let storage = if full_clone && !app.clone_form.target_storage.is_empty() {
        Some(app.clone_form.target_storage.clone())
    } else {
        None
    };

    // Find source VM node
    let node = match app.vms.iter().find(|v| v.vmid == source_vmid) {
        Some(vm) => vm.node.clone(),
        None => {
            app.add_notification("Source VM not found", NotificationLevel::Error);
            return;
        }
    };

    if let Some(ref client) = app.client {
        let client = client.clone();
        let runtime = app.runtime.clone();

        let options = CloneOptions {
            source_vmid,
            target_vmid,
            name: Some(name.clone()),
            description: None,
            full_clone,
            target_node: None,
            target_storage: storage,
            pool: None,
            format: None,
        };

        app.set_status(&format!("Cloning VM {}...", source_vmid));
        app.dialogs.show_clone = false;

        app.action_promise = Some(Promise::spawn_thread("clone_vm", move || {
            runtime.block_on(async {
                client
                    .clone_vm(&node, source_vmid, &options)
                    .await
                    .map(|_| format!("Clone of {} started: {}", source_vmid, name))
                    .map_err(|e| e.to_string())
            })
        }));

        // Open cloud-init dialog after clone if requested
        if app.clone_form.configure_cloud_init {
            if let Some(vmid) = target_vmid {
                app.cloud_init_form.vmid = vmid;
                // Will show after action completes
            }
        }

        // Reset form
        app.clone_form.target_vmid.clear();
        app.clone_form.name.clear();
        app.clone_form.target_storage.clear();
    }
}
