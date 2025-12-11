use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Cloud-init configuration
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CloudInitConfig {
    /// Username for the VM
    pub user: Option<String>,

    /// Password (hashed or plain)
    pub password: Option<String>,

    /// SSH public keys (newline separated, URL encoded in API)
    pub ssh_keys: Vec<String>,

    /// DNS servers
    pub nameservers: Vec<String>,

    /// Search domains
    pub searchdomains: Vec<String>,

    /// IP configurations per interface
    pub ip_configs: HashMap<String, IpConfiguration>,

    /// Cloud-init type (configdrive2, nocloud)
    pub ci_type: Option<String>,

    /// Custom cloud-init file
    pub custom: Option<String>,

    /// Upgrade packages on first boot
    pub upgrade: bool,
}

/// IP configuration for a specific interface
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IpConfiguration {
    /// IPv4 address with CIDR (e.g., "192.168.1.100/24") or "dhcp"
    pub ipv4: Option<String>,

    /// IPv4 gateway
    pub gateway4: Option<String>,

    /// IPv6 address with prefix or "auto"/"dhcp"
    pub ipv6: Option<String>,

    /// IPv6 gateway
    pub gateway6: Option<String>,
}

impl IpConfiguration {
    /// Create a DHCP configuration
    pub fn dhcp() -> Self {
        Self {
            ipv4: Some("dhcp".to_string()),
            ipv6: None,
            gateway4: None,
            gateway6: None,
        }
    }

    /// Create a static IPv4 configuration
    pub fn static_v4(address: &str, netmask: u8, gateway: Option<&str>) -> Self {
        Self {
            ipv4: Some(format!("{}/{}", address, netmask)),
            gateway4: gateway.map(|s| s.to_string()),
            ipv6: None,
            gateway6: None,
        }
    }

    /// Create a dual-stack configuration
    pub fn dual_stack(
        ipv4_addr: &str,
        ipv4_mask: u8,
        gw4: Option<&str>,
        ipv6_addr: &str,
        ipv6_prefix: u8,
        gw6: Option<&str>,
    ) -> Self {
        Self {
            ipv4: Some(format!("{}/{}", ipv4_addr, ipv4_mask)),
            gateway4: gw4.map(|s| s.to_string()),
            ipv6: Some(format!("{}/{}", ipv6_addr, ipv6_prefix)),
            gateway6: gw6.map(|s| s.to_string()),
        }
    }

    /// Convert to Proxmox ipconfig string
    pub fn to_proxmox_string(&self) -> String {
        let mut parts = Vec::new();

        if let Some(ref ipv4) = self.ipv4 {
            parts.push(format!("ip={}", ipv4));
        }

        if let Some(ref gw4) = self.gateway4 {
            parts.push(format!("gw={}", gw4));
        }

        if let Some(ref ipv6) = self.ipv6 {
            parts.push(format!("ip6={}", ipv6));
        }

        if let Some(ref gw6) = self.gateway6 {
            parts.push(format!("gw6={}", gw6));
        }

        parts.join(",")
    }

    /// Parse from Proxmox ipconfig string
    pub fn from_proxmox_string(s: &str) -> Self {
        let mut config = Self::default();

        for part in s.split(',') {
            if let Some((key, value)) = part.split_once('=') {
                match key {
                    "ip" => config.ipv4 = Some(value.to_string()),
                    "gw" => config.gateway4 = Some(value.to_string()),
                    "ip6" => config.ipv6 = Some(value.to_string()),
                    "gw6" => config.gateway6 = Some(value.to_string()),
                    _ => {}
                }
            }
        }

        config
    }
}

impl CloudInitConfig {
    /// Create a new cloud-init config with defaults
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an SSH key
    pub fn add_ssh_key(&mut self, key: &str) {
        self.ssh_keys.push(key.to_string());
    }

    /// Set IP configuration for an interface
    pub fn set_ip_config(&mut self, iface: &str, config: IpConfiguration) {
        self.ip_configs.insert(iface.to_string(), config);
    }

    /// Convert SSH keys to URL-encoded format for Proxmox API
    pub fn ssh_keys_encoded(&self) -> Option<String> {
        if self.ssh_keys.is_empty() {
            return None;
        }

        let keys = self.ssh_keys.join("\n");
        Some(urlencoding::encode(&keys).to_string())
    }

    /// Convert to Proxmox API parameters
    pub fn to_api_params(&self) -> HashMap<String, String> {
        let mut params = HashMap::new();

        if let Some(ref user) = self.user {
            params.insert("ciuser".to_string(), user.clone());
        }

        if let Some(ref password) = self.password {
            params.insert("cipassword".to_string(), password.clone());
        }

        if let Some(encoded) = self.ssh_keys_encoded() {
            params.insert("sshkeys".to_string(), encoded);
        }

        if !self.nameservers.is_empty() {
            params.insert("nameserver".to_string(), self.nameservers.join(" "));
        }

        if !self.searchdomains.is_empty() {
            params.insert("searchdomain".to_string(), self.searchdomains.join(" "));
        }

        for (iface, config) in &self.ip_configs {
            let key = format!("ipconfig{}", iface.trim_start_matches("net"));
            params.insert(key, config.to_proxmox_string());
        }

        if let Some(ref ci_type) = self.ci_type {
            params.insert("citype".to_string(), ci_type.clone());
        }

        if let Some(ref custom) = self.custom {
            params.insert("cicustom".to_string(), custom.clone());
        }

        params
    }
}

/// Default SSH key templates for common providers
pub struct SshKeyTemplates;

impl SshKeyTemplates {
    /// Read SSH public key from file
    pub fn from_file(path: &str) -> std::io::Result<String> {
        std::fs::read_to_string(path).map(|s| s.trim().to_string())
    }

    /// Get default SSH key path
    pub fn default_key_path() -> Option<String> {
        dirs::home_dir().map(|h| {
            h.join(".ssh")
                .join("id_rsa.pub")
                .to_string_lossy()
                .to_string()
        })
    }

    /// Get ed25519 key path
    pub fn ed25519_key_path() -> Option<String> {
        dirs::home_dir().map(|h| {
            h.join(".ssh")
                .join("id_ed25519.pub")
                .to_string_lossy()
                .to_string()
        })
    }
}

/// URL encoding helper
mod urlencoding {
    pub fn encode(input: &str) -> String {
        let mut encoded = String::new();
        for byte in input.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    encoded.push(byte as char);
                }
                _ => {
                    encoded.push_str(&format!("%{:02X}", byte));
                }
            }
        }
        encoded
    }
}
