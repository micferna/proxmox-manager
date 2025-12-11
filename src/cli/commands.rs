use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "pvm")]
#[command(about = "Proxmox VM Manager - Manage VMs, cloning, cloud-init, VLANs and failover IPs")]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Proxmox host (overrides config)
    #[arg(short = 'H', long, global = true)]
    pub host: Option<String>,

    /// Username (overrides config)
    #[arg(short, long, global = true)]
    pub user: Option<String>,

    /// Node to operate on (overrides config)
    #[arg(short, long, global = true)]
    pub node: Option<String>,

    /// Output format
    #[arg(short, long, global = true, default_value = "table")]
    pub format: OutputFormat,

    /// Verbose output
    #[arg(short, long, global = true)]
    pub verbose: bool,
}

#[derive(Clone, Debug, Default, clap::ValueEnum)]
pub enum OutputFormat {
    #[default]
    Table,
    Json,
    Quiet,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Initialize configuration
    Init,

    /// List all VMs and templates
    #[command(alias = "ls")]
    List {
        /// Show only templates
        #[arg(short, long)]
        templates: bool,

        /// Show only running VMs
        #[arg(short, long)]
        running: bool,

        /// Filter by node
        #[arg(long)]
        node: Option<String>,
    },

    /// Show VM details
    #[command(alias = "info")]
    Show {
        /// VM ID
        vmid: u32,
    },

    /// Clone a VM or template
    Clone {
        /// Source VM ID (optional, interactive if not provided)
        #[arg(short, long)]
        source: Option<u32>,

        /// Target VM ID (auto-generated if not provided)
        #[arg(short = 'i', long)]
        target_id: Option<u32>,

        /// New VM name
        #[arg(short, long)]
        name: Option<String>,

        /// Full clone (not linked)
        #[arg(short, long)]
        full: bool,

        /// Target storage
        #[arg(long)]
        storage: Option<String>,

        /// Configure cloud-init after clone
        #[arg(long)]
        cloud_init: bool,

        /// Network pool for automatic IP assignment
        #[arg(short, long)]
        pool: Option<String>,

        /// Wait for clone to complete
        #[arg(short, long)]
        wait: bool,
    },

    /// Start a VM
    Start {
        /// VM ID(s)
        vmids: Vec<u32>,
    },

    /// Stop a VM
    Stop {
        /// VM ID(s)
        vmids: Vec<u32>,

        /// Force stop (don't wait for graceful shutdown)
        #[arg(short, long)]
        force: bool,
    },

    /// Reboot a VM
    Reboot {
        /// VM ID(s)
        vmids: Vec<u32>,
    },

    /// Shutdown a VM gracefully
    Shutdown {
        /// VM ID(s)
        vmids: Vec<u32>,
    },

    /// Delete a VM
    Delete {
        /// VM ID(s)
        vmids: Vec<u32>,

        /// Purge (remove all associated data)
        #[arg(short, long)]
        purge: bool,

        /// Skip confirmation
        #[arg(short, long)]
        yes: bool,
    },

    /// Convert VM to template
    Template {
        /// VM ID
        vmid: u32,
    },

    /// Create a new VM
    Create {
        /// VM name
        #[arg(short, long)]
        name: Option<String>,

        /// Interactive mode
        #[arg(short, long)]
        interactive: bool,
    },

    /// Cloud-init configuration
    #[command(subcommand)]
    CloudInit(CloudInitCommands),

    /// Network configuration
    #[command(subcommand)]
    Network(NetworkCommands),

    /// VLAN management
    #[command(subcommand)]
    Vlan(VlanCommands),

    /// Failover IP management
    #[command(subcommand)]
    Failover(FailoverCommands),

    /// Network pool management (IP allocation)
    #[command(subcommand)]
    Pool(PoolCommands),

    /// IP allocation management
    #[command(subcommand)]
    Ip(IpCommands),

    /// Storage information
    Storage {
        /// Node name
        node: Option<String>,
    },

    /// Show nodes
    Nodes,
}

#[derive(Subcommand)]
pub enum CloudInitCommands {
    /// Configure cloud-init for a VM
    Set {
        /// VM ID
        vmid: u32,

        /// Cloud-init user
        #[arg(short, long)]
        user: Option<String>,

        /// SSH key file path
        #[arg(short, long)]
        ssh_key: Option<String>,

        /// DNS servers (comma separated)
        #[arg(short, long)]
        dns: Option<String>,

        /// IPv4 address with CIDR (e.g., 192.168.1.100/24)
        #[arg(long)]
        ip: Option<String>,

        /// IPv4 gateway
        #[arg(long)]
        gateway: Option<String>,

        /// IPv6 address with prefix
        #[arg(long)]
        ip6: Option<String>,

        /// IPv6 gateway
        #[arg(long)]
        gateway6: Option<String>,

        /// Use DHCP for IPv4
        #[arg(long)]
        dhcp: bool,

        /// Interactive mode
        #[arg(short, long)]
        interactive: bool,
    },

    /// Show cloud-init configuration
    Show {
        /// VM ID
        vmid: u32,
    },

    /// Regenerate cloud-init drive
    Regenerate {
        /// VM ID
        vmid: u32,
    },
}

#[derive(Subcommand)]
pub enum NetworkCommands {
    /// List network interfaces of a VM
    List {
        /// VM ID
        vmid: u32,
    },

    /// Add network interface to VM
    Add {
        /// VM ID
        vmid: u32,

        /// Interface number (0-3)
        #[arg(short, long)]
        interface: Option<u32>,

        /// Bridge name
        #[arg(short, long)]
        bridge: Option<String>,

        /// VLAN tag
        #[arg(short, long)]
        vlan: Option<u16>,

        /// Interactive mode
        #[arg(short = 'I', long)]
        interactive: bool,
    },

    /// Remove network interface from VM
    Remove {
        /// VM ID
        vmid: u32,

        /// Interface number
        interface: u32,
    },

    /// Show node network bridges
    Bridges {
        /// Node name
        node: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum VlanCommands {
    /// Set VLAN tag on VM interface
    Set {
        /// VM ID
        vmid: u32,

        /// Interface number (default: 0)
        #[arg(short, long, default_value = "0")]
        interface: u32,

        /// VLAN tag (1-4094)
        tag: u16,
    },

    /// Remove VLAN tag from VM interface
    Remove {
        /// VM ID
        vmid: u32,

        /// Interface number (default: 0)
        #[arg(short, long, default_value = "0")]
        interface: u32,
    },

    /// Interactive VLAN configuration
    Interactive {
        /// VM ID
        vmid: u32,
    },
}

#[derive(Subcommand)]
pub enum FailoverCommands {
    /// List configured failover IPs
    List,

    /// Assign failover IP to VM
    Assign {
        /// IP address
        #[arg(short, long)]
        ip: Option<String>,

        /// VM ID
        #[arg(short, long)]
        vmid: Option<u32>,

        /// Interactive mode
        #[arg(short = 'I', long)]
        interactive: bool,
    },

    /// Show failover IP assignments
    Status,
}

#[derive(Subcommand)]
pub enum PoolCommands {
    /// List all network pools
    #[command(alias = "ls")]
    List,

    /// Show details of a specific pool
    Show {
        /// Pool name
        name: String,
    },

    /// Add a new network pool
    Add {
        /// Pool name
        #[arg(short, long)]
        name: Option<String>,

        /// VLAN tag (1-4094)
        #[arg(short, long)]
        vlan: Option<u16>,

        /// Network CIDR (e.g., 192.168.100.0/24)
        #[arg(short, long)]
        cidr: Option<String>,

        /// Gateway IP
        #[arg(short, long)]
        gateway: Option<String>,

        /// Network bridge
        #[arg(short, long)]
        bridge: Option<String>,

        /// IP range start
        #[arg(long)]
        range_start: Option<String>,

        /// IP range end
        #[arg(long)]
        range_end: Option<String>,

        /// DNS servers (comma separated)
        #[arg(short, long)]
        dns: Option<String>,

        /// Interactive mode (recommended)
        #[arg(short = 'I', long)]
        interactive: bool,
    },

    /// Remove a network pool
    Remove {
        /// Pool name
        name: String,

        /// Skip confirmation
        #[arg(short, long)]
        yes: bool,
    },

    /// Show available IPs in a pool
    Available {
        /// Pool name
        name: String,

        /// Limit number of IPs shown
        #[arg(short, long, default_value = "20")]
        limit: usize,
    },
}

#[derive(Subcommand)]
pub enum IpCommands {
    /// List all IP allocations
    #[command(alias = "ls")]
    List {
        /// Filter by pool name
        #[arg(short, long)]
        pool: Option<String>,
    },

    /// Show allocation for a specific VM
    Show {
        /// VM ID
        vmid: u32,
    },

    /// Manually allocate an IP to a VM
    Allocate {
        /// VM ID
        vmid: u32,

        /// Pool name
        #[arg(short, long)]
        pool: String,

        /// Specific IP (auto if not provided)
        #[arg(short, long)]
        ip: Option<String>,
    },

    /// Release IP allocation for a VM
    Release {
        /// VM ID
        vmid: u32,

        /// Skip confirmation
        #[arg(short, long)]
        yes: bool,
    },

    /// Sync allocations with actual VMs (cleanup orphaned allocations)
    Sync {
        /// Dry run (show what would be done)
        #[arg(short, long)]
        dry_run: bool,
    },
}
