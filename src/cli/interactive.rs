use crate::api::ProxmoxClient;
use crate::config::AppConfig;
use crate::models::*;
use anyhow::Result;
use dialoguer::{theme::ColorfulTheme, Confirm, Input, MultiSelect, Password, Select};
use rand::Rng;
use std::collections::HashMap;

/// Interactive VM clone wizard
pub async fn clone_wizard(
    client: &ProxmoxClient,
    config: &AppConfig,
    source_vmid: Option<u32>,
) -> Result<CloneOptions> {
    let theme = ColorfulTheme::default();

    // Get all VMs
    let vms = client.get_all_vms().await?;
    let templates: Vec<&Vm> = vms.iter().filter(|vm| vm.template).collect();

    // Select source VM/template
    let source = if let Some(vmid) = source_vmid {
        vms.iter()
            .find(|vm| vm.vmid == vmid)
            .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?
    } else {
        let choices: Vec<String> = if !templates.is_empty() {
            templates
                .iter()
                .map(|vm| {
                    format!(
                        "{} - {} ({})",
                        vm.vmid,
                        vm.name.as_deref().unwrap_or("-"),
                        vm.node
                    )
                })
                .collect()
        } else {
            vms.iter()
                .map(|vm| {
                    format!(
                        "{} - {} ({}) {}",
                        vm.vmid,
                        vm.name.as_deref().unwrap_or("-"),
                        vm.node,
                        if vm.template { "[template]" } else { "" }
                    )
                })
                .collect()
        };

        let selection = Select::with_theme(&theme)
            .with_prompt("Select source VM/template")
            .items(&choices)
            .default(0)
            .interact()?;

        if !templates.is_empty() {
            templates[selection]
        } else {
            &vms[selection]
        }
    };

    println!("Source: {} ({})", source.vmid, source.name.as_deref().unwrap_or("-"));

    // Generate new VMID
    let next_vmid = client.find_next_vmid(source.vmid + 1).await?;
    let target_vmid: u32 = Input::with_theme(&theme)
        .with_prompt("New VM ID")
        .default(next_vmid)
        .interact()?;

    // VM name
    let default_name = format!(
        "{}-clone",
        source.name.as_deref().unwrap_or(&format!("vm-{}", source.vmid))
    );
    let name: String = Input::with_theme(&theme)
        .with_prompt("New VM name")
        .default(default_name)
        .interact()?;

    // Full clone?
    let full_clone = Confirm::with_theme(&theme)
        .with_prompt("Full clone (independent disk)?")
        .default(true)
        .interact()?;

    // Target storage (for full clone)
    let target_storage = if full_clone {
        let storages = client.get_storage(&source.node).await?;
        let storage_choices: Vec<String> = storages
            .iter()
            .filter(|s| s.supports_images())
            .map(|s| format!("{} ({} free)", s.storage, s.avail_human()))
            .collect();

        if !storage_choices.is_empty() {
            let storage_idx = Select::with_theme(&theme)
                .with_prompt("Target storage")
                .items(&storage_choices)
                .default(0)
                .interact()?;

            Some(
                storages
                    .iter()
                    .filter(|s| s.supports_images())
                    .nth(storage_idx)
                    .map(|s| s.storage.clone())
                    .unwrap_or_else(|| config.defaults.storage.clone().unwrap_or_default()),
            )
        } else {
            config.defaults.storage.clone()
        }
    } else {
        None
    };

    // Description
    let description: String = Input::with_theme(&theme)
        .with_prompt("Description (optional)")
        .allow_empty(true)
        .interact()?;

    Ok(CloneOptions {
        source_vmid: source.vmid,
        target_vmid: Some(target_vmid),
        name: Some(name),
        description: if description.is_empty() {
            None
        } else {
            Some(description)
        },
        full_clone,
        target_node: None,
        target_storage,
        pool: None,
        format: None,
    })
}

/// Interactive cloud-init configuration wizard
pub async fn cloud_init_wizard(
    client: &ProxmoxClient,
    config: &AppConfig,
    vmid: u32,
    node: &str,
) -> Result<CloudInitConfig> {
    let theme = ColorfulTheme::default();

    let mut ci_config = CloudInitConfig::new();

    // Get current VM config to show existing values
    let vm_config = client.get_vm_config(node, vmid).await?;

    println!("\n--- Cloud-Init Configuration for VM {} ---\n", vmid);

    // User
    let default_user = vm_config
        .ciuser
        .clone()
        .or_else(|| config.defaults.ci_user.clone())
        .unwrap_or_else(|| "admin".to_string());

    let user: String = Input::with_theme(&theme)
        .with_prompt("Username")
        .default(default_user)
        .interact()?;
    ci_config.user = Some(user);

    // Password (optional)
    if Confirm::with_theme(&theme)
        .with_prompt("Set password?")
        .default(false)
        .interact()?
    {
        let password = Password::with_theme(&theme)
            .with_prompt("Password")
            .with_confirmation("Confirm password", "Passwords don't match")
            .interact()?;
        ci_config.password = Some(password);
    }

    // SSH keys
    if Confirm::with_theme(&theme)
        .with_prompt("Add SSH keys?")
        .default(true)
        .interact()?
    {
        let key_options = vec![
            "From default (~/.ssh/id_rsa.pub)",
            "From ed25519 (~/.ssh/id_ed25519.pub)",
            "From custom file",
            "Enter manually",
        ];

        let key_choice = Select::with_theme(&theme)
            .with_prompt("SSH key source")
            .items(&key_options)
            .default(0)
            .interact()?;

        let key = match key_choice {
            0 => {
                if let Some(path) = SshKeyTemplates::default_key_path() {
                    SshKeyTemplates::from_file(&path).ok()
                } else {
                    None
                }
            }
            1 => {
                if let Some(path) = SshKeyTemplates::ed25519_key_path() {
                    SshKeyTemplates::from_file(&path).ok()
                } else {
                    None
                }
            }
            2 => {
                let path: String = Input::with_theme(&theme)
                    .with_prompt("SSH key file path")
                    .interact()?;
                SshKeyTemplates::from_file(&path).ok()
            }
            3 => {
                let key: String = Input::with_theme(&theme)
                    .with_prompt("SSH public key")
                    .interact()?;
                Some(key)
            }
            _ => None,
        };

        if let Some(k) = key {
            ci_config.add_ssh_key(&k);
            println!("  SSH key added.");
        } else {
            println!("  Failed to load SSH key.");
        }
    }

    // DNS servers
    let default_dns = config
        .defaults
        .dns_servers
        .clone()
        .map(|d| d.join(" "))
        .unwrap_or_else(|| "1.1.1.1 8.8.8.8".to_string());

    let dns: String = Input::with_theme(&theme)
        .with_prompt("DNS servers (space separated)")
        .default(default_dns)
        .interact()?;

    ci_config.nameservers = dns.split_whitespace().map(|s| s.to_string()).collect();

    // Search domain
    if let Some(ref sd) = config.defaults.search_domain {
        let search: String = Input::with_theme(&theme)
            .with_prompt("Search domain")
            .default(sd.clone())
            .allow_empty(true)
            .interact()?;
        if !search.is_empty() {
            ci_config.searchdomains.push(search);
        }
    }

    // IP configuration
    println!("\n--- Network Configuration ---");

    let ip_mode = Select::with_theme(&theme)
        .with_prompt("IP configuration mode")
        .items(&["DHCP", "Static IPv4", "Static IPv4 + IPv6", "Manual"])
        .default(0)
        .interact()?;

    match ip_mode {
        0 => {
            // DHCP
            ci_config.set_ip_config("0", IpConfiguration::dhcp());
        }
        1 => {
            // Static IPv4
            let ipv4: String = Input::with_theme(&theme)
                .with_prompt("IPv4 address (e.g., 192.168.1.100)")
                .interact()?;

            let netmask: u8 = Input::with_theme(&theme)
                .with_prompt("Netmask (CIDR, e.g., 24)")
                .default(24u8)
                .interact()?;

            let gateway: String = Input::with_theme(&theme)
                .with_prompt("Gateway")
                .default(
                    config
                        .defaults
                        .gateway4
                        .clone()
                        .unwrap_or_else(|| "192.168.1.1".to_string()),
                )
                .interact()?;

            ci_config.set_ip_config(
                "0",
                IpConfiguration::static_v4(&ipv4, netmask, Some(&gateway)),
            );
        }
        2 => {
            // Dual stack
            let ipv4: String = Input::with_theme(&theme)
                .with_prompt("IPv4 address")
                .interact()?;

            let mask4: u8 = Input::with_theme(&theme)
                .with_prompt("IPv4 netmask (CIDR)")
                .default(24u8)
                .interact()?;

            let gw4: String = Input::with_theme(&theme)
                .with_prompt("IPv4 gateway")
                .interact()?;

            let ipv6: String = Input::with_theme(&theme)
                .with_prompt("IPv6 address")
                .interact()?;

            let prefix6: u8 = Input::with_theme(&theme)
                .with_prompt("IPv6 prefix")
                .default(64u8)
                .interact()?;

            let gw6: String = Input::with_theme(&theme)
                .with_prompt("IPv6 gateway")
                .allow_empty(true)
                .interact()?;

            ci_config.set_ip_config(
                "0",
                IpConfiguration::dual_stack(
                    &ipv4,
                    mask4,
                    Some(&gw4),
                    &ipv6,
                    prefix6,
                    if gw6.is_empty() { None } else { Some(&gw6) },
                ),
            );
        }
        3 => {
            // Manual - let user enter raw string
            let raw: String = Input::with_theme(&theme)
                .with_prompt("IP config (e.g., ip=192.168.1.100/24,gw=192.168.1.1)")
                .interact()?;

            ci_config.set_ip_config("0", IpConfiguration::from_proxmox_string(&raw));
        }
        _ => {}
    }

    Ok(ci_config)
}

/// Interactive network configuration wizard
pub async fn network_wizard(
    client: &ProxmoxClient,
    config: &AppConfig,
    vmid: u32,
    node: &str,
) -> Result<NetworkInterface> {
    let theme = ColorfulTheme::default();

    // Get available bridges
    let bridges = client.get_node_network(node).await?;
    let bridge_names: Vec<String> = bridges
        .iter()
        .filter(|b| b.iface_type == "bridge")
        .map(|b| b.iface.clone())
        .collect();

    let default_bridge = config
        .defaults
        .bridge
        .clone()
        .unwrap_or_else(|| "vmbr0".to_string());

    let bridge = if !bridge_names.is_empty() {
        let default_idx = bridge_names
            .iter()
            .position(|b| b == &default_bridge)
            .unwrap_or(0);

        let idx = Select::with_theme(&theme)
            .with_prompt("Bridge")
            .items(&bridge_names)
            .default(default_idx)
            .interact()?;

        bridge_names[idx].clone()
    } else {
        Input::with_theme(&theme)
            .with_prompt("Bridge")
            .default(default_bridge)
            .interact()?
    };

    // Model
    let models = vec!["VirtIO (recommended)", "E1000", "RTL8139", "VMXNet3"];
    let model_idx = Select::with_theme(&theme)
        .with_prompt("Network model")
        .items(&models)
        .default(0)
        .interact()?;

    let model = match model_idx {
        0 => NetworkModel::VirtIO,
        1 => NetworkModel::E1000,
        2 => NetworkModel::RTL8139,
        3 => NetworkModel::VMXNet3,
        _ => NetworkModel::VirtIO,
    };

    // VLAN tag
    let vlan_tag = if Confirm::with_theme(&theme)
        .with_prompt("Configure VLAN tag?")
        .default(config.defaults.vlan.is_some())
        .interact()?
    {
        let tag: u16 = Input::with_theme(&theme)
            .with_prompt("VLAN tag (1-4094)")
            .default(config.defaults.vlan.unwrap_or(1))
            .interact()?;
        Some(tag)
    } else {
        None
    };

    // Firewall
    let firewall = Confirm::with_theme(&theme)
        .with_prompt("Enable firewall?")
        .default(true)
        .interact()?;

    // Generate MAC or custom
    let mac_address = if Confirm::with_theme(&theme)
        .with_prompt("Generate random MAC address?")
        .default(true)
        .interact()?
    {
        Some(generate_random_mac())
    } else {
        let mac: String = Input::with_theme(&theme)
            .with_prompt("MAC address (XX:XX:XX:XX:XX:XX)")
            .interact()?;
        Some(mac)
    };

    Ok(NetworkInterface {
        name: String::new(), // Will be set by caller
        model,
        bridge,
        mac_address,
        vlan_tag,
        firewall,
        rate_limit: None,
        queues: None,
    })
}

/// Interactive VLAN management
pub async fn vlan_wizard(
    client: &ProxmoxClient,
    vmid: u32,
    node: &str,
) -> Result<(u32, Option<u16>)> {
    let theme = ColorfulTheme::default();

    // Get current config
    let vm_config = client.get_vm_config(node, vmid).await?;
    let networks = vm_config.get_network_interfaces();

    if networks.is_empty() {
        println!("No network interfaces found on VM {}", vmid);
        return Err(anyhow::anyhow!("No network interfaces"));
    }

    // Display current interfaces
    println!("\nCurrent network interfaces:");
    for (i, (name, config)) in networks.iter().enumerate() {
        if let Some(iface) = NetworkInterface::parse(name, config) {
            let vlan_str = iface
                .vlan_tag
                .map(|v| format!("VLAN {}", v))
                .unwrap_or_else(|| "No VLAN".to_string());
            println!("  {}: {} on {} ({})", i, name, iface.bridge, vlan_str);
        }
    }

    // Select interface
    let iface_names: Vec<String> = networks.iter().map(|(n, _)| n.clone()).collect();
    let iface_idx = Select::with_theme(&theme)
        .with_prompt("Select interface")
        .items(&iface_names)
        .default(0)
        .interact()?;

    let iface_num: u32 = iface_names[iface_idx]
        .trim_start_matches("net")
        .parse()
        .unwrap_or(0);

    // Set or remove VLAN
    let action = Select::with_theme(&theme)
        .with_prompt("Action")
        .items(&["Set VLAN tag", "Remove VLAN tag"])
        .default(0)
        .interact()?;

    let vlan = if action == 0 {
        let tag: u16 = Input::with_theme(&theme)
            .with_prompt("VLAN tag (1-4094)")
            .interact()?;
        Some(tag)
    } else {
        None
    };

    Ok((iface_num, vlan))
}

/// Interactive failover IP assignment
pub async fn failover_ip_wizard(
    config: &AppConfig,
    client: &ProxmoxClient,
) -> Result<(String, u32)> {
    let theme = ColorfulTheme::default();

    if config.failover_ips.is_empty() {
        return Err(anyhow::anyhow!(
            "No failover IPs configured. Add them to the config file."
        ));
    }

    // List failover IPs
    let ip_choices: Vec<String> = config
        .failover_ips
        .iter()
        .map(|ip| {
            format!(
                "{} {}",
                ip.ip,
                ip.comment.as_deref().unwrap_or("")
            )
        })
        .collect();

    let ip_idx = Select::with_theme(&theme)
        .with_prompt("Select failover IP")
        .items(&ip_choices)
        .default(0)
        .interact()?;

    let selected_ip = &config.failover_ips[ip_idx];

    // Get VMs to assign to
    let vms = client.get_all_vms().await?;
    let vm_choices: Vec<String> = vms
        .iter()
        .filter(|vm| !vm.template)
        .map(|vm| {
            format!(
                "{} - {} ({})",
                vm.vmid,
                vm.name.as_deref().unwrap_or("-"),
                vm.node
            )
        })
        .collect();

    let vm_idx = Select::with_theme(&theme)
        .with_prompt("Assign to VM")
        .items(&vm_choices)
        .default(0)
        .interact()?;

    let target_vm = vms
        .iter()
        .filter(|vm| !vm.template)
        .nth(vm_idx)
        .ok_or_else(|| anyhow::anyhow!("VM not found"))?;

    Ok((selected_ip.ip.clone(), target_vm.vmid))
}

/// Interactive VM creation wizard
pub async fn create_vm_wizard(
    client: &ProxmoxClient,
    config: &AppConfig,
) -> Result<CreateVmOptions> {
    let theme = ColorfulTheme::default();

    // Get nodes
    let nodes = client.get_nodes().await?;
    let node_names: Vec<String> = nodes.iter().map(|n| n.node.clone()).collect();

    let default_node_idx = config
        .server
        .default_node
        .as_ref()
        .and_then(|n| node_names.iter().position(|x| x == n))
        .unwrap_or(0);

    let node_idx = Select::with_theme(&theme)
        .with_prompt("Node")
        .items(&node_names)
        .default(default_node_idx)
        .interact()?;

    let node = node_names[node_idx].clone();

    // VMID
    let next_vmid = client.find_next_vmid(100).await?;
    let vmid: Option<u32> = if Confirm::with_theme(&theme)
        .with_prompt(&format!("Use next available VMID ({})?", next_vmid))
        .default(true)
        .interact()?
    {
        Some(next_vmid)
    } else {
        let custom: u32 = Input::with_theme(&theme)
            .with_prompt("Custom VMID")
            .interact()?;
        Some(custom)
    };

    // Name
    let name: String = Input::with_theme(&theme)
        .with_prompt("VM name")
        .interact()?;

    // Memory
    let memory: u64 = Input::with_theme(&theme)
        .with_prompt("Memory (MB)")
        .default(config.defaults.memory.unwrap_or(2048))
        .interact()?;

    // CPU
    let cores: u32 = Input::with_theme(&theme)
        .with_prompt("CPU cores")
        .default(config.defaults.cores.unwrap_or(2))
        .interact()?;

    let sockets: u32 = Input::with_theme(&theme)
        .with_prompt("CPU sockets")
        .default(1u32)
        .interact()?;

    // Storage
    let storages = client.get_storage(&node).await?;
    let storage_choices: Vec<String> = storages
        .iter()
        .filter(|s| s.supports_images())
        .map(|s| format!("{} ({} free)", s.storage, s.avail_human()))
        .collect();

    let storage_idx = Select::with_theme(&theme)
        .with_prompt("Storage")
        .items(&storage_choices)
        .default(0)
        .interact()?;

    let storage = storages
        .iter()
        .filter(|s| s.supports_images())
        .nth(storage_idx)
        .map(|s| s.storage.clone())
        .unwrap_or_else(|| "local-lvm".to_string());

    // Disk size
    let disk_size: String = Input::with_theme(&theme)
        .with_prompt("Disk size (e.g., 32G)")
        .default("32G".to_string())
        .interact()?;

    // Network
    let bridge: String = Input::with_theme(&theme)
        .with_prompt("Network bridge")
        .default(
            config
                .defaults
                .bridge
                .clone()
                .unwrap_or_else(|| "vmbr0".to_string()),
        )
        .interact()?;

    let vlan_tag = if Confirm::with_theme(&theme)
        .with_prompt("Set VLAN tag?")
        .default(false)
        .interact()?
    {
        let tag: u16 = Input::with_theme(&theme)
            .with_prompt("VLAN tag")
            .interact()?;
        Some(tag)
    } else {
        None
    };

    // Start on boot
    let start_on_boot = Confirm::with_theme(&theme)
        .with_prompt("Start on boot?")
        .default(false)
        .interact()?;

    Ok(CreateVmOptions {
        vmid,
        name,
        node,
        memory,
        cores,
        sockets,
        cpu_type: "host".to_string(),
        os_type: "l26".to_string(),
        storage,
        disk_size,
        network_bridge: bridge,
        vlan_tag,
        start_on_boot,
    })
}
