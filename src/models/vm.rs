use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;

/// Helper module for deserializing numbers that might come as strings from Proxmox API
mod string_or_number {
    use serde::{self, Deserialize, Deserializer};

    pub fn deserialize_u32<'de, D>(deserializer: D) -> Result<u32, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum StringOrNumber {
            String(String),
            Number(u32),
        }

        match StringOrNumber::deserialize(deserializer)? {
            StringOrNumber::String(s) => s.parse().map_err(serde::de::Error::custom),
            StringOrNumber::Number(n) => Ok(n),
        }
    }

    pub fn deserialize_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum StringOrBool {
            String(String),
            Number(u8),
            Bool(bool),
        }

        match StringOrBool::deserialize(deserializer)? {
            StringOrBool::Bool(b) => Ok(b),
            StringOrBool::Number(n) => Ok(n != 0),
            StringOrBool::String(s) => match s.to_lowercase().as_str() {
                "true" | "1" | "yes" => Ok(true),
                _ => Ok(false),
            },
        }
    }

    pub fn deserialize_option_u64<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum StringOrNumber {
            String(String),
            Number(u64),
        }

        let opt: Option<StringOrNumber> = Option::deserialize(deserializer)?;
        match opt {
            Some(StringOrNumber::String(s)) => s
                .parse()
                .map(Some)
                .map_err(serde::de::Error::custom),
            Some(StringOrNumber::Number(n)) => Ok(Some(n)),
            None => Ok(None),
        }
    }

    pub fn deserialize_option_u32<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum StringOrNumber {
            String(String),
            Number(u32),
        }

        let opt: Option<StringOrNumber> = Option::deserialize(deserializer)?;
        match opt {
            Some(StringOrNumber::String(s)) => s
                .parse()
                .map(Some)
                .map_err(serde::de::Error::custom),
            Some(StringOrNumber::Number(n)) => Ok(Some(n)),
            None => Ok(None),
        }
    }

    pub fn deserialize_option_u8<'de, D>(deserializer: D) -> Result<Option<u8>, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum StringOrNumber {
            String(String),
            Number(u8),
        }

        let opt: Option<StringOrNumber> = Option::deserialize(deserializer)?;
        match opt {
            Some(StringOrNumber::String(s)) => s
                .parse()
                .map(Some)
                .map_err(serde::de::Error::custom),
            Some(StringOrNumber::Number(n)) => Ok(Some(n)),
            None => Ok(None),
        }
    }
}

/// Represents a Proxmox VM or Container
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vm {
    #[serde(deserialize_with = "string_or_number::deserialize_u32")]
    pub vmid: u32,
    pub name: Option<String>,
    pub node: String,
    #[serde(default)]
    pub status: VmStatus,
    #[serde(default, deserialize_with = "string_or_number::deserialize_bool")]
    pub template: bool,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u32")]
    pub cpus: Option<u32>,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u64")]
    pub maxmem: Option<u64>,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u64")]
    pub maxdisk: Option<u64>,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u64")]
    pub uptime: Option<u64>,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u64")]
    pub netin: Option<u64>,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u64")]
    pub netout: Option<u64>,
    #[serde(rename = "type", default)]
    pub vm_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub enum VmStatus {
    Running,
    Stopped,
    Paused,
    #[default]
    Unknown,
}

// Custom deserializer to handle any status string from Proxmox
impl<'de> serde::Deserialize<'de> for VmStatus {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Ok(match s.to_lowercase().as_str() {
            "running" => VmStatus::Running,
            "stopped" => VmStatus::Stopped,
            "paused" | "suspended" => VmStatus::Paused,
            _ => VmStatus::Unknown,
        })
    }
}

impl std::fmt::Display for VmStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VmStatus::Running => write!(f, "running"),
            VmStatus::Stopped => write!(f, "stopped"),
            VmStatus::Paused => write!(f, "paused"),
            VmStatus::Unknown => write!(f, "unknown"),
        }
    }
}

/// VM Configuration details
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VmConfig {
    pub name: Option<String>,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u64")]
    pub memory: Option<u64>,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u32")]
    pub cores: Option<u32>,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u32")]
    pub sockets: Option<u32>,
    pub cpu: Option<String>,
    pub ostype: Option<String>,
    pub boot: Option<String>,
    pub bootdisk: Option<String>,
    pub scsihw: Option<String>,
    pub agent: Option<String>,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u64")]
    pub balloon: Option<u64>,
    pub bios: Option<String>,
    pub description: Option<String>,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u8")]
    pub onboot: Option<u8>,
    #[serde(default, deserialize_with = "string_or_number::deserialize_option_u8")]
    pub template: Option<u8>,

    // Network interfaces (net0, net1, etc.)
    pub net0: Option<String>,
    pub net1: Option<String>,
    pub net2: Option<String>,
    pub net3: Option<String>,

    // Disks (scsi0, virtio0, ide0, etc.)
    pub scsi0: Option<String>,
    pub scsi1: Option<String>,
    pub virtio0: Option<String>,
    pub virtio1: Option<String>,
    pub ide0: Option<String>,
    pub ide2: Option<String>,

    // Cloud-init
    pub ciuser: Option<String>,
    pub cipassword: Option<String>,
    pub sshkeys: Option<String>,
    pub ipconfig0: Option<String>,
    pub ipconfig1: Option<String>,
    pub ipconfig2: Option<String>,
    pub nameserver: Option<String>,
    pub searchdomain: Option<String>,
    pub citype: Option<String>,
    pub cicustom: Option<String>,

    // Additional fields captured dynamically
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

impl VmConfig {
    /// Check if cloud-init is configured
    pub fn has_cloud_init(&self) -> bool {
        self.ciuser.is_some()
            || self.sshkeys.is_some()
            || self.ipconfig0.is_some()
            || self.nameserver.is_some()
            || self.cicustom.is_some()
            || self.extra.keys().any(|k| k.starts_with("ipconfig") || k.starts_with("ci"))
    }

    /// Get all network interfaces
    pub fn get_network_interfaces(&self) -> Vec<(String, String)> {
        let mut interfaces = Vec::new();

        if let Some(ref net) = self.net0 {
            interfaces.push(("net0".to_string(), net.clone()));
        }
        if let Some(ref net) = self.net1 {
            interfaces.push(("net1".to_string(), net.clone()));
        }
        if let Some(ref net) = self.net2 {
            interfaces.push(("net2".to_string(), net.clone()));
        }
        if let Some(ref net) = self.net3 {
            interfaces.push(("net3".to_string(), net.clone()));
        }

        // Check extra fields for more interfaces
        for (key, value) in &self.extra {
            if key.starts_with("net") && !interfaces.iter().any(|(k, _)| k == key) {
                if let Some(v) = value.as_str() {
                    interfaces.push((key.clone(), v.to_string()));
                }
            }
        }

        interfaces
    }

    /// Get all IP configs (cloud-init)
    pub fn get_ip_configs(&self) -> Vec<(String, String)> {
        let mut configs = Vec::new();

        if let Some(ref ip) = self.ipconfig0 {
            configs.push(("ipconfig0".to_string(), ip.clone()));
        }
        if let Some(ref ip) = self.ipconfig1 {
            configs.push(("ipconfig1".to_string(), ip.clone()));
        }
        if let Some(ref ip) = self.ipconfig2 {
            configs.push(("ipconfig2".to_string(), ip.clone()));
        }

        // Check extra fields
        for (key, value) in &self.extra {
            if key.starts_with("ipconfig") && !configs.iter().any(|(k, _)| k == key) {
                if let Some(v) = value.as_str() {
                    configs.push((key.clone(), v.to_string()));
                }
            }
        }

        configs
    }
}

/// Options for cloning a VM
#[derive(Debug, Clone, Default)]
pub struct CloneOptions {
    pub source_vmid: u32,
    pub target_vmid: Option<u32>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub full_clone: bool,
    pub target_node: Option<String>,
    pub target_storage: Option<String>,
    pub pool: Option<String>,
    pub format: Option<String>,
}

/// Options for creating a new VM
#[derive(Debug, Clone)]
pub struct CreateVmOptions {
    pub vmid: Option<u32>,
    pub name: String,
    pub node: String,
    pub memory: u64,
    pub cores: u32,
    pub sockets: u32,
    pub cpu_type: String,
    pub os_type: String,
    pub storage: String,
    pub disk_size: String,
    pub network_bridge: String,
    pub vlan_tag: Option<u16>,
    pub start_on_boot: bool,
}

impl Default for CreateVmOptions {
    fn default() -> Self {
        Self {
            vmid: None,
            name: "new-vm".to_string(),
            node: "pve".to_string(),
            memory: 2048,
            cores: 2,
            sockets: 1,
            cpu_type: "host".to_string(),
            os_type: "l26".to_string(),
            storage: "local-lvm".to_string(),
            disk_size: "32G".to_string(),
            network_bridge: "vmbr0".to_string(),
            vlan_tag: None,
            start_on_boot: false,
        }
    }
}
