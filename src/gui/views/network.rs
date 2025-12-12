use egui::{self, RichText};
use std::sync::atomic::{AtomicU8, Ordering};
use crate::app::ProxmoxApp;
use crate::theme::{self, Colors};

// Column widths for bridges table
const COL_IFACE: f32 = 100.0;
const COL_TYPE: f32 = 80.0;
const COL_ADDR: f32 = 150.0;
const COL_PORTS: f32 = 120.0;
const COL_VLAN_AWARE: f32 = 80.0;
const COL_STATUS: f32 = 70.0;

// Column widths for IP usage table
const COL_IP: f32 = 140.0;
const COL_VMID: f32 = 70.0;
const COL_NAME: f32 = 150.0;
const COL_IFACE_IP: f32 = 80.0;
const COL_SOURCE: f32 = 80.0;
const COL_TRACKED: f32 = 70.0;

// Tab state (0 = Bridges, 1 = IP Usage, 2 = Pools)
static SELECTED_TAB: AtomicU8 = AtomicU8::new(0);

pub fn show(ui: &mut egui::Ui, app: &mut ProxmoxApp) {
    let current_tab = SELECTED_TAB.load(Ordering::Relaxed);

    ui.horizontal(|ui| {
        ui.heading(RichText::new("Network").color(Colors::TEXT_PRIMARY));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let is_loading = app.loading_network || app.loading_ips;
            if is_loading {
                ui.spinner();
                ui.label(RichText::new("Loading...").color(Colors::TEXT_MUTED));
            } else if app.connected {
                if ui.button("Refresh").clicked() {
                    app.refresh_network();
                    app.refresh_vm_ips();
                }
            }
        });
    });
    ui.add_space(8.0);

    if !app.connected {
        ui.label(RichText::new("Connect to a server to view network configuration").color(Colors::TEXT_MUTED));
        return;
    }

    // Tab selector
    ui.horizontal(|ui| {
        if ui.selectable_label(current_tab == 0, "Bridges").clicked() {
            SELECTED_TAB.store(0, Ordering::Relaxed);
        }
        if ui.selectable_label(current_tab == 1, "IP Usage").clicked() {
            SELECTED_TAB.store(1, Ordering::Relaxed);
        }
        if ui.selectable_label(current_tab == 2, "IP Pools").clicked() {
            SELECTED_TAB.store(2, Ordering::Relaxed);
        }
    });
    ui.add_space(12.0);

    // Use a temporary variable to determine which view to show
    // This avoids borrow conflicts when show_ip_usage needs &mut app
    match current_tab {
        0 => show_bridges_view(ui, app),
        1 => show_ip_usage(ui, app),
        2 => show_pools_view(ui, app),
        _ => show_bridges_view(ui, app),
    }
}

fn show_bridges_view(ui: &mut egui::Ui, app: &mut ProxmoxApp) {
    show_bridges(ui, app);
}

fn show_pools_view(ui: &mut egui::Ui, app: &mut ProxmoxApp) {
    show_pools(ui, app);
}

fn show_bridges(ui: &mut egui::Ui, app: &ProxmoxApp) {
    if app.network_bridges.is_empty() && !app.loading_network {
        theme::card_frame(ui, |ui| {
            ui.label(RichText::new("No network bridges found").color(Colors::TEXT_SECONDARY));
            ui.add_space(8.0);
            ui.label(RichText::new("Click Refresh to load network data").color(Colors::TEXT_MUTED).small());
        });
        return;
    }

    // Summary cards
    ui.horizontal(|ui| {
        let bridges: Vec<_> = app.network_bridges.iter()
            .filter(|b| b.iface_type == "bridge")
            .collect();
        let vlan_aware = bridges.iter()
            .filter(|b| b.bridge_vlan_aware.unwrap_or(0) == 1)
            .count();
        let active_count = app.network_bridges.iter()
            .filter(|b| b.active.unwrap_or(0) == 1)
            .count();

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Bridges").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(bridges.len().to_string()).color(Colors::ACCENT).size(24.0).strong());
        });

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("VLAN Aware").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(vlan_aware.to_string()).color(Colors::INFO).size(24.0).strong());
        });

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Active").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(active_count.to_string()).color(Colors::SUCCESS).size(24.0).strong());
        });

        let vlans_in_use: std::collections::HashSet<u16> = app.vm_ips.iter()
            .flat_map(|vm| vm.ips.iter().filter_map(|ip| ip.vlan))
            .collect();
        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("VLANs in Use").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(vlans_in_use.len().to_string()).color(Colors::WARNING).size(24.0).strong());
        });
    });

    ui.add_space(16.0);

    // Bridges table
    theme::card_frame(ui, |ui| {
        egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
            // Header
            egui::Frame::none()
                .fill(Colors::BG_LIGHT)
                .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized([COL_IFACE, 18.0], egui::Label::new(
                            RichText::new("Interface").color(Colors::TEXT_SECONDARY).strong()
                        ));
                        ui.add_sized([COL_TYPE, 18.0], egui::Label::new(
                            RichText::new("Type").color(Colors::TEXT_SECONDARY).strong()
                        ));
                        ui.add_sized([COL_ADDR, 18.0], egui::Label::new(
                            RichText::new("Address").color(Colors::TEXT_SECONDARY).strong()
                        ));
                        ui.add_sized([COL_PORTS, 18.0], egui::Label::new(
                            RichText::new("Ports").color(Colors::TEXT_SECONDARY).strong()
                        ));
                        ui.add_sized([COL_VLAN_AWARE, 18.0], egui::Label::new(
                            RichText::new("VLAN").color(Colors::TEXT_SECONDARY).strong()
                        ));
                        ui.add_sized([COL_STATUS, 18.0], egui::Label::new(
                            RichText::new("Status").color(Colors::TEXT_SECONDARY).strong()
                        ));
                    });
                });

            ui.add_space(4.0);

            let mut sorted_bridges = app.network_bridges.clone();
            sorted_bridges.sort_by(|a, b| {
                let a_is_bridge = a.iface_type == "bridge";
                let b_is_bridge = b.iface_type == "bridge";
                b_is_bridge.cmp(&a_is_bridge).then(a.iface.cmp(&b.iface))
            });

            for bridge in &sorted_bridges {
                egui::Frame::none()
                    .fill(Colors::BG_MEDIUM)
                    .rounding(egui::Rounding::same(4.0))
                    .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let name_color = if bridge.iface_type == "bridge" {
                                Colors::ACCENT
                            } else {
                                Colors::TEXT_PRIMARY
                            };
                            ui.add_sized([COL_IFACE, 18.0], egui::Label::new(
                                RichText::new(&bridge.iface).color(name_color).strong()
                            ));

                            ui.add_sized([COL_TYPE, 18.0], egui::Label::new(
                                RichText::new(&bridge.iface_type).color(Colors::TEXT_SECONDARY)
                            ));

                            let address = bridge.address.as_deref().unwrap_or("-");
                            let netmask = bridge.netmask.as_deref().unwrap_or("");
                            let addr_display = if address != "-" && !netmask.is_empty() {
                                format!("{}/{}", address, netmask_to_cidr(netmask))
                            } else {
                                address.to_string()
                            };
                            ui.add_sized([COL_ADDR, 18.0], egui::Label::new(
                                RichText::new(&addr_display).color(Colors::INFO)
                            ));

                            let ports = bridge.bridge_ports.as_deref().unwrap_or("-");
                            let ports_display = if ports.len() > 15 {
                                format!("{}...", &ports[..12])
                            } else {
                                ports.to_string()
                            };
                            let ports_response = ui.add_sized([COL_PORTS, 18.0], egui::Label::new(
                                RichText::new(&ports_display).color(Colors::TEXT_SECONDARY).small()
                            ));
                            if ports.len() > 15 {
                                ports_response.on_hover_text(ports);
                            }

                            let vlan_aware = bridge.bridge_vlan_aware.unwrap_or(0) == 1;
                            ui.add_sized([COL_VLAN_AWARE, 18.0], egui::Label::new(
                                if vlan_aware {
                                    RichText::new("Yes").color(Colors::SUCCESS)
                                } else {
                                    RichText::new("-").color(Colors::TEXT_MUTED)
                                }
                            ));

                            let is_active = bridge.active.unwrap_or(0) == 1;
                            let status_color = if is_active { Colors::SUCCESS } else { Colors::TEXT_MUTED };
                            ui.add_sized([COL_STATUS, 18.0], |ui: &mut egui::Ui| {
                                theme::status_dot(ui, status_color, if is_active { "Active" } else { "Inactive" });
                                ui.response()
                            });
                        });
                    });
                ui.add_space(2.0);
            }
        });
    });
}

fn show_ip_usage(ui: &mut egui::Ui, app: &mut ProxmoxApp) {
    if app.vm_ips.is_empty() && !app.loading_ips {
        theme::card_frame(ui, |ui| {
            ui.label(RichText::new("No IP configurations detected").color(Colors::TEXT_SECONDARY));
            ui.add_space(8.0);
            ui.label(RichText::new("IPs are detected from cloud-init configurations").color(Colors::TEXT_MUTED).small());
        });
        return;
    }

    let total_ips: usize = app.vm_ips.iter().map(|vm| vm.ips.len()).sum();
    let vms_with_ips = app.vm_ips.len();
    let tracked = app.ip_allocations.allocations.len();

    // Count untracked IPs
    let untracked_count: usize = app.vm_ips.iter()
        .flat_map(|vm| vm.ips.iter())
        .filter(|ip_entry| app.ip_allocations.find_by_ip(ip_entry.ip).is_none())
        .count();

    // Collect data before borrowing for UI (supports both IPv4 and IPv6)
    let ips_by_vlan: std::collections::BTreeMap<Option<u16>, Vec<(u32, Option<String>, std::net::IpAddr, String, String)>> = {
        let mut map: std::collections::BTreeMap<Option<u16>, Vec<_>> = std::collections::BTreeMap::new();
        for vm in &app.vm_ips {
            for ip_entry in &vm.ips {
                map.entry(ip_entry.vlan).or_default().push((
                    vm.vmid,
                    vm.vm_name.clone(),
                    ip_entry.ip,
                    ip_entry.interface.clone(),
                    ip_entry.source.clone(),
                ));
            }
        }
        map
    };

    let num_vlans = ips_by_vlan.len();
    let mut do_track_all = false;

    ui.horizontal(|ui| {
        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Total IPs").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(total_ips.to_string()).color(Colors::ACCENT).size(24.0).strong());
        });

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("VMs with IPs").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(vms_with_ips.to_string()).color(Colors::INFO).size(24.0).strong());
        });

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("VLANs").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(num_vlans.to_string()).color(Colors::WARNING).size(24.0).strong());
        });

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Tracked").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(tracked.to_string()).color(Colors::SUCCESS).size(24.0).strong());
        });

        // Button to track untracked IPs
        if untracked_count > 0 {
            theme::card_frame(ui, |ui| {
                ui.set_min_width(140.0);
                ui.label(RichText::new("Untracked").color(Colors::TEXT_SECONDARY).small());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(untracked_count.to_string()).color(Colors::WARNING).size(24.0).strong());
                    if theme::accent_button(ui, "Track All").clicked() {
                        do_track_all = true;
                    }
                });
            });
        }
    });

    // Process action after UI (before the scroll area that borrows app)
    if do_track_all {
        app.track_detected_ips();
    }

    ui.add_space(16.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        for (vlan, ips) in &ips_by_vlan {
            let vlan_label = match vlan {
                Some(v) => format!("VLAN {}", v),
                None => "No VLAN".to_string(),
            };

            theme::card_frame(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&vlan_label).color(Colors::ACCENT).strong());
                    ui.label(RichText::new(format!("({} IPs)", ips.len())).color(Colors::TEXT_MUTED).small());
                });
                ui.add_space(8.0);

                // Header
                egui::Frame::none()
                    .fill(Colors::BG_LIGHT)
                    .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_sized([COL_IP, 18.0], egui::Label::new(
                                RichText::new("IP Address").color(Colors::TEXT_SECONDARY).small()
                            ));
                            ui.add_sized([COL_VMID, 18.0], egui::Label::new(
                                RichText::new("VMID").color(Colors::TEXT_SECONDARY).small()
                            ));
                            ui.add_sized([COL_NAME, 18.0], egui::Label::new(
                                RichText::new("VM Name").color(Colors::TEXT_SECONDARY).small()
                            ));
                            ui.add_sized([COL_IFACE_IP, 18.0], egui::Label::new(
                                RichText::new("Interface").color(Colors::TEXT_SECONDARY).small()
                            ));
                            ui.add_sized([COL_SOURCE, 18.0], egui::Label::new(
                                RichText::new("Source").color(Colors::TEXT_SECONDARY).small()
                            ));
                            ui.add_sized([COL_TRACKED, 18.0], egui::Label::new(
                                RichText::new("Tracked").color(Colors::TEXT_SECONDARY).small()
                            ));
                        });
                    });

                ui.add_space(2.0);

                for (vmid, vm_name, ip, interface, source) in ips {
                    let is_tracked = app.ip_allocations.find_by_ip(*ip).is_some();

                    ui.horizontal(|ui| {
                        ui.add_sized([COL_IP, 18.0], egui::Label::new(
                            RichText::new(ip.to_string()).color(Colors::TEXT_PRIMARY).strong()
                        ));

                        ui.add_sized([COL_VMID, 18.0], egui::Label::new(
                            RichText::new(vmid.to_string()).color(Colors::INFO)
                        ));

                        let name = vm_name.as_deref().unwrap_or("-");
                        let name_display = if name.len() > 18 {
                            format!("{}...", &name[..15])
                        } else {
                            name.to_string()
                        };
                        ui.add_sized([COL_NAME, 18.0], egui::Label::new(
                            RichText::new(&name_display).color(Colors::TEXT_SECONDARY)
                        ));

                        ui.add_sized([COL_IFACE_IP, 18.0], egui::Label::new(
                            RichText::new(interface).color(Colors::TEXT_MUTED).small()
                        ));

                        ui.add_sized([COL_SOURCE, 18.0], egui::Label::new(
                            RichText::new(source).color(Colors::TEXT_MUTED).small()
                        ));

                        ui.add_sized([COL_TRACKED, 18.0], |ui: &mut egui::Ui| {
                            if is_tracked {
                                theme::status_dot(ui, Colors::SUCCESS, "Tracked");
                            } else {
                                theme::status_dot(ui, Colors::WARNING, "Not tracked");
                            }
                            ui.response()
                        });
                    });
                    ui.add_space(1.0);
                }
            });
            ui.add_space(8.0);
        }
    });
}

fn show_pools(ui: &mut egui::Ui, app: &ProxmoxApp) {
    if app.network_pools.is_empty() {
        theme::card_frame(ui, |ui| {
            ui.label(RichText::new("No network pools configured").color(Colors::TEXT_SECONDARY));
            ui.add_space(8.0);
            ui.label(RichText::new("Use the CLI to add pools: pvm pool add").color(Colors::TEXT_MUTED).small());
            ui.add_space(4.0);
            ui.label(RichText::new("Or pools will be auto-created from detected VLANs on next refresh").color(Colors::TEXT_MUTED).small());
        });
        return;
    }

    let total_pools = app.network_pools.len();
    let total_range: u32 = app.network_pools.iter().map(|p| p.total_ips()).sum();
    let total_allocated = app.ip_allocations.allocations.len();

    ui.horizontal(|ui| {
        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Pools").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(total_pools.to_string()).color(Colors::ACCENT).size(24.0).strong());
        });

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Total IPs").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(total_range.to_string()).color(Colors::INFO).size(24.0).strong());
        });

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Allocated").color(Colors::TEXT_SECONDARY).small());
            ui.label(RichText::new(total_allocated.to_string()).color(Colors::WARNING).size(24.0).strong());
        });

        theme::card_frame(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new("Available").color(Colors::TEXT_SECONDARY).small());
            let available = total_range.saturating_sub(total_allocated as u32);
            ui.label(RichText::new(available.to_string()).color(Colors::SUCCESS).size(24.0).strong());
        });
    });

    ui.add_space(16.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        for pool in &app.network_pools {
            let allocated_in_pool = app.ip_allocations.allocated_ips_for_pool(&pool.name);
            let allocated_count = allocated_in_pool.len();
            let total = pool.total_ips();
            let reserved = pool.reserved_count();
            let available = total.saturating_sub(allocated_count as u32).saturating_sub(reserved);

            theme::card_frame(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&pool.name).color(Colors::ACCENT).size(16.0).strong());
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("VLAN {}", pool.vlan)).color(Colors::INFO));
                    ui.label(RichText::new(format!("| {}", pool.bridge)).color(Colors::TEXT_MUTED));
                });

                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.add_sized([100.0, 18.0], egui::Label::new(
                        RichText::new("CIDR:").color(Colors::TEXT_SECONDARY)
                    ));
                    ui.label(RichText::new(&pool.cidr).color(Colors::TEXT_PRIMARY));
                    ui.add_space(20.0);
                    ui.add_sized([80.0, 18.0], egui::Label::new(
                        RichText::new("Gateway:").color(Colors::TEXT_SECONDARY)
                    ));
                    ui.label(RichText::new(pool.gateway.to_string()).color(Colors::TEXT_PRIMARY));
                });

                ui.horizontal(|ui| {
                    ui.add_sized([100.0, 18.0], egui::Label::new(
                        RichText::new("Range:").color(Colors::TEXT_SECONDARY)
                    ));
                    ui.label(RichText::new(format!("{} - {}", pool.range_start, pool.range_end)).color(Colors::TEXT_PRIMARY));
                });

                ui.add_space(8.0);

                // Usage bar
                let usage = if total > 0 {
                    (allocated_count as f32 + reserved as f32) / total as f32
                } else {
                    0.0
                };

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Usage:").color(Colors::TEXT_SECONDARY));

                    let (rect, _response) = ui.allocate_exact_size(egui::vec2(200.0, 16.0), egui::Sense::hover());
                    if ui.is_rect_visible(rect) {
                        ui.painter().rect_filled(rect, 4.0, Colors::BG_DARK);

                        let reserved_width = rect.width() * (reserved as f32 / total as f32);
                        let reserved_rect = egui::Rect::from_min_size(rect.min, egui::vec2(reserved_width, rect.height()));
                        ui.painter().rect_filled(reserved_rect, 4.0, Colors::TEXT_MUTED);

                        let allocated_width = rect.width() * (allocated_count as f32 / total as f32);
                        let bar_color = if usage > 0.9 {
                            Colors::ERROR
                        } else if usage > 0.75 {
                            Colors::WARNING
                        } else {
                            Colors::SUCCESS
                        };
                        let allocated_rect = egui::Rect::from_min_size(
                            egui::pos2(rect.min.x + reserved_width, rect.min.y),
                            egui::vec2(allocated_width, rect.height())
                        );
                        ui.painter().rect_filled(allocated_rect, 4.0, bar_color);
                    }

                    ui.label(RichText::new(format!(
                        "{} / {} / {} avail",
                        allocated_count, reserved, available
                    )).color(Colors::TEXT_MUTED).small());
                });

                if !allocated_in_pool.is_empty() {
                    ui.add_space(4.0);
                    // Use unique ID based on pool name to avoid ID collisions
                    let collapsing_id = ui.make_persistent_id(format!("allocations_{}", pool.name));
                    egui::CollapsingHeader::new(RichText::new(format!("Allocations ({})", allocated_count)).color(Colors::TEXT_SECONDARY))
                        .id_salt(collapsing_id)
                        .show(ui, |ui| {
                            for allocation in app.ip_allocations.find_by_pool(&pool.name) {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(allocation.ip.to_string()).color(Colors::TEXT_PRIMARY).monospace());
                                    ui.label(RichText::new(format!("VM {}", allocation.vmid)).color(Colors::INFO));
                                    if let Some(ref name) = allocation.vm_name {
                                        ui.label(RichText::new(format!("({})", name)).color(Colors::TEXT_MUTED));
                                    }
                                });
                            }
                        });
                }

                if let Some(ref desc) = pool.description {
                    ui.add_space(4.0);
                    ui.label(RichText::new(desc).color(Colors::TEXT_MUTED).small().italics());
                }
            });
            ui.add_space(8.0);
        }
    });
}

fn netmask_to_cidr(netmask: &str) -> u8 {
    match netmask {
        "255.255.255.255" => 32,
        "255.255.255.254" => 31,
        "255.255.255.252" => 30,
        "255.255.255.248" => 29,
        "255.255.255.240" => 28,
        "255.255.255.224" => 27,
        "255.255.255.192" => 26,
        "255.255.255.128" => 25,
        "255.255.255.0" => 24,
        "255.255.254.0" => 23,
        "255.255.252.0" => 22,
        "255.255.248.0" => 21,
        "255.255.240.0" => 20,
        "255.255.224.0" => 19,
        "255.255.192.0" => 18,
        "255.255.128.0" => 17,
        "255.255.0.0" => 16,
        _ => 24,
    }
}
