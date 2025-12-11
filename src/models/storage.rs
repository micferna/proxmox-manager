use serde::{Deserialize, Serialize};

/// Proxmox storage information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Storage {
    pub storage: String,
    #[serde(rename = "type")]
    pub storage_type: String,
    pub content: Option<String>,
    pub active: Option<u8>,
    pub enabled: Option<u8>,
    pub shared: Option<u8>,
    pub total: Option<u64>,
    pub used: Option<u64>,
    pub avail: Option<u64>,
    #[serde(rename = "used_fraction")]
    pub used_fraction: Option<f64>,
}

impl Storage {
    /// Check if storage supports a specific content type
    pub fn supports_content(&self, content_type: &str) -> bool {
        self.content
            .as_ref()
            .map(|c| c.split(',').any(|t| t.trim() == content_type))
            .unwrap_or(false)
    }

    /// Check if storage supports VM images
    pub fn supports_images(&self) -> bool {
        self.supports_content("images")
    }

    /// Check if storage supports ISO files
    pub fn supports_iso(&self) -> bool {
        self.supports_content("iso")
    }

    /// Check if storage supports backups
    pub fn supports_backup(&self) -> bool {
        self.supports_content("backup")
    }

    /// Check if storage supports snippets (cloud-init)
    pub fn supports_snippets(&self) -> bool {
        self.supports_content("snippets")
    }

    /// Get usage percentage
    pub fn usage_percent(&self) -> Option<f64> {
        self.used_fraction.map(|f| f * 100.0)
    }

    /// Format total size
    pub fn total_human(&self) -> String {
        self.total.map(|t| format_bytes(t)).unwrap_or_else(|| "-".to_string())
    }

    /// Format used size
    pub fn used_human(&self) -> String {
        self.used.map(|u| format_bytes(u)).unwrap_or_else(|| "-".to_string())
    }

    /// Format available size
    pub fn avail_human(&self) -> String {
        self.avail.map(|a| format_bytes(a)).unwrap_or_else(|| "-".to_string())
    }
}

/// Storage content item (ISO, backup, etc.)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageContent {
    pub volid: String,
    pub format: Option<String>,
    pub size: Option<u64>,
    pub ctime: Option<u64>,
    pub content: Option<String>,
    pub vmid: Option<u32>,
    pub notes: Option<String>,
}

/// Disk information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskInfo {
    pub name: String,
    pub storage: String,
    pub size: u64,
    pub format: String,
    pub path: String,
}

impl DiskInfo {
    /// Parse disk configuration from Proxmox format
    /// Example: "local-lvm:vm-100-disk-0,size=32G"
    pub fn parse(name: &str, config: &str) -> Option<Self> {
        let parts: Vec<&str> = config.split(',').collect();

        if parts.is_empty() {
            return None;
        }

        let storage_part = parts[0];
        let (storage, path) = storage_part.split_once(':')?;

        let mut size = 0u64;
        let mut format = "raw".to_string();

        for part in parts.iter().skip(1) {
            if let Some((key, value)) = part.split_once('=') {
                match key {
                    "size" => {
                        size = parse_size(value);
                    }
                    "format" => {
                        format = value.to_string();
                    }
                    _ => {}
                }
            }
        }

        Some(Self {
            name: name.to_string(),
            storage: storage.to_string(),
            size,
            format,
            path: path.to_string(),
        })
    }

    /// Format size in human readable format
    pub fn size_human(&self) -> String {
        format_bytes(self.size)
    }
}

/// Parse size string to bytes
fn parse_size(s: &str) -> u64 {
    let s = s.trim();

    if s.is_empty() {
        return 0;
    }

    let (num_str, unit) = if s.ends_with('G') || s.ends_with('g') {
        (&s[..s.len() - 1], 1024 * 1024 * 1024)
    } else if s.ends_with('M') || s.ends_with('m') {
        (&s[..s.len() - 1], 1024 * 1024)
    } else if s.ends_with('K') || s.ends_with('k') {
        (&s[..s.len() - 1], 1024)
    } else if s.ends_with('T') || s.ends_with('t') {
        (&s[..s.len() - 1], 1024 * 1024 * 1024 * 1024)
    } else {
        (s, 1)
    };

    num_str.parse::<u64>().unwrap_or(0) * unit
}

/// Format bytes to human readable string
pub fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    const TB: u64 = GB * 1024;

    if bytes >= TB {
        format!("{:.2} TB", bytes as f64 / TB as f64)
    } else if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}
