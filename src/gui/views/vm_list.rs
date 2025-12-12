use egui::{self, RichText};
use crate::app::{ProxmoxApp, SortColumn, SortDirection, View};
use crate::theme::{self, Colors};
use proxmox_manager::models::VmStatus;

// Column widths for consistent alignment
const COL_STATUS: f32 = 20.0;
const COL_VMID: f32 = 70.0;
const COL_NAME: f32 = 180.0;
const COL_NODE: f32 = 80.0;
const COL_STATE: f32 = 80.0;
const COL_ACTIONS: f32 = 100.0;

pub fn show(ui: &mut egui::Ui, app: &mut ProxmoxApp) {
    // Use current_view to determine if we're in template mode, not filter_templates
    let is_template_view = app.current_view == View::Templates;
    let title = if is_template_view { "Templates" } else { "Virtual Machines" };

    // Track actions
    let mut action_start: Option<u32> = None;
    let mut action_stop: Option<u32> = None;
    let mut action_reboot: Option<u32> = None;
    let mut action_clone: Option<(u32, String)> = None;
    let mut action_cloud_init: Option<u32> = None;
    let mut select_vm: Option<u32> = None;
    let mut show_clone = false;
    let mut show_create = false;
    let mut show_delete = false;
    let mut do_refresh = false;
    let mut toggle_sort: Option<SortColumn> = None;

    ui.horizontal(|ui| {
        ui.heading(RichText::new(title).color(Colors::TEXT_PRIMARY));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !is_template_view {
                if theme::accent_button(ui, "+ Create").clicked() {
                    show_create = true;
                }
                ui.add_space(8.0);
            }

            if ui.button("Clone").clicked() {
                show_clone = true;
            }

            ui.add_space(8.0);

            if ui.button("Refresh").clicked() {
                do_refresh = true;
            }
        });
    });

    ui.add_space(16.0);

    // Collect filtered VMs data
    let search_query = app.search_query.to_lowercase();
    let status_filter = app.status_filter.clone();
    let sort_column = app.sort_column.clone();
    let sort_direction = app.sort_direction.clone();

    let mut filtered_vms: Vec<_> = app.vms.iter()
        .filter(|vm| {
            // For template view, show only templates. For VM view, show only non-templates
            if is_template_view != vm.template {
                return false;
            }

            if !search_query.is_empty() {
                let matches_name = vm.name.as_ref()
                    .map(|n| n.to_lowercase().contains(&search_query))
                    .unwrap_or(false);
                let matches_id = vm.vmid.to_string().contains(&search_query);
                if !matches_name && !matches_id {
                    return false;
                }
            }

            // Status filter
            match status_filter {
                crate::app::StatusFilter::All => {}
                crate::app::StatusFilter::Running => {
                    if vm.status != VmStatus::Running {
                        return false;
                    }
                }
                crate::app::StatusFilter::Stopped => {
                    if vm.status != VmStatus::Stopped {
                        return false;
                    }
                }
            }

            true
        })
        .map(|vm| (vm.vmid, vm.name.clone(), vm.node.clone(), vm.status.clone(), vm.template))
        .collect();

    // Sort by selected column
    filtered_vms.sort_by(|a, b| {
        let cmp = match sort_column {
            SortColumn::Vmid => a.0.cmp(&b.0),
            SortColumn::Name => {
                let a_name = a.1.as_deref().unwrap_or("");
                let b_name = b.1.as_deref().unwrap_or("");
                a_name.to_lowercase().cmp(&b_name.to_lowercase())
            }
            SortColumn::Node => a.2.cmp(&b.2),
            SortColumn::Status => {
                let status_order = |s: &VmStatus| match s {
                    VmStatus::Running => 0,
                    VmStatus::Paused => 1,
                    VmStatus::Stopped => 2,
                    VmStatus::Unknown => 3,
                };
                status_order(&a.3).cmp(&status_order(&b.3))
            }
        };
        match sort_direction {
            SortDirection::Ascending => cmp,
            SortDirection::Descending => cmp.reverse(),
        }
    });

    let selected_vm = app.selected_vm;
    let selected_vm_data = selected_vm.and_then(|vmid| {
        app.vms.iter().find(|v| v.vmid == vmid).map(|vm| {
            (vm.vmid, vm.name.clone(), vm.node.clone(), vm.status.clone(), vm.template, vm.uptime)
        })
    });
    let selected_config = app.selected_vm_config.clone();
    let loading_config = app.loading_config;

    // VM Table and Details panel
    ui.columns(2, |columns| {
        // Left: VM List
        columns[0].vertical(|ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    // Table header - clickable for sorting
                    let current_sort = sort_column.clone();
                    let current_dir = sort_direction.clone();

                    egui::Frame::none()
                        .fill(Colors::BG_LIGHT)
                        .inner_margin(egui::Margin::symmetric(8.0, 8.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_sized([COL_STATUS, 18.0], egui::Label::new(""));

                                // VMID header - clickable
                                let vmid_arrow = if current_sort == SortColumn::Vmid {
                                    if current_dir == SortDirection::Ascending { " ▲" } else { " ▼" }
                                } else { "" };
                                if ui.add_sized([COL_VMID, 18.0], egui::Label::new(
                                    RichText::new(format!("VMID{}", vmid_arrow))
                                        .color(if current_sort == SortColumn::Vmid { Colors::ACCENT } else { Colors::TEXT_SECONDARY })
                                        .strong()
                                ).sense(egui::Sense::click())).clicked() {
                                    toggle_sort = Some(SortColumn::Vmid);
                                }

                                // Name header - clickable
                                let name_arrow = if current_sort == SortColumn::Name {
                                    if current_dir == SortDirection::Ascending { " ▲" } else { " ▼" }
                                } else { "" };
                                if ui.add_sized([COL_NAME, 18.0], egui::Label::new(
                                    RichText::new(format!("Name{}", name_arrow))
                                        .color(if current_sort == SortColumn::Name { Colors::ACCENT } else { Colors::TEXT_SECONDARY })
                                        .strong()
                                ).sense(egui::Sense::click())).clicked() {
                                    toggle_sort = Some(SortColumn::Name);
                                }

                                // Node header - clickable
                                let node_arrow = if current_sort == SortColumn::Node {
                                    if current_dir == SortDirection::Ascending { " ▲" } else { " ▼" }
                                } else { "" };
                                if ui.add_sized([COL_NODE, 18.0], egui::Label::new(
                                    RichText::new(format!("Node{}", node_arrow))
                                        .color(if current_sort == SortColumn::Node { Colors::ACCENT } else { Colors::TEXT_SECONDARY })
                                        .strong()
                                ).sense(egui::Sense::click())).clicked() {
                                    toggle_sort = Some(SortColumn::Node);
                                }

                                // Status header - clickable
                                let status_arrow = if current_sort == SortColumn::Status {
                                    if current_dir == SortDirection::Ascending { " ▲" } else { " ▼" }
                                } else { "" };
                                if ui.add_sized([COL_STATE, 18.0], egui::Label::new(
                                    RichText::new(format!("Status{}", status_arrow))
                                        .color(if current_sort == SortColumn::Status { Colors::ACCENT } else { Colors::TEXT_SECONDARY })
                                        .strong()
                                ).sense(egui::Sense::click())).clicked() {
                                    toggle_sort = Some(SortColumn::Status);
                                }
                            });
                        });

                    ui.add_space(4.0);

                    // Table rows
                    for (vmid, name, node, status, is_template) in &filtered_vms {
                        let is_selected = selected_vm == Some(*vmid);

                        let bg_color = if is_selected {
                            Colors::ACCENT.linear_multiply(0.2)
                        } else {
                            Colors::BG_MEDIUM
                        };

                        let response = egui::Frame::none()
                            .fill(bg_color)
                            .rounding(egui::Rounding::same(4.0))
                            .inner_margin(egui::Margin::symmetric(8.0, 8.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    // Status dot
                                    let (status_color, status_text) = match status {
                                        VmStatus::Running => (Colors::VM_RUNNING, "Running"),
                                        VmStatus::Stopped => (Colors::VM_STOPPED, "Stopped"),
                                        VmStatus::Paused => (Colors::VM_PAUSED, "Paused"),
                                        VmStatus::Unknown => (Colors::TEXT_MUTED, "Unknown"),
                                    };

                                    ui.add_sized([COL_STATUS, 18.0], |ui: &mut egui::Ui| {
                                        theme::status_dot(ui, status_color, status_text);
                                        ui.response()
                                    });

                                    // VMID
                                    ui.add_sized([COL_VMID, 18.0], egui::Label::new(
                                        RichText::new(format!("{}", vmid))
                                            .color(Colors::ACCENT)
                                            .strong()
                                            .monospace()
                                    ));

                                    // Name with template indicator
                                    let display_name = name.as_deref().unwrap_or("-");
                                    let display_name = if display_name.len() > 22 {
                                        format!("{}...", &display_name[..19])
                                    } else {
                                        display_name.to_string()
                                    };

                                    ui.add_sized([COL_NAME, 18.0], egui::Label::new(
                                        RichText::new(if *is_template {
                                            format!("{} [T]", display_name)
                                        } else {
                                            display_name
                                        }).color(if *is_template { Colors::VM_TEMPLATE } else { Colors::TEXT_PRIMARY })
                                    ));

                                    // Node
                                    ui.add_sized([COL_NODE, 18.0], egui::Label::new(
                                        RichText::new(node).color(Colors::TEXT_SECONDARY)
                                    ));

                                    // Status
                                    ui.add_sized([COL_STATE, 18.0], egui::Label::new(
                                        RichText::new(status_text).color(status_color)
                                    ));

                                    // Actions
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("Clone").on_hover_text("Clone").clicked() {
                                            let clone_name = format!("{}-clone",
                                                name.as_deref().unwrap_or(&format!("vm-{}", vmid))
                                            );
                                            action_clone = Some((*vmid, clone_name));
                                        }

                                        if !*is_template {
                                            if *status == VmStatus::Running {
                                                if ui.small_button("Stop").clicked() {
                                                    action_stop = Some(*vmid);
                                                }
                                            } else {
                                                if ui.small_button("Start").clicked() {
                                                    action_start = Some(*vmid);
                                                }
                                            }
                                        }
                                    });
                                });
                            });

                        if response.response.interact(egui::Sense::click()).clicked() {
                            if selected_vm != Some(*vmid) {
                                select_vm = Some(*vmid);
                            }
                        }

                        ui.add_space(2.0);
                    }

                    if filtered_vms.is_empty() {
                        ui.add_space(40.0);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(if is_template_view {
                                "No templates found"
                            } else {
                                "No virtual machines found"
                            }).color(Colors::TEXT_MUTED));
                        });
                    }
                });
        });

        // Right: VM Details
        columns[1].vertical(|ui| {
            if let Some((vmid, name, node, status, is_template, uptime)) = selected_vm_data {
                theme::card_frame(ui, |ui| {
                    // Header
                    ui.horizontal(|ui| {
                        let type_label = if is_template { "Template" } else { "VM" };
                        ui.label(
                            RichText::new(format!("{} {}", type_label, vmid))
                                .size(20.0)
                                .color(Colors::ACCENT)
                                .strong(),
                        );

                        let (status_color, status_text) = match status {
                            VmStatus::Running => (Colors::VM_RUNNING, "Running"),
                            VmStatus::Stopped => (Colors::VM_STOPPED, "Stopped"),
                            VmStatus::Paused => (Colors::VM_PAUSED, "Paused"),
                            VmStatus::Unknown => (Colors::TEXT_MUTED, "Unknown"),
                        };

                        ui.add_space(10.0);
                        theme::status_dot(ui, status_color, status_text);
                        ui.label(RichText::new(status_text).color(status_color));
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Action buttons
                    ui.horizontal(|ui| {
                        if !is_template {
                            if status == VmStatus::Running {
                                if theme::danger_button(ui, "Stop").clicked() {
                                    action_stop = Some(vmid);
                                }
                                if ui.button("Reboot").clicked() {
                                    action_reboot = Some(vmid);
                                }
                            } else {
                                if theme::success_button(ui, "Start").clicked() {
                                    action_start = Some(vmid);
                                }
                            }
                        }

                        if ui.button("Clone").clicked() {
                            let clone_name = format!("{}-clone",
                                name.as_deref().unwrap_or(&format!("vm-{}", vmid))
                            );
                            action_clone = Some((vmid, clone_name));
                        }

                        if !is_template {
                            if ui.button("Cloud-Init").clicked() {
                                action_cloud_init = Some(vmid);
                            }

                            if theme::danger_button(ui, "Delete").clicked() {
                                show_delete = true;
                            }
                        }
                    });

                    ui.add_space(16.0);

                    // Details
                    egui::ScrollArea::vertical()
                        .auto_shrink([false; 2])
                        .show(ui, |ui| {
                            theme::section_header(ui, "Basic Information");

                            detail_row(ui, "Name", name.as_deref().unwrap_or("-"));
                            detail_row(ui, "VMID", &vmid.to_string());
                            detail_row(ui, "Node", &node);
                            detail_row(ui, "Type", if is_template { "Template" } else { "Virtual Machine" });

                            if let Some(uptime_val) = uptime {
                                detail_row(ui, "Uptime", &format_uptime(uptime_val));
                            }

                            if let Some(ref config) = selected_config {
                                ui.add_space(12.0);
                                theme::section_header(ui, "Hardware");

                                if let Some(cores) = config.cores {
                                    let sockets = config.sockets.unwrap_or(1);
                                    detail_row(ui, "CPU", &format!("{} cores x {} socket(s)", cores, sockets));
                                }

                                if let Some(memory) = config.memory {
                                    detail_row(ui, "Memory", &format!("{} MB", memory));
                                }

                                if let Some(ref cpu) = config.cpu {
                                    detail_row(ui, "CPU Type", cpu);
                                }

                                let networks = config.get_network_interfaces();
                                if !networks.is_empty() {
                                    ui.add_space(12.0);
                                    theme::section_header(ui, "Network");

                                    for (net_name, net_config) in &networks {
                                        detail_row(ui, net_name, net_config);
                                    }
                                }

                                if config.has_cloud_init() {
                                    ui.add_space(12.0);
                                    theme::section_header(ui, "Cloud-Init");

                                    if let Some(ref user) = config.ciuser {
                                        detail_row(ui, "User", user);
                                    }

                                    if config.sshkeys.is_some() {
                                        detail_row(ui, "SSH Keys", "Configured");
                                    }

                                    if let Some(ref ns) = config.nameserver {
                                        detail_row(ui, "DNS", ns);
                                    }

                                    for (ip_name, ip_config) in config.get_ip_configs() {
                                        detail_row(ui, &ip_name, &ip_config);
                                    }
                                }
                            } else if loading_config {
                                ui.add_space(20.0);
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(RichText::new("Loading configuration...").color(Colors::TEXT_MUTED));
                                });
                            }
                        });
                });
            } else {
                ui.vertical_centered(|ui| {
                    ui.add_space(100.0);
                    ui.label(
                        RichText::new(format!("Select a {} to view details",
                            if is_template_view { "template" } else { "VM" }))
                            .size(16.0)
                            .color(Colors::TEXT_MUTED),
                    );
                });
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
    if let Some((vmid, clone_name)) = action_clone {
        app.clone_form.source_vmid = vmid;
        app.clone_form.name = clone_name;
        app.dialogs.show_clone = true;
    }
    if let Some(vmid) = action_cloud_init {
        app.cloud_init_form.vmid = vmid;
        app.dialogs.show_cloud_init = true;
    }
    if let Some(vmid) = select_vm {
        app.selected_vm = Some(vmid);
        app.selected_vm_config = None;
        app.load_vm_config(vmid);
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
    if show_delete {
        app.dialogs.show_confirm_delete = true;
    }
    if let Some(column) = toggle_sort {
        app.toggle_sort(column);
    }
}

fn detail_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.add_sized([100.0, 18.0], egui::Label::new(
            RichText::new(format!("{}:", label)).color(Colors::TEXT_SECONDARY)
        ));
        ui.label(RichText::new(value).color(Colors::TEXT_PRIMARY));
    });
    ui.add_space(2.0);
}

fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86400;
    let hours = (seconds % 86400) / 3600;
    let minutes = (seconds % 3600) / 60;

    if days > 0 {
        format!("{}d {}h {}m", days, hours, minutes)
    } else if hours > 0 {
        format!("{}h {}m", hours, minutes)
    } else {
        format!("{}m", minutes)
    }
}
