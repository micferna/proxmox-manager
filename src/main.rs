mod api;
mod cli;
mod config;
mod models;

use anyhow::{Context, Result};
use clap::Parser;
use cli::*;
use config::AppConfig;
use dialoguer::{theme::ColorfulTheme, Confirm, Input, Password};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::WARN.into()),
        )
        .init();

    let cli = Cli::parse();

    // Handle init command separately (doesn't need config)
    if matches!(cli.command, Commands::Init) {
        return run_init().await;
    }

    // Load config
    let config = AppConfig::load().context(
        "Failed to load configuration. Run 'pvm init' to create one.",
    )?;

    // Create client
    let mut client = api::ProxmoxClient::new(&config.server.host, config.server.verify_ssl)?;

    // Authenticate
    authenticate(&mut client, &config).await?;

    // Execute command
    match cli.command {
        Commands::Init => unreachable!(),
        Commands::List { templates, running, node } => {
            run_list(&client, templates, running, node.or(cli.node), &cli.format).await?
        }
        Commands::Show { vmid } => run_show(&client, &config, vmid).await?,
        Commands::Clone {
            source,
            target_id,
            name,
            full,
            storage,
            cloud_init,
            pool,
            wait,
        } => {
            run_clone(
                &client, &config, source, target_id, name, full, storage, cloud_init, pool, wait,
            )
            .await?
        }
        Commands::Start { vmids } => run_start(&client, &config, vmids).await?,
        Commands::Stop { vmids, force } => run_stop(&client, &config, vmids, force).await?,
        Commands::Reboot { vmids } => run_reboot(&client, &config, vmids).await?,
        Commands::Shutdown { vmids } => run_shutdown(&client, &config, vmids).await?,
        Commands::Delete { vmids, purge, yes } => {
            run_delete(&client, &config, vmids, purge, yes).await?
        }
        Commands::Template { vmid } => run_template(&client, &config, vmid).await?,
        Commands::Create { name, interactive } => {
            run_create(&client, &config, name, interactive).await?
        }
        Commands::CloudInit(cmd) => run_cloud_init(&client, &config, cmd).await?,
        Commands::Network(cmd) => run_network(&client, &config, cmd).await?,
        Commands::Vlan(cmd) => run_vlan(&client, &config, cmd).await?,
        Commands::Failover(cmd) => run_failover(&client, &config, cmd).await?,
        Commands::Pool(cmd) => run_pool(&client, &config, cmd).await?,
        Commands::Ip(cmd) => run_ip(&client, &config, cmd).await?,
        Commands::Storage { node } => run_storage(&client, &config, node).await?,
        Commands::Nodes => run_nodes(&client).await?,
    }

    Ok(())
}

async fn authenticate(client: &mut api::ProxmoxClient, config: &AppConfig) -> Result<()> {
    // Try API token first
    if let (Some(token_id), Some(token_secret)) =
        (&config.server.token_id, &config.server.token_secret)
    {
        client.login_with_token(token_id, token_secret);
        return Ok(());
    }

    // Otherwise use password
    let password = Password::with_theme(&ColorfulTheme::default())
        .with_prompt(format!("Password for {}@{}", config.server.username, config.server.realm))
        .interact()?;

    let spinner = spinner("Authenticating...");
    client
        .login(&config.server.username, &password, &config.server.realm)
        .await?;
    spinner.finish_and_clear();

    success("Authenticated successfully");
    Ok(())
}

async fn run_init() -> Result<()> {
    let theme = ColorfulTheme::default();

    println!("\n{}", "Proxmox Manager Configuration".bold());
    println!("{}\n", "═".repeat(40));

    let host: String = Input::with_theme(&theme)
        .with_prompt("Proxmox host (e.g., 192.168.1.100:8006)")
        .interact()?;

    let username: String = Input::with_theme(&theme)
        .with_prompt("Username")
        .default("root".to_string())
        .interact()?;

    let realm: String = Input::with_theme(&theme)
        .with_prompt("Realm")
        .default("pam".to_string())
        .interact()?;

    let use_token = Confirm::with_theme(&theme)
        .with_prompt("Use API token instead of password?")
        .default(false)
        .interact()?;

    let mut config = AppConfig::default_with_host(&host, &username);
    config.server.realm = realm;

    if use_token {
        let token_id: String = Input::with_theme(&theme)
            .with_prompt("API Token ID (user@realm!tokenid)")
            .interact()?;

        let token_secret: String = Password::with_theme(&theme)
            .with_prompt("API Token Secret")
            .interact()?;

        config.server.token_id = Some(token_id);
        config.server.token_secret = Some(token_secret);
    }

    let verify_ssl = Confirm::with_theme(&theme)
        .with_prompt("Verify SSL certificate?")
        .default(false)
        .interact()?;

    config.server.verify_ssl = verify_ssl;

    // Optional defaults
    if Confirm::with_theme(&theme)
        .with_prompt("Configure default values?")
        .default(true)
        .interact()?
    {
        let storage: String = Input::with_theme(&theme)
            .with_prompt("Default storage")
            .default("local-lvm".to_string())
            .interact()?;
        config.defaults.storage = Some(storage);

        let bridge: String = Input::with_theme(&theme)
            .with_prompt("Default network bridge")
            .default("vmbr0".to_string())
            .interact()?;
        config.defaults.bridge = Some(bridge);

        if Confirm::with_theme(&theme)
            .with_prompt("Set default VLAN?")
            .default(false)
            .interact()?
        {
            let vlan: u16 = Input::with_theme(&theme)
                .with_prompt("Default VLAN tag")
                .interact()?;
            config.defaults.vlan = Some(vlan);
        }
    }

    // Save config
    config.save()?;

    let config_path = AppConfig::config_path()?;
    success(&format!("Configuration saved to {:?}", config_path));

    println!("\nYou can now use pvm commands. Try: pvm list");

    Ok(())
}

async fn run_list(
    client: &api::ProxmoxClient,
    templates_only: bool,
    running_only: bool,
    node_filter: Option<String>,
    format: &OutputFormat,
) -> Result<()> {
    let spinner = spinner("Fetching VMs...");

    let mut vms = if let Some(ref node) = node_filter {
        client.get_vms(node).await?
    } else {
        client.get_all_vms().await?
    };

    spinner.finish_and_clear();

    // Apply filters
    if templates_only {
        vms.retain(|vm| vm.template);
    }

    if running_only {
        vms.retain(|vm| vm.status == models::VmStatus::Running);
    }

    // Sort by VMID
    vms.sort_by_key(|vm| vm.vmid);

    match format {
        OutputFormat::Table => display_vm_list(&vms),
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(&vms)?);
        }
        OutputFormat::Quiet => {
            for vm in &vms {
                println!("{}", vm.vmid);
            }
        }
    }

    Ok(())
}

async fn run_show(client: &api::ProxmoxClient, config: &AppConfig, vmid: u32) -> Result<()> {
    let spinner = spinner(&format!("Fetching VM {} details...", vmid));

    // Find VM
    let vms = client.get_all_vms().await?;
    let vm = vms
        .iter()
        .find(|v| v.vmid == vmid)
        .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

    let vm_config = client.get_vm_config(&vm.node, vmid).await?;

    spinner.finish_and_clear();

    display_vm_details(vm, &vm_config);

    Ok(())
}

async fn run_clone(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    source: Option<u32>,
    target_id: Option<u32>,
    name: Option<String>,
    full: bool,
    storage: Option<String>,
    configure_cloud_init: bool,
    network_pool: Option<String>,
    wait: bool,
) -> Result<()> {
    // Use wizard if no source specified
    let options = if source.is_none() {
        clone_wizard(client, config, None).await?
    } else {
        models::CloneOptions {
            source_vmid: source.unwrap(),
            target_vmid: target_id,
            name,
            description: None,
            full_clone: full,
            target_node: None,
            target_storage: storage,
            pool: None,
            format: None,
        }
    };

    // Find source VM
    let vms = client.get_all_vms().await?;
    let source_vm = vms
        .iter()
        .find(|v| v.vmid == options.source_vmid)
        .ok_or_else(|| anyhow::anyhow!("Source VM {} not found", options.source_vmid))?;

    let spinner = spinner(&format!(
        "Cloning VM {} to {}...",
        options.source_vmid,
        options.target_vmid.unwrap_or(0)
    ));

    let upid = client.clone_vm(&source_vm.node, source_vm.vmid, &options).await?;

    if wait {
        client.wait_for_task(&source_vm.node, &upid, 300).await?;
        spinner.finish_and_clear();
        success(&format!(
            "VM {} cloned to {} ({})",
            options.source_vmid,
            options.target_vmid.unwrap_or(0),
            options.name.as_deref().unwrap_or("-")
        ));
    } else {
        spinner.finish_and_clear();
        info(&format!("Clone task started: {}", upid));
    }

    // Get target VMID
    let target_vmid = options.target_vmid.ok_or_else(|| anyhow::anyhow!("No target VMID"))?;

    // Handle network pool IP allocation
    if let Some(pool_name) = network_pool {
        let pool = config
            .find_pool(&pool_name)
            .ok_or_else(|| anyhow::anyhow!("Network pool '{}' not found", pool_name))?;

        // Acquire lock to prevent race conditions
        let _lock = models::IpAllocationLock::acquire()
            .context("Failed to acquire IP allocation lock")?;

        // Scan Proxmox for actually used IPs (not just tracked)
        // Filter to only IPv4 addresses since pools only support IPv4 ranges
        let vm_ips = client.scan_vm_ips().await.unwrap_or_default();
        let detected_ips: std::collections::HashSet<std::net::Ipv4Addr> = vm_ips
            .iter()
            .flat_map(|v| v.ips.iter().filter_map(|e| match e.ip {
                std::net::IpAddr::V4(ipv4) => Some(ipv4),
                std::net::IpAddr::V6(_) => None,
            }))
            .collect();

        // Load tracked allocations
        let mut allocations = models::IpAllocations::load()?;

        // Cleanup orphaned allocations first
        let existing_vmids: std::collections::HashSet<u32> = client
            .get_all_vms()
            .await?
            .iter()
            .map(|v| v.vmid)
            .collect();
        let orphaned = allocations.cleanup_orphaned(&existing_vmids)?;
        if !orphaned.is_empty() {
            info(&format!("Cleaned up {} orphaned IP allocations", orphaned.len()));
        }

        // Combine tracked and detected IPs
        let mut all_used_ips: std::collections::HashSet<std::net::Ipv4Addr> = allocations
            .allocated_ipv4_for_pool(&pool_name)
            .into_iter()
            .collect();
        all_used_ips.extend(detected_ips.iter().filter(|ip| pool.is_in_range(**ip)));

        let all_used_vec: Vec<std::net::Ipv4Addr> = all_used_ips.into_iter().collect();

        let next_ip = pool
            .next_available_ip(&all_used_vec)
            .ok_or_else(|| anyhow::anyhow!("No available IPs in pool '{}'", pool_name))?;

        // Double-check the IP isn't already used by any VM
        if detected_ips.contains(&next_ip) {
            anyhow::bail!(
                "IP {} is already in use on Proxmox (detected on another VM)",
                next_ip
            );
        }

        // Allocate the IP
        allocations.allocate_v4(next_ip, target_vmid, &pool_name, options.name.clone())?;

        // Configure cloud-init with the allocated IP
        let prefix = pool.prefix_len()?;
        let mut ci_config = models::CloudInitConfig::new();
        ci_config.user = config.defaults.ci_user.clone();
        ci_config.nameservers = if pool.dns.is_empty() {
            config.defaults.dns_servers.clone().unwrap_or_default()
        } else {
            pool.dns.clone()
        };
        if let Some(ref domain) = pool.search_domain.clone().or(config.defaults.search_domain.clone()) {
            ci_config.searchdomains = vec![domain.clone()];
        }

        // Set IP config for interface 0
        let ip_config = models::IpConfiguration {
            ipv4: Some(format!("{}/{}", next_ip, prefix)),
            gateway4: Some(pool.gateway.to_string()),
            ipv6: None,
            gateway6: None,
        };
        ci_config.set_ip_config("0", ip_config);

        // Wait a bit for the clone to be ready
        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;

        client
            .configure_cloud_init(&source_vm.node, target_vmid, &ci_config)
            .await?;

        // Set the VLAN tag on the network interface
        let net_config = format!(
            "virtio={},bridge={},tag={}",
            models::generate_random_mac(),
            pool.bridge,
            pool.vlan
        );
        let mut params = std::collections::HashMap::new();
        params.insert("net0".to_string(), net_config);
        client
            .update_vm_config(&source_vm.node, target_vmid, params)
            .await?;

        success(&format!(
            "Allocated IP {} from pool '{}' (VLAN {})",
            next_ip, pool_name, pool.vlan
        ));
    } else if configure_cloud_init {
        // Configure cloud-init if requested (without pool)
        let ci_config = cloud_init_wizard(client, config, target_vmid, &source_vm.node).await?;
        client
            .configure_cloud_init(&source_vm.node, target_vmid, &ci_config)
            .await?;
        success("Cloud-init configured");
    }

    Ok(())
}

async fn run_start(client: &api::ProxmoxClient, config: &AppConfig, vmids: Vec<u32>) -> Result<()> {
    let vms = client.get_all_vms().await?;

    for vmid in vmids {
        let vm = vms
            .iter()
            .find(|v| v.vmid == vmid)
            .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

        let spinner = spinner(&format!("Starting VM {}...", vmid));
        client.start_vm(&vm.node, vmid).await?;
        spinner.finish_and_clear();
        success(&format!("VM {} started", vmid));
    }

    Ok(())
}

async fn run_stop(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    vmids: Vec<u32>,
    force: bool,
) -> Result<()> {
    let vms = client.get_all_vms().await?;

    for vmid in vmids {
        let vm = vms
            .iter()
            .find(|v| v.vmid == vmid)
            .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

        let spinner = spinner(&format!("Stopping VM {}...", vmid));
        if force {
            client.stop_vm(&vm.node, vmid).await?;
        } else {
            client.shutdown_vm(&vm.node, vmid).await?;
        }
        spinner.finish_and_clear();
        success(&format!("VM {} stopped", vmid));
    }

    Ok(())
}

async fn run_reboot(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    vmids: Vec<u32>,
) -> Result<()> {
    let vms = client.get_all_vms().await?;

    for vmid in vmids {
        let vm = vms
            .iter()
            .find(|v| v.vmid == vmid)
            .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

        let spinner = spinner(&format!("Rebooting VM {}...", vmid));
        client.reboot_vm(&vm.node, vmid).await?;
        spinner.finish_and_clear();
        success(&format!("VM {} rebooting", vmid));
    }

    Ok(())
}

async fn run_shutdown(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    vmids: Vec<u32>,
) -> Result<()> {
    let vms = client.get_all_vms().await?;

    for vmid in vmids {
        let vm = vms
            .iter()
            .find(|v| v.vmid == vmid)
            .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

        let spinner = spinner(&format!("Shutting down VM {}...", vmid));
        client.shutdown_vm(&vm.node, vmid).await?;
        spinner.finish_and_clear();
        success(&format!("VM {} shutdown initiated", vmid));
    }

    Ok(())
}

async fn run_delete(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    vmids: Vec<u32>,
    purge: bool,
    skip_confirm: bool,
) -> Result<()> {
    let vms = client.get_all_vms().await?;

    for vmid in vmids {
        let vm = vms
            .iter()
            .find(|v| v.vmid == vmid)
            .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

        if !skip_confirm {
            let confirm = Confirm::with_theme(&ColorfulTheme::default())
                .with_prompt(format!(
                    "Delete VM {} ({})? This cannot be undone!",
                    vmid,
                    vm.name.as_deref().unwrap_or("-")
                ))
                .default(false)
                .interact()?;

            if !confirm {
                warn(&format!("Skipping VM {}", vmid));
                continue;
            }
        }

        let spinner = spinner(&format!("Deleting VM {}...", vmid));
        client.delete_vm(&vm.node, vmid, purge).await?;
        spinner.finish_and_clear();
        success(&format!("VM {} deleted", vmid));
    }

    Ok(())
}

async fn run_template(client: &api::ProxmoxClient, config: &AppConfig, vmid: u32) -> Result<()> {
    let vms = client.get_all_vms().await?;
    let vm = vms
        .iter()
        .find(|v| v.vmid == vmid)
        .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

    if vm.template {
        warn(&format!("VM {} is already a template", vmid));
        return Ok(());
    }

    let confirm = Confirm::with_theme(&ColorfulTheme::default())
        .with_prompt(format!(
            "Convert VM {} ({}) to template? This cannot be undone!",
            vmid,
            vm.name.as_deref().unwrap_or("-")
        ))
        .default(false)
        .interact()?;

    if !confirm {
        return Ok(());
    }

    let spinner = spinner(&format!("Converting VM {} to template...", vmid));
    client.convert_to_template(&vm.node, vmid).await?;
    spinner.finish_and_clear();
    success(&format!("VM {} converted to template", vmid));

    Ok(())
}

async fn run_create(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    name: Option<String>,
    interactive: bool,
) -> Result<()> {
    let options = if interactive || name.is_none() {
        create_vm_wizard(client, config).await?
    } else {
        let node = config
            .server
            .default_node
            .clone()
            .unwrap_or_else(|| "pve".to_string());

        models::CreateVmOptions {
            vmid: None,
            name: name.unwrap(),
            node,
            ..Default::default()
        }
    };

    let spinner = spinner(&format!("Creating VM {}...", options.name));
    let upid = client.create_vm(&options.node, &options).await?;
    spinner.finish_and_clear();

    success(&format!(
        "VM {} ({}) creation started",
        options.vmid.unwrap_or(0),
        options.name
    ));

    Ok(())
}

async fn run_cloud_init(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    cmd: CloudInitCommands,
) -> Result<()> {
    match cmd {
        CloudInitCommands::Set {
            vmid,
            user,
            ssh_key,
            dns,
            ip,
            gateway,
            ip6,
            gateway6,
            dhcp,
            interactive,
        } => {
            let vms = client.get_all_vms().await?;
            let vm = vms
                .iter()
                .find(|v| v.vmid == vmid)
                .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

            let ci_config = if interactive {
                cloud_init_wizard(client, config, vmid, &vm.node).await?
            } else {
                let mut ci = models::CloudInitConfig::new();

                if let Some(u) = user {
                    ci.user = Some(u);
                }

                if let Some(key_path) = ssh_key {
                    let key = std::fs::read_to_string(&key_path)
                        .with_context(|| format!("Failed to read SSH key from {}", key_path))?;
                    ci.add_ssh_key(key.trim());
                }

                if let Some(dns_servers) = dns {
                    ci.nameservers = dns_servers.split(',').map(|s| s.trim().to_string()).collect();
                }

                let mut ip_config = models::IpConfiguration::default();

                if dhcp {
                    ip_config.ipv4 = Some("dhcp".to_string());
                } else if let Some(ipv4) = ip {
                    ip_config.ipv4 = Some(ipv4);
                    ip_config.gateway4 = gateway;
                }

                if let Some(ipv6) = ip6 {
                    ip_config.ipv6 = Some(ipv6);
                    ip_config.gateway6 = gateway6;
                }

                if ip_config.ipv4.is_some() || ip_config.ipv6.is_some() {
                    ci.set_ip_config("0", ip_config);
                }

                ci
            };

            let spinner = spinner(&format!("Configuring cloud-init for VM {}...", vmid));
            client.configure_cloud_init(&vm.node, vmid, &ci_config).await?;
            spinner.finish_and_clear();
            success(&format!("Cloud-init configured for VM {}", vmid));
        }

        CloudInitCommands::Show { vmid } => {
            let vms = client.get_all_vms().await?;
            let vm = vms
                .iter()
                .find(|v| v.vmid == vmid)
                .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

            let vm_config = client.get_vm_config(&vm.node, vmid).await?;

            if !vm_config.has_cloud_init() {
                warn(&format!("VM {} has no cloud-init configuration", vmid));
                return Ok(());
            }

            println!("\nCloud-Init Configuration for VM {}:\n", vmid);

            if let Some(ref user) = vm_config.ciuser {
                println!("  User: {}", user);
            }

            if vm_config.sshkeys.is_some() {
                println!("  SSH Keys: Configured");
            }

            if let Some(ref ns) = vm_config.nameserver {
                println!("  DNS: {}", ns);
            }

            if let Some(ref sd) = vm_config.searchdomain {
                println!("  Search Domain: {}", sd);
            }

            for (name, config) in vm_config.get_ip_configs() {
                println!("  {}: {}", name, config);
            }
        }

        CloudInitCommands::Regenerate { vmid } => {
            let vms = client.get_all_vms().await?;
            let vm = vms
                .iter()
                .find(|v| v.vmid == vmid)
                .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

            let spinner = spinner(&format!("Regenerating cloud-init for VM {}...", vmid));
            client.regenerate_cloud_init(&vm.node, vmid).await?;
            spinner.finish_and_clear();
            success(&format!("Cloud-init regenerated for VM {}", vmid));
        }
    }

    Ok(())
}

async fn run_network(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    cmd: NetworkCommands,
) -> Result<()> {
    match cmd {
        NetworkCommands::List { vmid } => {
            let vms = client.get_all_vms().await?;
            let vm = vms
                .iter()
                .find(|v| v.vmid == vmid)
                .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

            let vm_config = client.get_vm_config(&vm.node, vmid).await?;
            let networks = vm_config.get_network_interfaces();

            if networks.is_empty() {
                warn(&format!("VM {} has no network interfaces", vmid));
                return Ok(());
            }

            println!("\nNetwork interfaces for VM {}:\n", vmid);

            for (name, config_str) in &networks {
                if let Some(iface) = models::NetworkInterface::parse(name, config_str) {
                    println!("  {}:", name);
                    println!("    Model: {}", iface.model);
                    println!("    Bridge: {}", iface.bridge);
                    if let Some(ref mac) = iface.mac_address {
                        println!("    MAC: {}", mac);
                    }
                    if let Some(vlan) = iface.vlan_tag {
                        println!("    VLAN: {}", vlan);
                    }
                    println!("    Firewall: {}", if iface.firewall { "Yes" } else { "No" });
                    println!();
                } else {
                    println!("  {}: {}", name, config_str);
                }
            }
        }

        NetworkCommands::Add {
            vmid,
            interface,
            bridge,
            vlan,
            interactive,
        } => {
            let vms = client.get_all_vms().await?;
            let vm = vms
                .iter()
                .find(|v| v.vmid == vmid)
                .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

            let iface = if interactive {
                network_wizard(client, config, vmid, &vm.node).await?
            } else {
                models::NetworkInterface {
                    name: String::new(),
                    model: models::NetworkModel::VirtIO,
                    bridge: bridge.unwrap_or_else(|| {
                        config.defaults.bridge.clone().unwrap_or_else(|| "vmbr0".to_string())
                    }),
                    mac_address: Some(models::generate_random_mac()),
                    vlan_tag: vlan.or(config.defaults.vlan),
                    firewall: true,
                    rate_limit: None,
                    queues: None,
                }
            };

            let iface_num = interface.unwrap_or(0);

            let spinner = spinner(&format!("Adding network interface net{} to VM {}...", iface_num, vmid));
            client.add_vm_network(&vm.node, vmid, iface_num, &iface).await?;
            spinner.finish_and_clear();
            success(&format!("Network interface net{} added to VM {}", iface_num, vmid));
        }

        NetworkCommands::Remove { vmid, interface } => {
            let vms = client.get_all_vms().await?;
            let vm = vms
                .iter()
                .find(|v| v.vmid == vmid)
                .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

            let confirm = Confirm::with_theme(&ColorfulTheme::default())
                .with_prompt(format!("Remove network interface net{} from VM {}?", interface, vmid))
                .default(false)
                .interact()?;

            if !confirm {
                return Ok(());
            }

            let spinner = spinner(&format!("Removing net{} from VM {}...", interface, vmid));
            client.remove_vm_network(&vm.node, vmid, interface).await?;
            spinner.finish_and_clear();
            success(&format!("Network interface net{} removed from VM {}", interface, vmid));
        }

        NetworkCommands::Bridges { node } => {
            let node_name = node
                .or_else(|| config.server.default_node.clone())
                .unwrap_or_else(|| "pve".to_string());

            let bridges = client.get_node_network(&node_name).await?;

            println!("\nNetwork bridges on {}:\n", node_name);

            for bridge in bridges.iter().filter(|b| b.iface_type == "bridge") {
                println!("  {}:", bridge.iface);
                if let Some(ref addr) = bridge.address {
                    println!("    Address: {}", addr);
                }
                if let Some(ref ports) = bridge.bridge_ports {
                    println!("    Ports: {}", ports);
                }
                if bridge.bridge_vlan_aware == Some(1) {
                    println!("    VLAN Aware: Yes");
                }
                println!();
            }
        }
    }

    Ok(())
}

async fn run_vlan(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    cmd: VlanCommands,
) -> Result<()> {
    match cmd {
        VlanCommands::Set { vmid, interface, tag } => {
            let vms = client.get_all_vms().await?;
            let vm = vms
                .iter()
                .find(|v| v.vmid == vmid)
                .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

            let spinner = spinner(&format!("Setting VLAN {} on VM {} net{}...", tag, vmid, interface));
            client.set_vm_vlan(&vm.node, vmid, interface, Some(tag)).await?;
            spinner.finish_and_clear();
            success(&format!("VLAN {} set on VM {} interface net{}", tag, vmid, interface));
        }

        VlanCommands::Remove { vmid, interface } => {
            let vms = client.get_all_vms().await?;
            let vm = vms
                .iter()
                .find(|v| v.vmid == vmid)
                .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

            let spinner = spinner(&format!("Removing VLAN from VM {} net{}...", vmid, interface));
            client.set_vm_vlan(&vm.node, vmid, interface, None).await?;
            spinner.finish_and_clear();
            success(&format!("VLAN removed from VM {} interface net{}", vmid, interface));
        }

        VlanCommands::Interactive { vmid } => {
            let vms = client.get_all_vms().await?;
            let vm = vms
                .iter()
                .find(|v| v.vmid == vmid)
                .ok_or_else(|| anyhow::anyhow!("VM {} not found", vmid))?;

            let (iface_num, vlan) = vlan_wizard(client, vmid, &vm.node).await?;

            let spinner = spinner(&format!("Updating VLAN on VM {} net{}...", vmid, iface_num));
            client.set_vm_vlan(&vm.node, vmid, iface_num, vlan).await?;
            spinner.finish_and_clear();

            if let Some(tag) = vlan {
                success(&format!("VLAN {} set on VM {} interface net{}", tag, vmid, iface_num));
            } else {
                success(&format!("VLAN removed from VM {} interface net{}", vmid, iface_num));
            }
        }
    }

    Ok(())
}

async fn run_failover(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    cmd: FailoverCommands,
) -> Result<()> {
    match cmd {
        FailoverCommands::List => {
            if config.failover_ips.is_empty() {
                warn("No failover IPs configured. Add them to the config file.");
                return Ok(());
            }

            println!("\nConfigured Failover IPs:\n");

            for ip in &config.failover_ips {
                println!("  {} {}", ip.ip, ip.comment.as_deref().unwrap_or(""));
                if let Some(ref mac) = ip.mac {
                    println!("    MAC: {}", mac);
                }
            }
        }

        FailoverCommands::Assign {
            ip,
            vmid,
            interactive,
        } => {
            let (selected_ip, target_vmid) = if interactive || ip.is_none() || vmid.is_none() {
                failover_ip_wizard(config, client).await?
            } else {
                (ip.unwrap(), vmid.unwrap())
            };

            // Find VM
            let vms = client.get_all_vms().await?;
            let vm = vms
                .iter()
                .find(|v| v.vmid == target_vmid)
                .ok_or_else(|| anyhow::anyhow!("VM {} not found", target_vmid))?;

            // Find failover IP config
            let fo_ip = config
                .failover_ips
                .iter()
                .find(|f| f.ip == selected_ip)
                .ok_or_else(|| anyhow::anyhow!("Failover IP {} not found in config", selected_ip))?;

            // Add IP to cloud-init config
            let mut ci_config = models::CloudInitConfig::new();

            // Parse IP
            let (ip_addr, prefix) = if selected_ip.contains('/') {
                let parts: Vec<&str> = selected_ip.split('/').collect();
                (parts[0].to_string(), parts.get(1).map(|s| s.to_string()))
            } else {
                (selected_ip.clone(), Some("32".to_string()))
            };

            let ip_config = models::IpConfiguration {
                ipv4: Some(format!("{}/{}", ip_addr, prefix.unwrap_or_else(|| "32".to_string()))),
                gateway4: config.defaults.gateway4.clone(),
                ipv6: None,
                gateway6: None,
            };

            // Use a secondary interface for failover IP
            ci_config.set_ip_config("1", ip_config);

            let spinner = spinner(&format!("Assigning {} to VM {}...", selected_ip, target_vmid));
            client.configure_cloud_init(&vm.node, target_vmid, &ci_config).await?;
            spinner.finish_and_clear();

            success(&format!("Failover IP {} assigned to VM {}", selected_ip, target_vmid));
            info("Note: You may need to regenerate cloud-init and reboot the VM for changes to take effect.");
        }

        FailoverCommands::Status => {
            // This would require tracking assignments somewhere
            // For now, show configured IPs
            warn("Failover IP assignment tracking not yet implemented.");
            warn("Use 'pvm failover list' to see configured IPs.");
        }
    }

    Ok(())
}

async fn run_storage(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    node: Option<String>,
) -> Result<()> {
    let node_name = node
        .or_else(|| config.server.default_node.clone())
        .unwrap_or_else(|| "pve".to_string());

    let spinner = spinner(&format!("Fetching storage for {}...", node_name));
    let storages = client.get_storage(&node_name).await?;
    spinner.finish_and_clear();

    display_storage_list(&storages);

    Ok(())
}

async fn run_nodes(client: &api::ProxmoxClient) -> Result<()> {
    let spinner = spinner("Fetching nodes...");
    let nodes = client.get_nodes().await?;
    spinner.finish_and_clear();

    println!("\nCluster Nodes:\n");

    for node in &nodes {
        let status_color = if node.status == "online" {
            colored::Colorize::green(&node.status[..])
        } else {
            colored::Colorize::red(&node.status[..])
        };

        println!("  {} ({})", node.node.bold(), status_color);

        if let Some(cpu) = node.cpu {
            println!("    CPU: {:.1}% of {} cores", cpu * 100.0, node.maxcpu.unwrap_or(0));
        }

        if let (Some(mem), Some(maxmem)) = (node.mem, node.maxmem) {
            println!(
                "    Memory: {} / {} ({:.1}%)",
                format_memory(mem),
                format_memory(maxmem),
                (mem as f64 / maxmem as f64) * 100.0
            );
        }

        if let Some(uptime) = node.uptime {
            println!("    Uptime: {}", format_uptime(uptime));
        }

        println!();
    }

    Ok(())
}

use colored::Colorize;
use std::net::Ipv4Addr;
use std::str::FromStr;

// ========== POOL COMMANDS ==========

async fn run_pool(client: &api::ProxmoxClient, config: &AppConfig, cmd: PoolCommands) -> Result<()> {
    match cmd {
        PoolCommands::List => {
            if config.network_pools.is_empty() {
                warn("No network pools configured.");
                info("Use 'pvm pool add -I' to add a pool.");
                return Ok(());
            }

            println!("\n{}", "Network Pools:".bold());
            println!("{}", "─".repeat(80));

            for pool in &config.network_pools {
                let allocations = models::IpAllocations::load()?;
                let allocated = allocations.allocated_ipv4_for_pool(&pool.name);
                let available = pool.available_ips(&allocated).len();
                let total = pool.total_ips() - pool.reserved_count();

                println!(
                    "\n  {} {} (VLAN {})",
                    "●".cyan(),
                    pool.name.bold(),
                    pool.vlan.to_string().yellow()
                );
                println!("    CIDR:      {}", pool.cidr);
                println!("    Gateway:   {}", pool.gateway);
                println!("    Bridge:    {}", pool.bridge);
                println!(
                    "    Range:     {} - {}",
                    pool.range_start, pool.range_end
                );
                println!(
                    "    Available: {}/{} IPs",
                    available.to_string().green(),
                    total
                );
            }
            println!();
        }

        PoolCommands::Show { name } => {
            let pool = config
                .find_pool(&name)
                .ok_or_else(|| anyhow::anyhow!("Pool '{}' not found", name))?;

            // Scan Proxmox for detected IPs
            let spinner = spinner("Scanning VMs for IP configurations...");
            let vm_ips = client.scan_vm_ips().await.unwrap_or_default();
            spinner.finish_and_clear();

            // Filter IPv4 IPs in this pool's VLAN and range
            let detected_in_pool: Vec<_> = vm_ips
                .iter()
                .flat_map(|v| {
                    v.ips.iter().filter_map(|e| {
                        // Only consider IPv4 addresses for pool matching
                        if let std::net::IpAddr::V4(ipv4) = e.ip {
                            if pool.is_in_range(ipv4) || e.vlan == Some(pool.vlan) {
                                Some((ipv4, v.vmid, v.vm_name.clone(), e.vlan))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    })
                })
                .collect();

            // Load tracked allocations and cleanup orphaned
            let mut allocations = models::IpAllocations::load()?;
            let existing_vmids: std::collections::HashSet<u32> = vm_ips
                .iter()
                .map(|v| v.vmid)
                .chain(client.get_all_vms().await?.iter().map(|v| v.vmid))
                .collect();
            let orphaned = allocations.cleanup_orphaned(&existing_vmids)?;
            if !orphaned.is_empty() {
                info(&format!("Auto-cleaned {} orphaned allocations", orphaned.len()));
            }

            let pool_allocations = allocations.find_by_pool(&pool.name);

            // Combine all used IPv4 IPs
            let mut all_used: std::collections::HashSet<Ipv4Addr> = pool_allocations
                .iter()
                .filter_map(|a| match a.ip {
                    std::net::IpAddr::V4(ipv4) => Some(ipv4),
                    std::net::IpAddr::V6(_) => None,
                })
                .collect();
            all_used.extend(detected_in_pool.iter().map(|(ip, _, _, _)| *ip));
            let all_used_vec: Vec<_> = all_used.iter().copied().collect();

            println!("\n{} {}", "Pool:".bold(), pool.name.cyan().bold());
            println!("{}", "═".repeat(70));

            println!("\n{}", "Configuration".bold().underline());
            println!("  VLAN:          {}", pool.vlan.to_string().yellow());
            println!("  Bridge:        {}", pool.bridge);
            println!("  CIDR:          {}", pool.cidr);
            println!("  Gateway:       {}", pool.gateway);
            println!("  DNS:           {}", pool.dns.join(", "));
            if let Some(ref domain) = pool.search_domain {
                println!("  Search Domain: {}", domain);
            }

            println!("\n{}", "IP Range".bold().underline());
            println!("  Start:         {}", pool.range_start);
            println!("  End:           {}", pool.range_end);
            println!("  Total IPs:     {}", pool.total_ips());
            println!("  Reserved:      {}", pool.reserved_count());

            if !pool.reserved.is_empty() {
                println!("  Reserved IPs:  {}", pool.reserved.join(", "));
            }

            println!("\n{}", "IP Usage".bold().underline());
            println!("  Tracked:       {}", pool_allocations.len());
            println!("  Detected:      {} (from Proxmox scan)", detected_in_pool.len());
            println!("  Total Used:    {}", all_used.len());
            println!(
                "  Available:     {}",
                pool.available_ips(&all_used_vec).len().to_string().green()
            );

            // Show tracked allocations
            if !pool_allocations.is_empty() {
                println!("\n  {}", "Tracked Allocations:".bold());
                for alloc in pool_allocations {
                    let status = if detected_in_pool.iter().any(|(ip, _, _, _)| *ip == alloc.ip) {
                        "✓".green()
                    } else {
                        "?".yellow() // Tracked but not detected (VM might be off)
                    };
                    println!(
                        "    {} {} → VM {} ({})",
                        status,
                        alloc.ip.to_string().green(),
                        alloc.vmid.to_string().cyan(),
                        alloc.vm_name.as_deref().unwrap_or("-")
                    );
                }
            }

            // Show untracked IPs detected on Proxmox
            let untracked: Vec<_> = detected_in_pool
                .iter()
                .filter(|(ip, _, _, _)| !allocations.is_ip_allocated(std::net::IpAddr::V4(*ip)))
                .collect();

            if !untracked.is_empty() {
                println!("\n  {}", "Untracked IPs (detected on Proxmox):".yellow().bold());
                for (ip, vmid, vm_name, vlan) in untracked {
                    println!(
                        "    {} {} → VM {} ({}) {}",
                        "!".yellow(),
                        ip.to_string().yellow(),
                        vmid.to_string().cyan(),
                        vm_name.as_deref().unwrap_or("-"),
                        vlan.map(|v| format!("VLAN {}", v)).unwrap_or_default().dimmed()
                    );
                }
                info("Use 'pvm ip allocate <vmid> -p <pool>' to track these IPs");
            }

            println!();
        }

        PoolCommands::Add {
            name,
            vlan,
            cidr,
            gateway,
            bridge,
            range_start,
            range_end,
            dns,
            interactive,
        } => {
            if interactive || name.is_none() {
                // Interactive wizard
                let pool = pool_add_wizard(config)?;
                let mut config_mut = config.clone();
                config_mut.add_pool(pool.clone())?;
                success(&format!("Pool '{}' created successfully", pool.name));
            } else {
                // Direct creation
                let pool_name = name.ok_or_else(|| anyhow::anyhow!("Pool name is required"))?;
                let pool_vlan = vlan.ok_or_else(|| anyhow::anyhow!("VLAN is required"))?;
                let pool_cidr = cidr.ok_or_else(|| anyhow::anyhow!("CIDR is required"))?;
                let pool_gateway = gateway.ok_or_else(|| anyhow::anyhow!("Gateway is required"))?;

                let pool = models::NetworkPool {
                    name: pool_name.clone(),
                    vlan: pool_vlan,
                    bridge: bridge.unwrap_or_else(|| "vmbr0".to_string()),
                    cidr: pool_cidr.clone(),
                    gateway: Ipv4Addr::from_str(&pool_gateway)?,
                    dns: dns
                        .map(|d| d.split(',').map(|s| s.trim().to_string()).collect())
                        .unwrap_or_default(),
                    search_domain: None,
                    range_start: Ipv4Addr::from_str(
                        &range_start.ok_or_else(|| anyhow::anyhow!("range_start is required"))?,
                    )?,
                    range_end: Ipv4Addr::from_str(
                        &range_end.ok_or_else(|| anyhow::anyhow!("range_end is required"))?,
                    )?,
                    reserved: Vec::new(),
                    description: None,
                };

                let mut config_mut = config.clone();
                config_mut.add_pool(pool)?;
                success(&format!("Pool '{}' created successfully", pool_name));
            }
        }

        PoolCommands::Remove { name, yes } => {
            if !yes {
                let confirm = Confirm::with_theme(&ColorfulTheme::default())
                    .with_prompt(format!("Remove pool '{}'? This cannot be undone.", name))
                    .default(false)
                    .interact()?;

                if !confirm {
                    info("Cancelled");
                    return Ok(());
                }
            }

            let mut config_mut = config.clone();
            if config_mut.remove_pool(&name)? {
                success(&format!("Pool '{}' removed", name));
            } else {
                warn(&format!("Pool '{}' not found", name));
            }
        }

        PoolCommands::Available { name, limit } => {
            let pool = config
                .find_pool(&name)
                .ok_or_else(|| anyhow::anyhow!("Pool '{}' not found", name))?;

            let allocations = models::IpAllocations::load()?;
            let allocated_ips = allocations.allocated_ipv4_for_pool(&pool.name);
            let available = pool.available_ips(&allocated_ips);

            println!(
                "\nAvailable IPs in pool '{}' ({} total):\n",
                pool.name.cyan(),
                available.len()
            );

            for ip in available.iter().take(limit) {
                println!("  {}", ip);
            }

            if available.len() > limit {
                println!("\n  ... and {} more", available.len() - limit);
            }

            println!();
        }
    }

    Ok(())
}

fn pool_add_wizard(config: &AppConfig) -> Result<models::NetworkPool> {
    let theme = ColorfulTheme::default();

    println!("\n{}", "Add Network Pool".bold().cyan());
    println!("{}", "─".repeat(40));

    let name: String = Input::with_theme(&theme)
        .with_prompt("Pool name")
        .interact_text()?;

    if config.find_pool(&name).is_some() {
        anyhow::bail!("Pool '{}' already exists", name);
    }

    let vlan: u16 = Input::with_theme(&theme)
        .with_prompt("VLAN tag (1-4094)")
        .validate_with(|input: &u16| {
            if *input >= 1 && *input <= 4094 {
                Ok(())
            } else {
                Err("VLAN must be between 1 and 4094")
            }
        })
        .interact_text()?;

    if config.find_pool_by_vlan(vlan).is_some() {
        anyhow::bail!("A pool with VLAN {} already exists", vlan);
    }

    let cidr: String = Input::with_theme(&theme)
        .with_prompt("Network CIDR (e.g., 192.168.100.0/24)")
        .interact_text()?;

    let gateway: String = Input::with_theme(&theme)
        .with_prompt("Gateway IP")
        .interact_text()?;

    let bridge: String = Input::with_theme(&theme)
        .with_prompt("Bridge")
        .default("vmbr0".to_string())
        .interact_text()?;

    let range_start: String = Input::with_theme(&theme)
        .with_prompt("IP range start")
        .interact_text()?;

    let range_end: String = Input::with_theme(&theme)
        .with_prompt("IP range end")
        .interact_text()?;

    let dns_str: String = Input::with_theme(&theme)
        .with_prompt("DNS servers (comma separated)")
        .default("1.1.1.1, 8.8.8.8".to_string())
        .interact_text()?;

    let dns: Vec<String> = dns_str.split(',').map(|s| s.trim().to_string()).collect();

    let search_domain: String = Input::with_theme(&theme)
        .with_prompt("Search domain (optional)")
        .allow_empty(true)
        .interact_text()?;

    Ok(models::NetworkPool {
        name,
        vlan,
        bridge,
        cidr,
        gateway: Ipv4Addr::from_str(&gateway)?,
        dns,
        search_domain: if search_domain.is_empty() {
            None
        } else {
            Some(search_domain)
        },
        range_start: Ipv4Addr::from_str(&range_start)?,
        range_end: Ipv4Addr::from_str(&range_end)?,
        reserved: Vec::new(),
        description: None,
    })
}

// ========== IP COMMANDS ==========

async fn run_ip(
    client: &api::ProxmoxClient,
    config: &AppConfig,
    cmd: IpCommands,
) -> Result<()> {
    match cmd {
        IpCommands::List { pool } => {
            let allocations = models::IpAllocations::load()?;

            let filtered: Vec<_> = if let Some(ref pool_name) = pool {
                allocations.find_by_pool(pool_name)
            } else {
                allocations.allocations.iter().collect()
            };

            if filtered.is_empty() {
                if let Some(pool_name) = pool {
                    warn(&format!("No IP allocations found in pool '{}'", pool_name));
                } else {
                    warn("No IP allocations found");
                }
                return Ok(());
            }

            println!("\n{}", "IP Allocations:".bold());
            println!("{}", "─".repeat(70));
            println!(
                "  {:15} {:8} {:20} {:20}",
                "IP".bold(),
                "VMID".bold(),
                "VM Name".bold(),
                "Pool".bold()
            );
            println!("{}", "─".repeat(70));

            for alloc in filtered {
                println!(
                    "  {:15} {:8} {:20} {:20}",
                    alloc.ip.to_string().green(),
                    alloc.vmid.to_string().cyan(),
                    alloc.vm_name.as_deref().unwrap_or("-"),
                    alloc.pool
                );
            }
            println!();
        }

        IpCommands::Show { vmid } => {
            let allocations = models::IpAllocations::load()?;

            if let Some(alloc) = allocations.find_by_vmid(vmid) {
                println!("\n{}", "IP Allocation:".bold());
                println!("  VM ID:     {}", alloc.vmid.to_string().cyan());
                println!("  VM Name:   {}", alloc.vm_name.as_deref().unwrap_or("-"));
                println!("  IP:        {}", alloc.ip.to_string().green());
                println!("  Pool:      {}", alloc.pool);
                println!("  Allocated: {}", alloc.allocated_at.format("%Y-%m-%d %H:%M:%S UTC"));
                println!();
            } else {
                warn(&format!("No IP allocation found for VM {}", vmid));
            }
        }

        IpCommands::Allocate { vmid, pool, ip } => {
            let pool_config = config
                .find_pool(&pool)
                .ok_or_else(|| anyhow::anyhow!("Pool '{}' not found", pool))?;

            let mut allocations = models::IpAllocations::load()?;

            // Check if VM already has an allocation
            if allocations.find_by_vmid(vmid).is_some() {
                anyhow::bail!("VM {} already has an IP allocation. Release it first.", vmid);
            }

            let allocated_ips = allocations.allocated_ipv4_for_pool(&pool);

            let ip_to_allocate = if let Some(ip_str) = ip {
                let ip_addr = Ipv4Addr::from_str(&ip_str)?;
                if !pool_config.is_in_range(ip_addr) {
                    anyhow::bail!("IP {} is not in pool range", ip_str);
                }
                if pool_config.is_reserved(ip_addr) {
                    anyhow::bail!("IP {} is reserved", ip_str);
                }
                if allocated_ips.contains(&ip_addr) {
                    anyhow::bail!("IP {} is already allocated", ip_str);
                }
                ip_addr
            } else {
                pool_config
                    .next_available_ip(&allocated_ips)
                    .ok_or_else(|| anyhow::anyhow!("No available IPs in pool '{}'", pool))?
            };

            // Get VM name if possible
            let vms = client.get_all_vms().await.ok();
            let vm_name = vms
                .as_ref()
                .and_then(|vms| vms.iter().find(|v| v.vmid == vmid))
                .and_then(|v| v.name.clone());

            allocations.allocate_v4(ip_to_allocate, vmid, &pool, vm_name)?;

            success(&format!(
                "Allocated {} to VM {} from pool '{}'",
                ip_to_allocate, vmid, pool
            ));
            info("Note: Use cloud-init or manual configuration to apply this IP to the VM.");
        }

        IpCommands::Release { vmid, yes } => {
            if !yes {
                let confirm = Confirm::with_theme(&ColorfulTheme::default())
                    .with_prompt(format!("Release IP allocation for VM {}?", vmid))
                    .default(false)
                    .interact()?;

                if !confirm {
                    info("Cancelled");
                    return Ok(());
                }
            }

            let mut allocations = models::IpAllocations::load()?;
            if let Some(released) = allocations.release_by_vmid(vmid)? {
                success(&format!(
                    "Released {} from VM {} (pool: {})",
                    released.ip, vmid, released.pool
                ));
            } else {
                warn(&format!("No IP allocation found for VM {}", vmid));
            }
        }

        IpCommands::Sync { dry_run } => {
            let vms = client.get_all_vms().await?;
            let vm_ids: std::collections::HashSet<u32> = vms.iter().map(|v| v.vmid).collect();

            let mut allocations = models::IpAllocations::load()?;
            let orphaned: Vec<_> = allocations
                .allocations
                .iter()
                .filter(|a| !vm_ids.contains(&a.vmid))
                .cloned()
                .collect();

            if orphaned.is_empty() {
                success("All allocations are valid (no orphaned entries)");
                return Ok(());
            }

            println!("\nOrphaned allocations (VM no longer exists):\n");
            for alloc in &orphaned {
                println!(
                    "  {} → VM {} ({})",
                    alloc.ip,
                    alloc.vmid,
                    alloc.vm_name.as_deref().unwrap_or("-")
                );
            }

            if dry_run {
                info(&format!(
                    "\nDry run: Would release {} orphaned allocations",
                    orphaned.len()
                ));
            } else {
                for alloc in &orphaned {
                    allocations.release_by_vmid(alloc.vmid)?;
                }
                success(&format!("Released {} orphaned allocations", orphaned.len()));
            }
        }
    }

    Ok(())
}
