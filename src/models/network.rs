use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, Ipv6Addr};

/// Network interface configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInterface {
    pub name: String,
    pub model: NetworkModel,
    pub bridge: String,
    pub mac_address: Option<String>,
    pub vlan_tag: Option<u16>,
    pub firewall: bool,
    pub rate_limit: Option<f64>,
    pub queues: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum NetworkModel {
    #[default]
    VirtIO,
    E1000,
    RTL8139,
    VMXNet3,
}

impl std::fmt::Display for NetworkModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NetworkModel::VirtIO => write!(f, "virtio"),
            NetworkModel::E1000 => write!(f, "e1000"),
            NetworkModel::RTL8139 => write!(f, "rtl8139"),
            NetworkModel::VMXNet3 => write!(f, "vmxnet3"),
        }
    }
}

impl NetworkInterface {
    /// Parse network interface string from Proxmox format
    /// Example: "virtio=AA:BB:CC:DD:EE:FF,bridge=vmbr0,tag=100,firewall=1"
    pub fn parse(name: &str, config: &str) -> Option<Self> {
        let parts: Vec<&str> = config.split(',').collect();

        let mut model = NetworkModel::VirtIO;
        let mut mac_address = None;
        let mut bridge = "vmbr0".to_string();
        let mut vlan_tag = None;
        let mut firewall = false;
        let mut rate_limit = None;
        let mut queues = None;

        for part in parts {
            if let Some((key, value)) = part.split_once('=') {
                match key {
                    "virtio" | "e1000" | "rtl8139" | "vmxnet3" => {
                        model = match key {
                            "virtio" => NetworkModel::VirtIO,
                            "e1000" => NetworkModel::E1000,
                            "rtl8139" => NetworkModel::RTL8139,
                            "vmxnet3" => NetworkModel::VMXNet3,
                            _ => NetworkModel::VirtIO,
                        };
                        mac_address = Some(value.to_string());
                    }
                    "bridge" => bridge = value.to_string(),
                    "tag" => vlan_tag = value.parse().ok(),
                    "firewall" => firewall = value == "1",
                    "rate" => rate_limit = value.parse().ok(),
                    "queues" => queues = value.parse().ok(),
                    _ => {}
                }
            } else if part.contains(':') && part.len() == 17 {
                // Standalone MAC address
                mac_address = Some(part.to_string());
            }
        }

        Some(Self {
            name: name.to_string(),
            model,
            bridge,
            mac_address,
            vlan_tag,
            firewall,
            rate_limit,
            queues,
        })
    }

    /// Convert to Proxmox format string
    pub fn to_proxmox_string(&self) -> String {
        let mut parts = Vec::new();

        let mac = self.mac_address.clone().unwrap_or_else(|| generate_random_mac());
        parts.push(format!("{}={}", self.model, mac));
        parts.push(format!("bridge={}", self.bridge));

        if let Some(tag) = self.vlan_tag {
            parts.push(format!("tag={}", tag));
        }

        if self.firewall {
            parts.push("firewall=1".to_string());
        }

        if let Some(rate) = self.rate_limit {
            parts.push(format!("rate={}", rate));
        }

        if let Some(q) = self.queues {
            parts.push(format!("queues={}", q));
        }

        parts.join(",")
    }
}

/// VLAN configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vlan {
    pub id: u16,
    pub name: Option<String>,
    pub bridge: String,
    pub comment: Option<String>,
}

/// IP configuration for cloud-init
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpConfig {
    pub ipv4: Option<Ipv4Config>,
    pub ipv6: Option<Ipv6Config>,
    pub gateway4: Option<Ipv4Addr>,
    pub gateway6: Option<Ipv6Addr>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ipv4Config {
    pub address: Ipv4Addr,
    pub netmask: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ipv6Config {
    pub address: Ipv6Addr,
    pub prefix: u8,
}

impl IpConfig {
    /// Create DHCP configuration
    pub fn dhcp() -> Self {
        Self {
            ipv4: None,
            ipv6: None,
            gateway4: None,
            gateway6: None,
        }
    }

    /// Parse from Proxmox ipconfig string
    /// Example: "ip=192.168.1.100/24,gw=192.168.1.1,ip6=2001:db8::1/64,gw6=2001:db8::ffff"
    pub fn parse(config: &str) -> Option<Self> {
        let mut ipv4 = None;
        let mut ipv6 = None;
        let mut gateway4 = None;
        let mut gateway6 = None;

        for part in config.split(',') {
            if let Some((key, value)) = part.split_once('=') {
                match key {
                    "ip" => {
                        if value == "dhcp" {
                            // DHCP mode
                        } else if let Some((addr, mask)) = value.split_once('/') {
                            if let (Ok(address), Ok(netmask)) = (addr.parse(), mask.parse()) {
                                ipv4 = Some(Ipv4Config { address, netmask });
                            }
                        }
                    }
                    "ip6" => {
                        if value == "auto" || value == "dhcp" {
                            // Auto/DHCP mode
                        } else if let Some((addr, prefix)) = value.split_once('/') {
                            if let (Ok(address), Ok(prefix)) = (addr.parse(), prefix.parse()) {
                                ipv6 = Some(Ipv6Config { address, prefix });
                            }
                        }
                    }
                    "gw" => gateway4 = value.parse().ok(),
                    "gw6" => gateway6 = value.parse().ok(),
                    _ => {}
                }
            }
        }

        Some(Self {
            ipv4,
            ipv6,
            gateway4,
            gateway6,
        })
    }

    /// Convert to Proxmox ipconfig string
    pub fn to_proxmox_string(&self) -> String {
        let mut parts = Vec::new();

        if let Some(ref ipv4) = self.ipv4 {
            parts.push(format!("ip={}/{}", ipv4.address, ipv4.netmask));
        } else {
            parts.push("ip=dhcp".to_string());
        }

        if let Some(gw) = self.gateway4 {
            parts.push(format!("gw={}", gw));
        }

        if let Some(ref ipv6) = self.ipv6 {
            parts.push(format!("ip6={}/{}", ipv6.address, ipv6.prefix));
        }

        if let Some(gw6) = self.gateway6 {
            parts.push(format!("gw6={}", gw6));
        }

        parts.join(",")
    }
}

/// Failover IP configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailoverIp {
    pub ip: String,
    pub assigned_vmid: Option<u32>,
    pub mac_address: Option<String>,
    pub comment: Option<String>,
}

/// Generate a random MAC address with Proxmox prefix
pub fn generate_random_mac() -> String {
    use rand::Rng;
    let mut rng = rand::rng();

    // Use local administered address prefix
    format!(
        "BC:24:11:{:02X}:{:02X}:{:02X}",
        rng.random::<u8>(),
        rng.random::<u8>(),
        rng.random::<u8>()
    )
}

/// Proxmox network bridge information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkBridge {
    pub iface: String,
    #[serde(rename = "type")]
    pub iface_type: String,
    pub active: Option<u8>,
    pub method: Option<String>,
    pub address: Option<String>,
    pub netmask: Option<String>,
    pub gateway: Option<String>,
    pub bridge_ports: Option<String>,
    pub bridge_stp: Option<String>,
    pub bridge_fd: Option<String>,
    pub bridge_vlan_aware: Option<u8>,
    pub comments: Option<String>,
}
