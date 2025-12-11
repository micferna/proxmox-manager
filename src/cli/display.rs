use crate::models::*;
use colored::*;
use tabled::{Table, Tabled, settings::{Style, Modify, object::Columns, Alignment, Width, peaker::PriorityMax}};

/// VM display for table
#[derive(Tabled)]
pub struct VmDisplay {
    #[tabled(rename = "VMID")]
    pub vmid: String,
    #[tabled(rename = "Name")]
    pub name: String,
    #[tabled(rename = "Status")]
    pub status: String,
    #[tabled(rename = "Type")]
    pub vm_type: String,
    #[tabled(rename = "Node")]
    pub node: String,
    #[tabled(rename = "CPU")]
    pub cpu: String,
    #[tabled(rename = "Memory")]
    pub memory: String,
    #[tabled(rename = "Uptime")]
    pub uptime: String,
}

impl From<&Vm> for VmDisplay {
    fn from(vm: &Vm) -> Self {
        let status_colored = match vm.status {
            VmStatus::Running => "running".green().to_string(),
            VmStatus::Stopped => "stopped".red().to_string(),
            VmStatus::Paused => "paused".yellow().to_string(),
            VmStatus::Unknown => "unknown".dimmed().to_string(),
        };

        let vm_type = if vm.template {
            "template".cyan().to_string()
        } else {
            vm.vm_type.as_deref().unwrap_or("qemu").to_string()
        };

        Self {
            vmid: vm.vmid.to_string(),
            name: vm.name.clone().unwrap_or_else(|| "-".to_string()),
            status: status_colored,
            vm_type,
            node: vm.node.clone(),
            cpu: vm.cpus.map(|c| c.to_string()).unwrap_or_else(|| "-".to_string()),
            memory: vm
                .maxmem
                .map(|m| format_memory(m))
                .unwrap_or_else(|| "-".to_string()),
            uptime: vm
                .uptime
                .map(|u| format_uptime(u))
                .unwrap_or_else(|| "-".to_string()),
        }
    }
}

/// Display a list of VMs as a table
pub fn display_vm_list(vms: &[Vm]) {
    if vms.is_empty() {
        println!("{}", "No VMs found.".dimmed());
        return;
    }

    let displays: Vec<VmDisplay> = vms.iter().map(VmDisplay::from).collect();

    // Get terminal width, default to 120 if unavailable
    let term_width = terminal_size::terminal_size()
        .map(|(w, _)| w.0 as usize)
        .unwrap_or(120);

    let table = Table::new(displays)
        .with(Style::rounded())
        // VMID: right-aligned (numbers)
        .with(Modify::new(Columns::single(0)).with(Alignment::right()))
        // CPU: right-aligned (numbers)
        .with(Modify::new(Columns::single(5)).with(Alignment::right()))
        // Memory: right-aligned (numbers)
        .with(Modify::new(Columns::single(6)).with(Alignment::right()))
        // Uptime: right-aligned
        .with(Modify::new(Columns::single(7)).with(Alignment::right()))
        // Truncate to terminal width
        .with(Width::wrap(term_width).priority(PriorityMax::default()))
        .to_string();

    println!("{}", table);
    println!("\nTotal: {} VMs", vms.len().to_string().bold());
}

/// Display detailed VM configuration
pub fn display_vm_details(vm: &Vm, config: &VmConfig) {
    println!("\n{}", "═".repeat(60).dimmed());
    println!("{} {}", "VM Details:".bold(), vm.vmid.to_string().cyan().bold());
    println!("{}", "═".repeat(60).dimmed());

    // Basic info
    println!("\n{}", "Basic Information".bold().underline());
    println!("  {} {}", "Name:".dimmed(), config.name.as_deref().unwrap_or("-"));
    println!("  {} {}", "Node:".dimmed(), vm.node);
    println!("  {} {}", "Status:".dimmed(), format_status(&vm.status));
    println!("  {} {}", "Template:".dimmed(), if vm.template { "Yes".cyan() } else { "No".normal() });

    if let Some(ref desc) = config.description {
        println!("  {} {}", "Description:".dimmed(), desc);
    }

    // Hardware
    println!("\n{}", "Hardware".bold().underline());
    println!(
        "  {} {} cores, {} sockets",
        "CPU:".dimmed(),
        config.cores.unwrap_or(1),
        config.sockets.unwrap_or(1)
    );
    if let Some(ref cpu_type) = config.cpu {
        println!("  {} {}", "CPU Type:".dimmed(), cpu_type);
    }
    println!(
        "  {} {}",
        "Memory:".dimmed(),
        config.memory.map(|m| format_memory(m * 1024 * 1024)).unwrap_or_else(|| "-".to_string())
    );
    if let Some(balloon) = config.balloon {
        println!("  {} {} MB", "Balloon:".dimmed(), balloon / (1024 * 1024));
    }

    // Network interfaces
    let networks = config.get_network_interfaces();
    if !networks.is_empty() {
        println!("\n{}", "Network Interfaces".bold().underline());
        for (name, net_config) in &networks {
            if let Some(iface) = NetworkInterface::parse(name, net_config) {
                println!("  {} {}", format!("{}:", name).dimmed(), format_network_interface(&iface));
            } else {
                println!("  {} {}", format!("{}:", name).dimmed(), net_config);
            }
        }
    }

    // Cloud-init
    if config.has_cloud_init() {
        println!("\n{}", "Cloud-Init Configuration".bold().underline());

        if let Some(ref user) = config.ciuser {
            println!("  {} {}", "User:".dimmed(), user);
        }

        if config.sshkeys.is_some() {
            println!("  {} {}", "SSH Keys:".dimmed(), "Configured".green());
        }

        if let Some(ref ns) = config.nameserver {
            println!("  {} {}", "DNS:".dimmed(), ns);
        }

        if let Some(ref sd) = config.searchdomain {
            println!("  {} {}", "Search Domain:".dimmed(), sd);
        }

        let ip_configs = config.get_ip_configs();
        for (name, ip_config) in &ip_configs {
            println!("  {} {}", format!("{}:", name).dimmed(), ip_config);
        }
    }

    // Boot settings
    println!("\n{}", "Boot Settings".bold().underline());
    if let Some(onboot) = config.onboot {
        println!("  {} {}", "Start on boot:".dimmed(), if onboot == 1 { "Yes" } else { "No" });
    }
    if let Some(ref boot) = config.boot {
        println!("  {} {}", "Boot order:".dimmed(), boot);
    }
    if let Some(ref bios) = config.bios {
        println!("  {} {}", "BIOS:".dimmed(), bios);
    }

    println!("\n{}", "═".repeat(60).dimmed());
}

/// Format network interface for display
fn format_network_interface(iface: &NetworkInterface) -> String {
    let mut parts = vec![
        format!("{}", iface.model),
        format!("bridge={}", iface.bridge),
    ];

    if let Some(ref mac) = iface.mac_address {
        parts.push(format!("mac={}", mac));
    }

    if let Some(vlan) = iface.vlan_tag {
        parts.push(format!("vlan={}", vlan.to_string().yellow()));
    }

    if iface.firewall {
        parts.push("firewall=on".to_string());
    }

    parts.join(", ")
}

/// Format status with color
fn format_status(status: &VmStatus) -> ColoredString {
    match status {
        VmStatus::Running => "Running".green(),
        VmStatus::Stopped => "Stopped".red(),
        VmStatus::Paused => "Paused".yellow(),
        VmStatus::Unknown => "Unknown".dimmed(),
    }
}

/// Format memory size
pub fn format_memory(bytes: u64) -> String {
    const GB: u64 = 1024 * 1024 * 1024;
    const MB: u64 = 1024 * 1024;

    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else {
        format!("{} MB", bytes / MB)
    }
}

/// Format uptime
pub fn format_uptime(seconds: u64) -> String {
    if seconds == 0 {
        return "-".to_string();
    }

    let days = seconds / 86400;
    let hours = (seconds % 86400) / 3600;
    let minutes = (seconds % 3600) / 60;

    if days > 0 {
        format!("{}d {}h", days, hours)
    } else if hours > 0 {
        format!("{}h {}m", hours, minutes)
    } else {
        format!("{}m", minutes)
    }
}

/// Storage display for table
#[derive(Tabled)]
pub struct StorageDisplay {
    #[tabled(rename = "Storage")]
    pub name: String,
    #[tabled(rename = "Type")]
    pub storage_type: String,
    #[tabled(rename = "Content")]
    pub content: String,
    #[tabled(rename = "Used")]
    pub used: String,
    #[tabled(rename = "Total")]
    pub total: String,
    #[tabled(rename = "Usage %")]
    pub usage: String,
}

impl From<&Storage> for StorageDisplay {
    fn from(s: &Storage) -> Self {
        let usage = s.usage_percent().map(|p| {
            let pct = format!("{:.1}%", p);
            if p > 90.0 {
                pct.red().to_string()
            } else if p > 75.0 {
                pct.yellow().to_string()
            } else {
                pct.green().to_string()
            }
        }).unwrap_or_else(|| "-".to_string());

        Self {
            name: s.storage.clone(),
            storage_type: s.storage_type.clone(),
            content: s.content.clone().unwrap_or_else(|| "-".to_string()),
            used: s.used_human(),
            total: s.total_human(),
            usage,
        }
    }
}

/// Display storage list
pub fn display_storage_list(storages: &[Storage]) {
    if storages.is_empty() {
        println!("{}", "No storage found.".dimmed());
        return;
    }

    let displays: Vec<StorageDisplay> = storages.iter().map(StorageDisplay::from).collect();

    let table = Table::new(displays)
        .with(Style::rounded())
        // Used: right-aligned (numbers)
        .with(Modify::new(Columns::single(3)).with(Alignment::right()))
        // Total: right-aligned (numbers)
        .with(Modify::new(Columns::single(4)).with(Alignment::right()))
        // Usage %: right-aligned (numbers)
        .with(Modify::new(Columns::single(5)).with(Alignment::right()))
        .to_string();

    println!("{}", table);
}

/// Display success message
pub fn success(msg: &str) {
    println!("{} {}", "✓".green().bold(), msg);
}

/// Display error message
pub fn error(msg: &str) {
    eprintln!("{} {}", "✗".red().bold(), msg);
}

/// Display warning message
pub fn warn(msg: &str) {
    println!("{} {}", "⚠".yellow().bold(), msg);
}

/// Display info message
pub fn info(msg: &str) {
    println!("{} {}", "ℹ".blue().bold(), msg);
}

/// Display a spinner while waiting
pub fn spinner(msg: &str) -> indicatif::ProgressBar {
    let pb = indicatif::ProgressBar::new_spinner();
    pb.set_style(
        indicatif::ProgressStyle::default_spinner()
            .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏")
            .template("{spinner:.cyan} {msg}")
            .unwrap(),
    );
    pb.set_message(msg.to_string());
    pb.enable_steady_tick(std::time::Duration::from_millis(80));
    pb
}
