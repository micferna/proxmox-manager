use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;
use std::path::PathBuf;
use anyhow::{Context, Result};

use crate::models::NetworkPool;

/// Application configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Proxmox server configuration
    pub server: ServerConfig,

    /// Default values for operations
    #[serde(default)]
    pub defaults: DefaultsConfig,

    /// Network pools for automatic IP assignment
    #[serde(default)]
    pub network_pools: Vec<NetworkPool>,

    /// Failover IPs pool (legacy)
    #[serde(default)]
    pub failover_ips: Vec<FailoverIpConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Proxmox host (e.g., "192.168.1.100:8006" or "proxmox.local")
    pub host: String,

    /// Username (without realm)
    pub username: String,

    /// Realm (pam, pve, etc.)
    #[serde(default = "default_realm")]
    pub realm: String,

    /// API token ID (alternative to password)
    pub token_id: Option<String>,

    /// API token secret
    pub token_secret: Option<String>,

    /// Verify SSL certificate
    #[serde(default)]
    pub verify_ssl: bool,

    /// Default node
    pub default_node: Option<String>,
}

fn default_realm() -> String {
    "pam".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DefaultsConfig {
    /// Default storage for new VMs
    pub storage: Option<String>,

    /// Default network bridge
    pub bridge: Option<String>,

    /// Default VLAN tag
    pub vlan: Option<u16>,

    /// Default memory (MB)
    pub memory: Option<u64>,

    /// Default CPU cores
    pub cores: Option<u32>,

    /// Default cloud-init user
    pub ci_user: Option<String>,

    /// Default DNS servers
    pub dns_servers: Option<Vec<String>>,

    /// Default search domain
    pub search_domain: Option<String>,

    /// Default SSH key path
    pub ssh_key_path: Option<String>,

    /// IPv4 gateway
    pub gateway4: Option<String>,

    /// IPv6 gateway
    pub gateway6: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailoverIpConfig {
    /// IP address
    pub ip: String,

    /// Associated MAC address (for some providers)
    pub mac: Option<String>,

    /// Comment/description
    pub comment: Option<String>,
}

impl AppConfig {
    /// Load configuration from file
    pub fn load() -> Result<Self> {
        let config_path = Self::config_path()?;

        if !config_path.exists() {
            return Err(anyhow::anyhow!(
                "Configuration file not found at {:?}. Run 'pvm init' to create one.",
                config_path
            ));
        }

        let content = std::fs::read_to_string(&config_path)
            .context("Failed to read configuration file")?;

        let config: AppConfig = toml::from_str(&content)
            .context("Failed to parse configuration file")?;

        Ok(config)
    }

    /// Save configuration to file
    pub fn save(&self) -> Result<()> {
        let config_path = Self::config_path()?;

        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let content = toml::to_string_pretty(self)
            .context("Failed to serialize configuration")?;

        std::fs::write(&config_path, content)
            .context("Failed to write configuration file")?;

        // Set restrictive permissions on config file (contains credentials)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&config_path, std::fs::Permissions::from_mode(0o600))?;
        }

        Ok(())
    }

    /// Get configuration file path
    pub fn config_path() -> Result<PathBuf> {
        let config_dir = dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not determine config directory"))?;

        Ok(config_dir.join("proxmox-manager").join("config.toml"))
    }

    /// Create default configuration
    pub fn default_with_host(host: &str, username: &str) -> Self {
        Self {
            server: ServerConfig {
                host: host.to_string(),
                username: username.to_string(),
                realm: "pam".to_string(),
                token_id: None,
                token_secret: None,
                verify_ssl: false,
                default_node: None,
            },
            defaults: DefaultsConfig {
                storage: Some("local-lvm".to_string()),
                bridge: Some("vmbr0".to_string()),
                vlan: None,
                memory: Some(2048),
                cores: Some(2),
                ci_user: Some("admin".to_string()),
                dns_servers: Some(vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()]),
                search_domain: None,
                ssh_key_path: dirs::home_dir()
                    .map(|h| h.join(".ssh").join("id_rsa.pub").to_string_lossy().to_string()),
                gateway4: None,
                gateway6: None,
            },
            network_pools: Vec::new(),
            failover_ips: Vec::new(),
        }
    }

    /// Find a network pool by name
    pub fn find_pool(&self, name: &str) -> Option<&NetworkPool> {
        self.network_pools.iter().find(|p| p.name.eq_ignore_ascii_case(name))
    }

    /// Find a network pool by VLAN tag
    pub fn find_pool_by_vlan(&self, vlan: u16) -> Option<&NetworkPool> {
        self.network_pools.iter().find(|p| p.vlan == vlan)
    }

    /// List all pool names
    pub fn pool_names(&self) -> Vec<&str> {
        self.network_pools.iter().map(|p| p.name.as_str()).collect()
    }

    /// Add a new network pool
    pub fn add_pool(&mut self, pool: NetworkPool) -> Result<()> {
        // Check for duplicate name
        if self.find_pool(&pool.name).is_some() {
            anyhow::bail!("Pool with name '{}' already exists", pool.name);
        }
        // Check for duplicate VLAN
        if self.find_pool_by_vlan(pool.vlan).is_some() {
            anyhow::bail!("Pool with VLAN {} already exists", pool.vlan);
        }
        self.network_pools.push(pool);
        self.save()?;
        Ok(())
    }

    /// Remove a network pool by name
    pub fn remove_pool(&mut self, name: &str) -> Result<bool> {
        let initial_len = self.network_pools.len();
        self.network_pools.retain(|p| !p.name.eq_ignore_ascii_case(name));
        if self.network_pools.len() < initial_len {
            self.save()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

