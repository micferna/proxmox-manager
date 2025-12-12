use eframe::egui;
use poll_promise::Promise;
use std::sync::Arc;
use tokio::runtime::Runtime;

// Import from main crate
use proxmox_manager::api::{ProxmoxClient, VmIpInfo};
use proxmox_manager::config::AppConfig;
use proxmox_manager::models::{Storage, NetworkBridge, NetworkPool, IpAllocations, Vm, VmConfig, VmStatus};

use crate::theme::Colors;
use crate::views;
use crate::widgets;

/// Current view/page
#[derive(Debug, Clone, PartialEq, Default)]
pub enum View {
    #[default]
    Dashboard,
    VmList,
    Templates,
    Storage,
    Network,
    Settings,
}

/// Status filter for VMs
#[derive(Debug, Clone, PartialEq, Default)]
pub enum StatusFilter {
    #[default]
    All,
    Running,
    Stopped,
}

/// Column to sort VMs by
#[derive(Debug, Clone, PartialEq, Default)]
pub enum SortColumn {
    #[default]
    Vmid,
    Name,
    Node,
    Status,
}

/// Sort direction
#[derive(Debug, Clone, PartialEq, Default)]
pub enum SortDirection {
    #[default]
    Ascending,
    Descending,
}

/// Dialog states
#[derive(Default)]
pub struct Dialogs {
    pub show_login: bool,
    pub show_clone: bool,
    pub show_cloud_init: bool,
    pub show_create_vm: bool,
    pub show_network: bool,
    pub show_vlan: bool,
    pub show_confirm_delete: bool,
}

/// Login form state
#[derive(Default)]
pub struct LoginForm {
    pub host: String,
    pub username: String,
    pub password: String,
    pub realm: String,
    pub use_token: bool,
    pub token_id: String,
    pub token_secret: String,
    pub verify_ssl: bool,
    pub error: Option<String>,
}

/// Clone form state
#[derive(Default)]
pub struct CloneForm {
    pub source_vmid: u32,
    pub target_vmid: String,
    pub name: String,
    pub full_clone: bool,
    pub target_storage: String,
    pub configure_cloud_init: bool,
}

/// Cloud-init form state
#[derive(Default)]
pub struct CloudInitForm {
    pub vmid: u32,
    pub user: String,
    pub password: String,
    pub ssh_key: String,
    pub use_dhcp: bool,
    pub ipv4: String,
    pub netmask: String,
    pub gateway: String,
    pub ipv6: String,
    pub prefix6: String,
    pub gateway6: String,
    pub dns: String,
    pub search_domain: String,
}

/// Network form state
#[derive(Default)]
pub struct NetworkForm {
    pub vmid: u32,
    pub interface: u32,
    pub bridge: String,
    pub vlan: String,
    pub model: String,
    pub firewall: bool,
}

/// Application state
pub struct ProxmoxApp {
    // Runtime
    pub runtime: Arc<Runtime>,

    // Connection
    pub client: Option<ProxmoxClient>,
    pub config: Option<AppConfig>,
    pub connected: bool,

    // Current view
    pub current_view: View,

    // Data
    pub vms: Vec<Vm>,
    pub selected_vm: Option<u32>,
    pub selected_vm_config: Option<VmConfig>,
    pub storages: Vec<Storage>,
    pub nodes: Vec<String>,
    pub network_bridges: Vec<NetworkBridge>,
    pub network_pools: Vec<NetworkPool>,
    pub ip_allocations: IpAllocations,
    pub vm_ips: Vec<VmIpInfo>,

    // Async loading states
    pub loading_vms: bool,
    pub loading_config: bool,
    pub loading_storage: bool,
    pub loading_network: bool,
    pub loading_ips: bool,
    pub vm_promise: Option<Promise<Result<Vec<Vm>, String>>>,
    pub config_promise: Option<Promise<Result<VmConfig, String>>>,
    pub action_promise: Option<Promise<Result<String, String>>>,
    pub storage_promise: Option<Promise<Result<Vec<Storage>, String>>>,
    pub network_promise: Option<Promise<Result<Vec<NetworkBridge>, String>>>,
    pub ips_promise: Option<Promise<Result<Vec<VmIpInfo>, String>>>,

    // Dialogs
    pub dialogs: Dialogs,

    // Forms
    pub login_form: LoginForm,
    pub clone_form: CloneForm,
    pub cloud_init_form: CloudInitForm,
    pub network_form: NetworkForm,

    // Search/filter
    pub search_query: String,
    pub status_filter: StatusFilter,
    pub filter_templates: bool,

    // Sorting
    pub sort_column: SortColumn,
    pub sort_direction: SortDirection,

    // Notifications
    pub notifications: Vec<Notification>,

    // Status message
    pub status_message: Option<(String, std::time::Instant)>,
}

#[derive(Clone)]
pub struct Notification {
    pub message: String,
    pub level: NotificationLevel,
    pub timestamp: std::time::Instant,
}

#[derive(Clone, PartialEq)]
pub enum NotificationLevel {
    Info,
    Success,
    Warning,
    Error,
}

impl ProxmoxApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("Failed to create Tokio runtime")
        );

        // Try to load config
        let config = AppConfig::load().ok();
        let show_login = config.is_none();

        let mut login_form = LoginForm::default();
        login_form.realm = "pam".to_string();

        // Pre-fill from config if available
        if let Some(ref cfg) = config {
            login_form.host = cfg.server.host.clone();
            login_form.username = cfg.server.username.clone();
            login_form.realm = cfg.server.realm.clone();
            login_form.verify_ssl = cfg.server.verify_ssl;

            if let Some(ref token_id) = cfg.server.token_id {
                login_form.use_token = true;
                login_form.token_id = token_id.clone();
            }
        }

        // Load network pools from config
        let network_pools = config.as_ref()
            .map(|c| c.network_pools.clone())
            .unwrap_or_default();

        // Load IP allocations
        let ip_allocations = IpAllocations::load().unwrap_or_default();

        Self {
            runtime,
            client: None,
            config,
            connected: false,
            current_view: View::Dashboard,
            vms: Vec::new(),
            selected_vm: None,
            selected_vm_config: None,
            storages: Vec::new(),
            nodes: Vec::new(),
            network_bridges: Vec::new(),
            network_pools,
            ip_allocations,
            vm_ips: Vec::new(),
            loading_vms: false,
            loading_config: false,
            loading_storage: false,
            loading_network: false,
            loading_ips: false,
            vm_promise: None,
            config_promise: None,
            action_promise: None,
            storage_promise: None,
            network_promise: None,
            ips_promise: None,
            dialogs: Dialogs {
                show_login,
                ..Default::default()
            },
            login_form,
            clone_form: CloneForm::default(),
            cloud_init_form: CloudInitForm::default(),
            network_form: NetworkForm::default(),
            search_query: String::new(),
            status_filter: StatusFilter::All,
            filter_templates: false,
            sort_column: SortColumn::Vmid,
            sort_direction: SortDirection::Ascending,
            notifications: Vec::new(),
            status_message: None,
        }
    }

    pub fn add_notification(&mut self, message: &str, level: NotificationLevel) {
        self.notifications.push(Notification {
            message: message.to_string(),
            level,
            timestamp: std::time::Instant::now(),
        });

        // Keep only last 10
        if self.notifications.len() > 10 {
            self.notifications.remove(0);
        }
    }

    pub fn set_status(&mut self, message: &str) {
        self.status_message = Some((message.to_string(), std::time::Instant::now()));
    }

    pub fn refresh_vms(&mut self) {
        if let Some(ref client) = self.client {
            self.loading_vms = true;
            let client = client.clone();
            let runtime = self.runtime.clone();

            self.vm_promise = Some(Promise::spawn_thread("fetch_vms", move || {
                runtime.block_on(async {
                    client
                        .get_all_vms()
                        .await
                        .map_err(|e| e.to_string())
                })
            }));
        }
    }

    pub fn refresh_storage(&mut self) {
        if let Some(ref client) = self.client {
            self.loading_storage = true;
            let client = client.clone();
            let runtime = self.runtime.clone();
            let nodes = self.nodes.clone();

            self.storage_promise = Some(Promise::spawn_thread("fetch_storage", move || {
                runtime.block_on(async {
                    let mut all_storage = Vec::new();
                    let node_list = if nodes.is_empty() {
                        // Fetch nodes first
                        client.get_nodes().await
                            .map(|n| n.into_iter().map(|node| node.node).collect())
                            .unwrap_or_default()
                    } else {
                        nodes
                    };

                    for node in node_list {
                        if let Ok(storage) = client.get_storage(&node).await {
                            for s in storage {
                                // Avoid duplicates (shared storage)
                                if !all_storage.iter().any(|st: &Storage| st.storage == s.storage) {
                                    all_storage.push(s);
                                }
                            }
                        }
                    }
                    Ok(all_storage)
                })
            }));
        }
    }

    pub fn refresh_network(&mut self) {
        if let Some(ref client) = self.client {
            self.loading_network = true;
            let client = client.clone();
            let runtime = self.runtime.clone();
            let nodes = self.nodes.clone();

            self.network_promise = Some(Promise::spawn_thread("fetch_network", move || {
                runtime.block_on(async {
                    let mut all_bridges = Vec::new();
                    let node_list = if nodes.is_empty() {
                        client.get_nodes().await
                            .map(|n| n.into_iter().map(|node| node.node).collect())
                            .unwrap_or_default()
                    } else {
                        nodes
                    };

                    for node in node_list {
                        if let Ok(bridges) = client.get_node_network(&node).await {
                            for b in bridges {
                                if !all_bridges.iter().any(|br: &NetworkBridge| br.iface == b.iface) {
                                    all_bridges.push(b);
                                }
                            }
                        }
                    }
                    Ok(all_bridges)
                })
            }));
        }
    }

    pub fn refresh_vm_ips(&mut self) {
        if let Some(ref client) = self.client {
            self.loading_ips = true;
            let client = client.clone();
            let runtime = self.runtime.clone();

            self.ips_promise = Some(Promise::spawn_thread("fetch_ips", move || {
                runtime.block_on(async {
                    client.scan_vm_ips().await.map_err(|e| e.to_string())
                })
            }));
        }
    }

    pub fn refresh_all(&mut self) {
        self.refresh_vms();
        self.refresh_storage();
        self.refresh_network();
        self.refresh_vm_ips();
    }

    pub fn load_vm_config(&mut self, vmid: u32) {
        if let Some(ref client) = self.client {
            // Find the VM's node
            if let Some(vm) = self.vms.iter().find(|v| v.vmid == vmid) {
                let node = vm.node.clone();
                let client = client.clone();
                let runtime = self.runtime.clone();

                self.loading_config = true;
                self.config_promise = Some(Promise::spawn_thread("fetch_config", move || {
                    runtime.block_on(async {
                        client
                            .get_vm_config(&node, vmid)
                            .await
                            .map_err(|e| e.to_string())
                    })
                }));
            }
        }
    }

    pub fn start_vm(&mut self, vmid: u32) {
        if let Some(ref client) = self.client {
            if let Some(vm) = self.vms.iter().find(|v| v.vmid == vmid) {
                let node = vm.node.clone();
                let client = client.clone();
                let runtime = self.runtime.clone();

                self.set_status(&format!("Starting VM {}...", vmid));

                self.action_promise = Some(Promise::spawn_thread("start_vm", move || {
                    runtime.block_on(async {
                        client
                            .start_vm(&node, vmid)
                            .await
                            .map(|_| format!("VM {} started", vmid))
                            .map_err(|e| e.to_string())
                    })
                }));
            }
        }
    }

    pub fn stop_vm(&mut self, vmid: u32, force: bool) {
        if let Some(ref client) = self.client {
            if let Some(vm) = self.vms.iter().find(|v| v.vmid == vmid) {
                let node = vm.node.clone();
                let client = client.clone();
                let runtime = self.runtime.clone();

                self.set_status(&format!("Stopping VM {}...", vmid));

                self.action_promise = Some(Promise::spawn_thread("stop_vm", move || {
                    runtime.block_on(async {
                        if force {
                            client.stop_vm(&node, vmid).await
                        } else {
                            client.shutdown_vm(&node, vmid).await
                        }
                        .map(|_| format!("VM {} stopped", vmid))
                        .map_err(|e| e.to_string())
                    })
                }));
            }
        }
    }

    pub fn reboot_vm(&mut self, vmid: u32) {
        if let Some(ref client) = self.client {
            if let Some(vm) = self.vms.iter().find(|v| v.vmid == vmid) {
                let node = vm.node.clone();
                let client = client.clone();
                let runtime = self.runtime.clone();

                self.set_status(&format!("Rebooting VM {}...", vmid));

                self.action_promise = Some(Promise::spawn_thread("reboot_vm", move || {
                    runtime.block_on(async {
                        client
                            .reboot_vm(&node, vmid)
                            .await
                            .map(|_| format!("VM {} rebooting", vmid))
                            .map_err(|e| e.to_string())
                    })
                }));
            }
        }
    }

    pub fn filtered_vms(&self) -> Vec<&Vm> {
        self.vms
            .iter()
            .filter(|vm| {
                // Search filter
                if !self.search_query.is_empty() {
                    let query = self.search_query.to_lowercase();
                    let matches_name = vm
                        .name
                        .as_ref()
                        .map(|n| n.to_lowercase().contains(&query))
                        .unwrap_or(false);
                    let matches_id = vm.vmid.to_string().contains(&query);

                    if !matches_name && !matches_id {
                        return false;
                    }
                }

                // Status filter
                match self.status_filter {
                    StatusFilter::All => {}
                    StatusFilter::Running => {
                        if vm.status != VmStatus::Running {
                            return false;
                        }
                    }
                    StatusFilter::Stopped => {
                        if vm.status != VmStatus::Stopped {
                            return false;
                        }
                    }
                }

                // Templates filter
                if self.filter_templates && !vm.template {
                    return false;
                }

                true
            })
            .collect()
    }

    /// Toggle sort column - if same column, reverse direction; if different, set ascending
    pub fn toggle_sort(&mut self, column: SortColumn) {
        if self.sort_column == column {
            self.sort_direction = match self.sort_direction {
                SortDirection::Ascending => SortDirection::Descending,
                SortDirection::Descending => SortDirection::Ascending,
            };
        } else {
            self.sort_column = column;
            self.sort_direction = SortDirection::Ascending;
        }
    }

    /// Track detected IPs that are not yet tracked (supports IPv4 and IPv6)
    pub fn track_detected_ips(&mut self) {
        use std::net::IpAddr;

        let mut tracked_count = 0;
        let mut skipped_count = 0;

        for vm_ip in &self.vm_ips {
            for ip_entry in &vm_ip.ips {
                // Skip if already tracked
                if self.ip_allocations.find_by_ip(ip_entry.ip).is_some() {
                    continue;
                }

                // Try to find the matching pool with multiple strategies
                let pool_name = if let Some(vlan) = ip_entry.vlan {
                    // Strategy 1: Match by VLAN and IP range (IPv4 only)
                    let by_vlan_and_range = if let IpAddr::V4(ipv4) = ip_entry.ip {
                        self.network_pools.iter()
                            .find(|p| p.vlan == vlan && p.is_in_range(ipv4))
                            .map(|p| p.name.clone())
                    } else {
                        None
                    };

                    by_vlan_and_range
                        // Strategy 2: Match by VLAN only (IP might be outside configured range or IPv6)
                        .or_else(|| {
                            self.network_pools.iter()
                                .find(|p| p.vlan == vlan)
                                .map(|p| p.name.clone())
                        })
                        // Strategy 3: Match by IP network (same /24 subnet, IPv4 only)
                        .or_else(|| {
                            if let IpAddr::V4(ipv4) = ip_entry.ip {
                                let ip_octets = ipv4.octets();
                                self.network_pools.iter()
                                    .find(|p| {
                                        let gw_octets = p.gateway.octets();
                                        ip_octets[0] == gw_octets[0] &&
                                        ip_octets[1] == gw_octets[1] &&
                                        ip_octets[2] == gw_octets[2]
                                    })
                                    .map(|p| p.name.clone())
                            } else {
                                None
                            }
                        })
                } else {
                    // No VLAN - try to find by IP range or network
                    let by_range = if let IpAddr::V4(ipv4) = ip_entry.ip {
                        self.network_pools.iter()
                            .find(|p| p.is_in_range(ipv4))
                            .map(|p| p.name.clone())
                    } else {
                        None
                    };

                    by_range.or_else(|| {
                        // Try matching by /24 subnet (IPv4 only)
                        if let IpAddr::V4(ipv4) = ip_entry.ip {
                            let ip_octets = ipv4.octets();
                            self.network_pools.iter()
                                .find(|p| {
                                    let gw_octets = p.gateway.octets();
                                    ip_octets[0] == gw_octets[0] &&
                                    ip_octets[1] == gw_octets[1] &&
                                    ip_octets[2] == gw_octets[2]
                                })
                                .map(|p| p.name.clone())
                        } else {
                            // For IPv6 without VLAN, use first pool if available
                            self.network_pools.first().map(|p| p.name.clone())
                        }
                    })
                };

                if let Some(pool) = pool_name {
                    // Add to allocations
                    if self.ip_allocations.allocate(
                        ip_entry.ip,
                        vm_ip.vmid,
                        &pool,
                        vm_ip.vm_name.clone()
                    ).is_ok() {
                        tracked_count += 1;
                    }
                } else {
                    skipped_count += 1;
                }
            }
        }

        if tracked_count > 0 || skipped_count > 0 {
            if skipped_count > 0 {
                self.add_notification(
                    &format!("Tracked {} IP(s), {} skipped (no matching pool)", tracked_count, skipped_count),
                    NotificationLevel::Warning
                );
            } else {
                self.add_notification(
                    &format!("Tracked {} new IP(s)", tracked_count),
                    NotificationLevel::Success
                );
            }
        }
    }
}

impl eframe::App for ProxmoxApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Process promises
        self.process_promises();

        // Clean old notifications (older than 5 seconds)
        self.notifications
            .retain(|n| n.timestamp.elapsed().as_secs() < 5);

        // Clear old status message
        if let Some((_, timestamp)) = &self.status_message {
            if timestamp.elapsed().as_secs() > 3 {
                self.status_message = None;
            }
        }

        // Top bar
        egui::TopBottomPanel::top("top_panel")
            .frame(egui::Frame::none().fill(Colors::BG_MEDIUM))
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);

                    // Logo/Title
                    ui.label(
                        egui::RichText::new("⬡ Proxmox Manager")
                            .size(20.0)
                            .color(Colors::ACCENT)
                            .strong(),
                    );

                    ui.add_space(20.0);

                    // Search bar
                    ui.add_sized(
                        [250.0, 28.0],
                        egui::TextEdit::singleline(&mut self.search_query)
                            .hint_text("🔍 Search VMs...")
                    );

                    ui.add_space(10.0);

                    // Status filter dropdown
                    ui.label(egui::RichText::new("Status:").color(Colors::TEXT_SECONDARY));
                    egui::ComboBox::from_id_salt("status_filter")
                        .selected_text(match self.status_filter {
                            StatusFilter::All => "All",
                            StatusFilter::Running => "Running",
                            StatusFilter::Stopped => "Stopped",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.status_filter, StatusFilter::All, "All");
                            ui.selectable_value(&mut self.status_filter, StatusFilter::Running, "Running");
                            ui.selectable_value(&mut self.status_filter, StatusFilter::Stopped, "Stopped");
                        });

                    ui.add_space(10.0);

                    // Templates filter
                    ui.checkbox(&mut self.filter_templates, "Templates only");

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(12.0);

                        // Connection status
                        if self.connected {
                            crate::theme::status_dot(ui, Colors::SUCCESS, "Connected");
                            ui.label(
                                egui::RichText::new("Connected")
                                    .color(Colors::SUCCESS)
                                    .small(),
                            );
                        } else {
                            crate::theme::status_dot(ui, Colors::ERROR, "Disconnected");
                            if ui
                                .button(egui::RichText::new("Connect").color(Colors::TEXT_PRIMARY))
                                .clicked()
                            {
                                self.dialogs.show_login = true;
                            }
                        }

                        ui.add_space(10.0);

                        // Refresh button
                        if self.connected && ui.button("↻ Refresh").clicked() {
                            self.refresh_all();
                        }
                    });
                });
                ui.add_space(8.0);
            });

        // Side panel
        egui::SidePanel::left("side_panel")
            .resizable(false)
            .default_width(200.0)
            .frame(
                egui::Frame::none()
                    .fill(Colors::BG_DARK)
                    .inner_margin(egui::Margin::same(8.0)),
            )
            .show(ctx, |ui| {
                ui.add_space(8.0);

                if crate::theme::sidebar_item(ui, "📊", "Dashboard", self.current_view == View::Dashboard).clicked() {
                    self.current_view = View::Dashboard;
                }

                if crate::theme::sidebar_item(ui, "🖥", "Virtual Machines", self.current_view == View::VmList).clicked() {
                    self.current_view = View::VmList;
                    self.filter_templates = false;  // Reset filter when going to VM list
                    self.selected_vm = None;  // Clear selection when switching views
                    self.selected_vm_config = None;
                }

                if crate::theme::sidebar_item(ui, "📋", "Templates", self.current_view == View::Templates).clicked() {
                    self.current_view = View::Templates;
                    self.filter_templates = true;
                    self.selected_vm = None;  // Clear selection when switching views
                    self.selected_vm_config = None;
                }

                if crate::theme::sidebar_item(ui, "💾", "Storage", self.current_view == View::Storage).clicked() {
                    self.current_view = View::Storage;
                }

                if crate::theme::sidebar_item(ui, "🌐", "Network", self.current_view == View::Network).clicked() {
                    self.current_view = View::Network;
                }

                ui.add_space(20.0);
                ui.separator();
                ui.add_space(10.0);

                if crate::theme::sidebar_item(ui, "⚙", "Settings", self.current_view == View::Settings).clicked() {
                    self.current_view = View::Settings;
                }

                // Quick actions at bottom
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(10.0);

                    if self.connected {
                        if ui.button("➕ Create VM").clicked() {
                            self.dialogs.show_create_vm = true;
                        }
                    }
                });
            });

        // Status bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(egui::Frame::none().fill(Colors::BG_MEDIUM))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);

                    // Loading indicator
                    if self.loading_vms || self.loading_config {
                        ui.spinner();
                        ui.label(egui::RichText::new("Loading...").color(Colors::TEXT_SECONDARY));
                    } else if let Some((msg, _)) = &self.status_message {
                        ui.label(egui::RichText::new(msg).color(Colors::TEXT_SECONDARY));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(format!("{} VMs", self.vms.len()))
                                .color(Colors::TEXT_MUTED)
                                .small(),
                        );
                    });
                });
            });

        // Main content
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Colors::BG_DARK)
                    .inner_margin(egui::Margin::same(16.0)),
            )
            .show(ctx, |ui| {
                match self.current_view {
                    View::Dashboard => views::dashboard::show(ui, self),
                    View::VmList | View::Templates => views::vm_list::show(ui, self),
                    View::Storage => views::storage::show(ui, self),
                    View::Network => views::network::show(ui, self),
                    View::Settings => views::settings::show(ui, self),
                }
            });

        // Dialogs
        if self.dialogs.show_login {
            widgets::login_dialog::show(ctx, self);
        }

        if self.dialogs.show_clone {
            widgets::clone_dialog::show(ctx, self);
        }

        if self.dialogs.show_cloud_init {
            widgets::cloud_init_dialog::show(ctx, self);
        }

        // Notifications
        self.show_notifications(ctx);

        // Request repaint for animations
        if self.loading_vms || self.loading_config || self.loading_storage
            || self.loading_network || self.loading_ips || self.action_promise.is_some() {
            ctx.request_repaint();
        }
    }
}

impl ProxmoxApp {
    fn process_promises(&mut self) {
        // VM list promise
        if let Some(promise) = self.vm_promise.take() {
            match promise.try_take() {
                Ok(Ok(vms)) => {
                    tracing::info!("Loaded {} VMs successfully", vms.len());
                    self.vms = vms;
                    self.loading_vms = false;
                    self.add_notification(&format!("Loaded {} VMs", self.vms.len()), NotificationLevel::Success);
                }
                Ok(Err(e)) => {
                    tracing::error!("Failed to load VMs: {}", e);
                    self.loading_vms = false;
                    // Truncate error message for notification
                    let msg = if e.len() > 100 {
                        format!("{}...", &e[..100])
                    } else {
                        e
                    };
                    self.add_notification(&format!("Error: {}", msg), NotificationLevel::Error);
                }
                Err(promise) => {
                    self.vm_promise = Some(promise);
                }
            }
        }

        // VM config promise
        if let Some(promise) = self.config_promise.take() {
            match promise.try_take() {
                Ok(Ok(config)) => {
                    tracing::info!("Loaded VM config successfully");
                    self.selected_vm_config = Some(config);
                    self.loading_config = false;
                }
                Ok(Err(e)) => {
                    tracing::error!("Failed to load VM config: {}", e);
                    self.loading_config = false;
                    let msg = if e.len() > 100 {
                        format!("{}...", &e[..100])
                    } else {
                        e
                    };
                    self.add_notification(&format!("Config error: {}", msg), NotificationLevel::Error);
                }
                Err(promise) => {
                    self.config_promise = Some(promise);
                }
            }
        }

        // Action promise
        if let Some(promise) = self.action_promise.take() {
            match promise.try_take() {
                Ok(Ok(msg)) => {
                    self.add_notification(&msg, NotificationLevel::Success);
                    self.status_message = None;
                    // Refresh VMs after action
                    self.refresh_vms();
                }
                Ok(Err(e)) => {
                    self.add_notification(&format!("Error: {}", e), NotificationLevel::Error);
                    self.status_message = None;
                }
                Err(promise) => {
                    self.action_promise = Some(promise);
                }
            }
        }

        // Storage promise
        if let Some(promise) = self.storage_promise.take() {
            match promise.try_take() {
                Ok(Ok(storages)) => {
                    tracing::info!("Loaded {} storages successfully", storages.len());
                    self.storages = storages;
                    self.loading_storage = false;
                }
                Ok(Err(e)) => {
                    tracing::error!("Failed to load storages: {}", e);
                    self.loading_storage = false;
                }
                Err(promise) => {
                    self.storage_promise = Some(promise);
                }
            }
        }

        // Network promise
        if let Some(promise) = self.network_promise.take() {
            match promise.try_take() {
                Ok(Ok(bridges)) => {
                    tracing::info!("Loaded {} network interfaces successfully", bridges.len());
                    self.network_bridges = bridges;
                    self.loading_network = false;
                }
                Ok(Err(e)) => {
                    tracing::error!("Failed to load network: {}", e);
                    self.loading_network = false;
                }
                Err(promise) => {
                    self.network_promise = Some(promise);
                }
            }
        }

        // IPs promise
        if let Some(promise) = self.ips_promise.take() {
            match promise.try_take() {
                Ok(Ok(ips)) => {
                    tracing::info!("Scanned {} VMs for IPs", ips.len());
                    self.vm_ips = ips;
                    self.loading_ips = false;

                    // Auto-create pools for detected VLANs if no pools exist
                    self.auto_create_pools_from_vlans();
                }
                Ok(Err(e)) => {
                    tracing::error!("Failed to scan IPs: {}", e);
                    self.loading_ips = false;
                }
                Err(promise) => {
                    self.ips_promise = Some(promise);
                }
            }
        }
    }

    fn auto_create_pools_from_vlans(&mut self) {
        use std::collections::HashMap;
        use std::net::{IpAddr, Ipv4Addr};

        // Group IPv4 IPs by VLAN (pools only support IPv4 ranges currently)
        let mut vlans: HashMap<u16, Vec<Ipv4Addr>> = HashMap::new();
        for vm in &self.vm_ips {
            for ip_entry in &vm.ips {
                if let (Some(vlan), IpAddr::V4(ipv4)) = (ip_entry.vlan, ip_entry.ip) {
                    vlans.entry(vlan).or_default().push(ipv4);
                }
            }
        }

        if vlans.is_empty() {
            return;
        }

        // Find VLAN-aware bridge
        let vlan_bridge = self.network_bridges.iter()
            .find(|b| b.iface_type == "bridge" && b.bridge_vlan_aware.unwrap_or(0) == 1)
            .map(|b| b.iface.clone())
            .unwrap_or_else(|| "vmbr0".to_string());

        let mut pools_created = 0;

        for (vlan, ips) in vlans {
            // Skip if pool already exists for this VLAN
            if self.network_pools.iter().any(|p| p.vlan == vlan) {
                continue;
            }

            // Detect network from IPs
            if let Some(first_ip) = ips.first() {
                let octets = first_ip.octets();

                // Assume /24 network
                let network = Ipv4Addr::new(octets[0], octets[1], octets[2], 0);
                let gateway = Ipv4Addr::new(octets[0], octets[1], octets[2], 1);
                let range_start = Ipv4Addr::new(octets[0], octets[1], octets[2], 10);
                let range_end = Ipv4Addr::new(octets[0], octets[1], octets[2], 250);

                let pool = NetworkPool {
                    name: format!("VLAN{}", vlan),
                    vlan,
                    bridge: vlan_bridge.clone(),
                    cidr: format!("{}/24", network),
                    gateway,
                    dns: vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()],
                    search_domain: None,
                    range_start,
                    range_end,
                    reserved: vec![gateway.to_string()],
                    description: Some(format!("Auto-created pool for VLAN {} (detected {} IPs)", vlan, ips.len())),
                };

                self.network_pools.push(pool);
                pools_created += 1;

                tracing::info!("Auto-created pool for VLAN {} with {} detected IPs", vlan, ips.len());
            }
        }

        if pools_created > 0 {
            // Save to config
            if let Some(ref mut config) = self.config {
                config.network_pools = self.network_pools.clone();
                if let Err(e) = config.save() {
                    tracing::error!("Failed to save auto-created pools: {}", e);
                }
            }

            self.add_notification(
                &format!("Auto-created {} IP pool(s) from detected VLANs", pools_created),
                NotificationLevel::Success
            );
        }
    }

    fn show_notifications(&self, ctx: &egui::Context) {
        let mut offset = 10.0;

        for notification in self.notifications.iter().rev() {
            let color = match notification.level {
                NotificationLevel::Info => Colors::INFO,
                NotificationLevel::Success => Colors::SUCCESS,
                NotificationLevel::Warning => Colors::WARNING,
                NotificationLevel::Error => Colors::ERROR,
            };

            egui::Area::new(egui::Id::new(format!("notification_{}", offset as u32)))
                .fixed_pos(egui::pos2(ctx.screen_rect().right() - 320.0, offset))
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(Colors::BG_MEDIUM)
                        .stroke(egui::Stroke::new(2.0, color))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.set_width(280.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("●").color(color));
                                ui.label(
                                    egui::RichText::new(&notification.message)
                                        .color(Colors::TEXT_PRIMARY),
                                );
                            });
                        });
                });

            offset += 60.0;
        }
    }
}
