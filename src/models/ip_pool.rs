use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::str::FromStr;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use ipnetwork::Ipv4Network;
use serde::{Deserialize, Serialize};

// ============================================================================
// FILE LOCKING - Prevents race conditions when multiple processes allocate IPs
// ============================================================================

/// File-based lock for IP allocation operations
pub struct IpAllocationLock {
    _file: File,
    path: PathBuf,
}

impl IpAllocationLock {
    /// Acquire an exclusive lock for IP allocation operations
    /// This prevents race conditions when multiple pvm processes run simultaneously
    pub fn acquire() -> Result<Self> {
        let lock_path = Self::lock_path()?;

        if let Some(parent) = lock_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        // Open or create lock file
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&lock_path)
            .context("Failed to open lock file")?;

        // Try to acquire exclusive lock with timeout
        use std::time::{Duration, Instant};
        let timeout = Duration::from_secs(10);
        let start = Instant::now();

        loop {
            // Try non-blocking lock first
            match Self::try_lock(&file) {
                Ok(()) => {
                    // Write PID to lock file for debugging
                    let mut f = file.try_clone()?;
                    writeln!(f, "{}", std::process::id())?;

                    return Ok(Self {
                        _file: file,
                        path: lock_path,
                    });
                }
                Err(_) if start.elapsed() < timeout => {
                    // Wait a bit and retry
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    anyhow::bail!("Failed to acquire IP allocation lock after {:?}: {}", timeout, e);
                }
            }
        }
    }

    #[cfg(unix)]
    fn try_lock(file: &File) -> Result<()> {
        use std::os::unix::io::AsRawFd;
        let fd = file.as_raw_fd();
        let result = unsafe {
            libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB)
        };
        if result == 0 {
            Ok(())
        } else {
            Err(anyhow::anyhow!("Lock held by another process"))
        }
    }

    #[cfg(not(unix))]
    fn try_lock(_file: &File) -> Result<()> {
        // On non-Unix systems, just proceed (less safe but functional)
        Ok(())
    }

    fn lock_path() -> Result<PathBuf> {
        let config_dir = dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not determine config directory"))?;
        Ok(config_dir.join("proxmox-manager").join(".ip_allocation.lock"))
    }
}

impl Drop for IpAllocationLock {
    fn drop(&mut self) {
        // Lock is released when file is closed
        // Optionally remove lock file
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Network pool configuration for automatic IP assignment
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPool {
    /// Pool name (e.g., "Production", "Development")
    pub name: String,

    /// VLAN tag (1-4094)
    pub vlan: u16,

    /// Network bridge (e.g., "vmbr0")
    pub bridge: String,

    /// Network CIDR (e.g., "192.168.100.0/24")
    pub cidr: String,

    /// Gateway IP address
    pub gateway: Ipv4Addr,

    /// DNS servers
    #[serde(default)]
    pub dns: Vec<String>,

    /// Search domain
    pub search_domain: Option<String>,

    /// IP range start (first assignable IP)
    pub range_start: Ipv4Addr,

    /// IP range end (last assignable IP)
    pub range_end: Ipv4Addr,

    /// Reserved IPs (won't be assigned automatically)
    #[serde(default)]
    pub reserved: Vec<String>,

    /// Description/comment
    pub description: Option<String>,
}

impl NetworkPool {
    /// Parse the CIDR and return the network
    pub fn network(&self) -> Result<Ipv4Network> {
        Ipv4Network::from_str(&self.cidr).context("Invalid CIDR format")
    }

    /// Get the netmask as prefix length (e.g., 24 for /24)
    pub fn prefix_len(&self) -> Result<u8> {
        Ok(self.network()?.prefix())
    }

    /// Check if an IP is within the pool's assignable range
    pub fn is_in_range(&self, ip: Ipv4Addr) -> bool {
        let ip_u32 = u32::from(ip);
        let start_u32 = u32::from(self.range_start);
        let end_u32 = u32::from(self.range_end);
        ip_u32 >= start_u32 && ip_u32 <= end_u32
    }

    /// Check if an IP is reserved
    pub fn is_reserved(&self, ip: Ipv4Addr) -> bool {
        let ip_str = ip.to_string();
        for reserved in &self.reserved {
            if reserved.contains('-') {
                // Range format: "192.168.1.1-192.168.1.10"
                if let Some((start, end)) = reserved.split_once('-') {
                    if let (Ok(start_ip), Ok(end_ip)) =
                        (Ipv4Addr::from_str(start.trim()), Ipv4Addr::from_str(end.trim()))
                    {
                        let ip_u32 = u32::from(ip);
                        if ip_u32 >= u32::from(start_ip) && ip_u32 <= u32::from(end_ip) {
                            return true;
                        }
                    }
                }
            } else if reserved == &ip_str {
                return true;
            }
        }
        false
    }

    /// Get all IPs in the assignable range
    pub fn all_ips(&self) -> Vec<Ipv4Addr> {
        let start = u32::from(self.range_start);
        let end = u32::from(self.range_end);
        (start..=end).map(Ipv4Addr::from).collect()
    }

    /// Get available IPs (not reserved and not allocated)
    pub fn available_ips(&self, allocated: &[Ipv4Addr]) -> Vec<Ipv4Addr> {
        self.all_ips()
            .into_iter()
            .filter(|ip| !self.is_reserved(*ip) && !allocated.contains(ip))
            .collect()
    }

    /// Get the next available IP from the pool
    pub fn next_available_ip(&self, allocated: &[Ipv4Addr]) -> Option<Ipv4Addr> {
        self.available_ips(allocated).into_iter().next()
    }

    /// Total IPs in range
    pub fn total_ips(&self) -> u32 {
        let start = u32::from(self.range_start);
        let end = u32::from(self.range_end);
        end - start + 1
    }

    /// Count reserved IPs
    pub fn reserved_count(&self) -> u32 {
        let mut count = 0;
        for reserved in &self.reserved {
            if reserved.contains('-') {
                if let Some((start, end)) = reserved.split_once('-') {
                    if let (Ok(start_ip), Ok(end_ip)) =
                        (Ipv4Addr::from_str(start.trim()), Ipv4Addr::from_str(end.trim()))
                    {
                        count += u32::from(end_ip) - u32::from(start_ip) + 1;
                    }
                }
            } else {
                count += 1;
            }
        }
        count
    }
}

/// IP allocation record (supports both IPv4 and IPv6)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpAllocation {
    /// Allocated IP address (IPv4 or IPv6)
    #[serde(with = "ip_addr_serde")]
    pub ip: IpAddr,

    /// VM ID that owns this IP
    pub vmid: u32,

    /// Pool name this allocation belongs to
    pub pool: String,

    /// VM name (for display purposes)
    pub vm_name: Option<String>,

    /// When the IP was allocated
    pub allocated_at: DateTime<Utc>,

    /// Optional comment
    pub comment: Option<String>,
}

/// Custom serde for IpAddr to handle both IPv4 and IPv6
mod ip_addr_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::net::IpAddr;
    use std::str::FromStr;

    pub fn serialize<S>(ip: &IpAddr, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        ip.to_string().serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<IpAddr, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        IpAddr::from_str(&s).map_err(serde::de::Error::custom)
    }
}

/// IP allocations storage
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IpAllocations {
    pub allocations: Vec<IpAllocation>,
}

impl IpAllocations {
    /// Load allocations from file
    pub fn load() -> Result<Self> {
        let path = Self::allocations_path()?;

        if !path.exists() {
            return Ok(Self::default());
        }

        let content = std::fs::read_to_string(&path).context("Failed to read IP allocations file")?;

        toml::from_str(&content).context("Failed to parse IP allocations file")
    }

    /// Save allocations to file
    pub fn save(&self) -> Result<()> {
        let path = Self::allocations_path()?;

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let content = toml::to_string_pretty(self).context("Failed to serialize IP allocations")?;

        std::fs::write(&path, content).context("Failed to write IP allocations file")?;

        Ok(())
    }

    /// Get allocations file path
    pub fn allocations_path() -> Result<PathBuf> {
        let config_dir =
            dirs::config_dir().ok_or_else(|| anyhow::anyhow!("Could not determine config directory"))?;

        Ok(config_dir.join("proxmox-manager").join("ip_allocations.toml"))
    }

    /// Find allocation by IP (supports both IPv4 and IPv6)
    pub fn find_by_ip(&self, ip: IpAddr) -> Option<&IpAllocation> {
        self.allocations.iter().find(|a| a.ip == ip)
    }

    /// Find allocation by VMID
    pub fn find_by_vmid(&self, vmid: u32) -> Option<&IpAllocation> {
        self.allocations.iter().find(|a| a.vmid == vmid)
    }

    /// Find all allocations for a pool
    pub fn find_by_pool(&self, pool: &str) -> Vec<&IpAllocation> {
        self.allocations.iter().filter(|a| a.pool == pool).collect()
    }

    /// Get all allocated IPs for a pool (supports both IPv4 and IPv6)
    pub fn allocated_ips_for_pool(&self, pool: &str) -> Vec<IpAddr> {
        self.allocations
            .iter()
            .filter(|a| a.pool == pool)
            .map(|a| a.ip)
            .collect()
    }

    /// Allocate an IP to a VM (supports both IPv4 and IPv6)
    pub fn allocate(&mut self, ip: IpAddr, vmid: u32, pool: &str, vm_name: Option<String>) -> Result<()> {
        // Check if IP is already allocated
        if self.find_by_ip(ip).is_some() {
            anyhow::bail!("IP {} is already allocated", ip);
        }

        self.allocations.push(IpAllocation {
            ip,
            vmid,
            pool: pool.to_string(),
            vm_name,
            allocated_at: Utc::now(),
            comment: None,
        });

        self.save()?;
        Ok(())
    }

    /// Release an IP allocation by VMID
    pub fn release_by_vmid(&mut self, vmid: u32) -> Result<Option<IpAllocation>> {
        if let Some(pos) = self.allocations.iter().position(|a| a.vmid == vmid) {
            let allocation = self.allocations.remove(pos);
            self.save()?;
            Ok(Some(allocation))
        } else {
            Ok(None)
        }
    }

    /// Release an IP allocation by IP (supports both IPv4 and IPv6)
    pub fn release_by_ip(&mut self, ip: IpAddr) -> Result<Option<IpAllocation>> {
        if let Some(pos) = self.allocations.iter().position(|a| a.ip == ip) {
            let allocation = self.allocations.remove(pos);
            self.save()?;
            Ok(Some(allocation))
        } else {
            Ok(None)
        }
    }

    /// Update VM name for an allocation
    pub fn update_vm_name(&mut self, vmid: u32, name: &str) -> Result<()> {
        if let Some(allocation) = self.allocations.iter_mut().find(|a| a.vmid == vmid) {
            allocation.vm_name = Some(name.to_string());
            self.save()?;
        }
        Ok(())
    }

    /// Remove allocations for VMs that no longer exist
    /// Returns the list of released allocations
    pub fn cleanup_orphaned(&mut self, existing_vmids: &std::collections::HashSet<u32>) -> Result<Vec<IpAllocation>> {
        let orphaned: Vec<IpAllocation> = self.allocations
            .iter()
            .filter(|a| !existing_vmids.contains(&a.vmid))
            .cloned()
            .collect();

        if !orphaned.is_empty() {
            self.allocations.retain(|a| existing_vmids.contains(&a.vmid));
            self.save()?;
        }

        Ok(orphaned)
    }

    /// Check if an IP is allocated (regardless of pool, supports both IPv4 and IPv6)
    pub fn is_ip_allocated(&self, ip: IpAddr) -> bool {
        self.allocations.iter().any(|a| a.ip == ip)
    }

    // ========== IPv4-specific helper methods for CLI compatibility ==========

    /// Find allocation by IPv4 address
    pub fn find_by_ipv4(&self, ip: Ipv4Addr) -> Option<&IpAllocation> {
        self.find_by_ip(IpAddr::V4(ip))
    }

    /// Get all allocated IPv4 IPs for a pool (for pool range calculations)
    pub fn allocated_ipv4_for_pool(&self, pool: &str) -> Vec<Ipv4Addr> {
        self.allocations
            .iter()
            .filter(|a| a.pool == pool)
            .filter_map(|a| match a.ip {
                IpAddr::V4(ipv4) => Some(ipv4),
                IpAddr::V6(_) => None,
            })
            .collect()
    }

    /// Allocate an IPv4 to a VM (convenience method for pools that only support IPv4)
    pub fn allocate_v4(&mut self, ip: Ipv4Addr, vmid: u32, pool: &str, vm_name: Option<String>) -> Result<()> {
        self.allocate(IpAddr::V4(ip), vmid, pool, vm_name)
    }
}

// ============================================================================
// DETECTED IPS - IPs discovered from Proxmox VM configurations
// ============================================================================

/// An IP detected from a VM's cloud-init or network configuration (supports IPv4 and IPv6)
#[derive(Debug, Clone)]
pub struct DetectedIp {
    pub ip: IpAddr,
    pub vmid: u32,
    pub vm_name: Option<String>,
    pub vlan: Option<u16>,
    pub interface: String,
    pub source: IpSource,
}

/// Where the IP was detected from
#[derive(Debug, Clone, PartialEq)]
pub enum IpSource {
    /// From cloud-init ipconfig
    CloudInit,
    /// From QEMU guest agent
    GuestAgent,
    /// From our allocation tracking
    Tracked,
}

/// Result of scanning Proxmox for IP usage
#[derive(Debug, Clone, Default)]
pub struct IpScanResult {
    /// IPs detected on VMs
    pub detected_ips: Vec<DetectedIp>,
    /// Our tracked allocations
    pub tracked_allocations: Vec<IpAllocation>,
    /// Orphaned allocations (VM no longer exists)
    pub orphaned: Vec<IpAllocation>,
    /// Conflicts (same IP on multiple VMs or tracked but different VM)
    pub conflicts: Vec<IpConflict>,
    /// Untracked IPs (detected but not in our allocation system)
    pub untracked: Vec<DetectedIp>,
}

/// An IP conflict detected (supports IPv4 and IPv6)
#[derive(Debug, Clone)]
pub struct IpConflict {
    pub ip: IpAddr,
    pub description: String,
    pub vmids: Vec<u32>,
}

impl IpScanResult {
    /// Get all IPs that are in use (detected + tracked, deduplicated)
    pub fn all_used_ips(&self) -> Vec<IpAddr> {
        let mut ips: std::collections::HashSet<IpAddr> = std::collections::HashSet::new();

        for detected in &self.detected_ips {
            ips.insert(detected.ip);
        }
        for tracked in &self.tracked_allocations {
            ips.insert(tracked.ip);
        }

        ips.into_iter().collect()
    }

    /// Get IPs used in a specific VLAN
    pub fn ips_in_vlan(&self, vlan: u16) -> Vec<&DetectedIp> {
        self.detected_ips
            .iter()
            .filter(|d| d.vlan == Some(vlan))
            .collect()
    }

    /// Check if there are any issues that need attention
    pub fn has_issues(&self) -> bool {
        !self.orphaned.is_empty() || !self.conflicts.is_empty()
    }

    /// Get a summary string
    pub fn summary(&self) -> String {
        format!(
            "Detected: {}, Tracked: {}, Orphaned: {}, Conflicts: {}, Untracked: {}",
            self.detected_ips.len(),
            self.tracked_allocations.len(),
            self.orphaned.len(),
            self.conflicts.len(),
            self.untracked.len()
        )
    }
}

/// Helper to parse IPv4 from cloud-init ipconfig string
/// Format: "ip=192.168.1.100/24,gw=192.168.1.1"
pub fn parse_ip_from_ipconfig(ipconfig: &str) -> Option<Ipv4Addr> {
    for part in ipconfig.split(',') {
        if let Some(value) = part.strip_prefix("ip=") {
            // Handle "dhcp" case
            if value == "dhcp" {
                return None;
            }
            // Parse "192.168.1.100/24" format
            let ip_str = value.split('/').next()?;
            return Ipv4Addr::from_str(ip_str).ok();
        }
    }
    None
}

/// Helper to parse IPv6 from cloud-init ipconfig string
/// Format: "ip6=2001:db8::1/64,gw6=2001:db8::ffff"
pub fn parse_ipv6_from_ipconfig(ipconfig: &str) -> Option<Ipv6Addr> {
    for part in ipconfig.split(',') {
        if let Some(value) = part.strip_prefix("ip6=") {
            // Handle "dhcp" or "auto" case
            if value == "dhcp" || value == "auto" {
                return None;
            }
            // Parse "2001:db8::1/64" format
            let ip_str = value.split('/').next()?;
            return Ipv6Addr::from_str(ip_str).ok();
        }
    }
    None
}

/// Helper to parse any IP (IPv4 or IPv6) from cloud-init ipconfig string
/// Returns a vector of IpAddr (can contain both IPv4 and IPv6)
pub fn parse_all_ips_from_ipconfig(ipconfig: &str) -> Vec<IpAddr> {
    let mut ips = Vec::new();

    // Try to parse IPv4
    if let Some(ipv4) = parse_ip_from_ipconfig(ipconfig) {
        ips.push(IpAddr::V4(ipv4));
    }

    // Try to parse IPv6
    if let Some(ipv6) = parse_ipv6_from_ipconfig(ipconfig) {
        ips.push(IpAddr::V6(ipv6));
    }

    ips
}

/// Helper to extract VLAN tag from network config string
/// Format: "virtio=XX:XX:XX:XX:XX:XX,bridge=vmbr0,tag=100"
pub fn parse_vlan_from_net_config(net_config: &str) -> Option<u16> {
    for part in net_config.split(',') {
        if let Some(value) = part.strip_prefix("tag=") {
            return value.parse().ok();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_pool() -> NetworkPool {
        NetworkPool {
            name: "Test".to_string(),
            vlan: 100,
            bridge: "vmbr0".to_string(),
            cidr: "192.168.100.0/24".to_string(),
            gateway: Ipv4Addr::new(192, 168, 100, 1),
            dns: vec!["1.1.1.1".to_string()],
            search_domain: None,
            range_start: Ipv4Addr::new(192, 168, 100, 10),
            range_end: Ipv4Addr::new(192, 168, 100, 20),
            reserved: vec![
                "192.168.100.15".to_string(),
                "192.168.100.18-192.168.100.20".to_string(),
            ],
            description: None,
        }
    }

    #[test]
    fn test_is_in_range() {
        let pool = create_test_pool();
        assert!(pool.is_in_range(Ipv4Addr::new(192, 168, 100, 10)));
        assert!(pool.is_in_range(Ipv4Addr::new(192, 168, 100, 15)));
        assert!(pool.is_in_range(Ipv4Addr::new(192, 168, 100, 20)));
        assert!(!pool.is_in_range(Ipv4Addr::new(192, 168, 100, 9)));
        assert!(!pool.is_in_range(Ipv4Addr::new(192, 168, 100, 21)));
    }

    #[test]
    fn test_is_reserved() {
        let pool = create_test_pool();
        assert!(pool.is_reserved(Ipv4Addr::new(192, 168, 100, 15)));
        assert!(pool.is_reserved(Ipv4Addr::new(192, 168, 100, 18)));
        assert!(pool.is_reserved(Ipv4Addr::new(192, 168, 100, 19)));
        assert!(pool.is_reserved(Ipv4Addr::new(192, 168, 100, 20)));
        assert!(!pool.is_reserved(Ipv4Addr::new(192, 168, 100, 10)));
        assert!(!pool.is_reserved(Ipv4Addr::new(192, 168, 100, 14)));
    }

    #[test]
    fn test_available_ips() {
        let pool = create_test_pool();
        let allocated = vec![Ipv4Addr::new(192, 168, 100, 10)];
        let available = pool.available_ips(&allocated);

        // Should have: 11, 12, 13, 14, 16, 17 (6 IPs)
        // Not: 10 (allocated), 15 (reserved), 18-20 (reserved)
        assert_eq!(available.len(), 6);
        assert!(!available.contains(&Ipv4Addr::new(192, 168, 100, 10)));
        assert!(!available.contains(&Ipv4Addr::new(192, 168, 100, 15)));
        assert!(available.contains(&Ipv4Addr::new(192, 168, 100, 11)));
    }
}
