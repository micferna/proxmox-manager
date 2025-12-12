use crate::api::error::ApiError;
use crate::models::*;
use reqwest::{Client, StatusCode};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

/// Proxmox API client
#[derive(Clone)]
pub struct ProxmoxClient {
    client: Client,
    base_url: String,
    auth: Option<AuthData>,
}

#[derive(Clone, Debug)]
struct AuthData {
    ticket: String,
    csrf_token: String,
    is_api_token: bool,
}

/// API Response wrapper
#[derive(Debug, Deserialize)]
struct ApiResponse<T> {
    data: Option<T>,
    errors: Option<HashMap<String, String>>,
}

/// Authentication response
#[derive(Debug, Deserialize)]
struct AuthResponse {
    ticket: String,
    #[serde(rename = "CSRFPreventionToken")]
    csrf_token: String,
    username: String,
}

/// Task status response
#[derive(Debug, Deserialize)]
pub struct TaskStatus {
    pub status: String,
    #[serde(rename = "exitstatus")]
    pub exit_status: Option<String>,
    pub node: String,
    pub upid: String,
    #[serde(rename = "type")]
    pub task_type: Option<String>,
    pub user: Option<String>,
    pub starttime: Option<u64>,
    pub endtime: Option<u64>,
}

/// Node information
#[derive(Debug, Deserialize)]
pub struct Node {
    pub node: String,
    pub status: String,
    pub cpu: Option<f64>,
    pub maxcpu: Option<u32>,
    pub mem: Option<u64>,
    pub maxmem: Option<u64>,
    pub disk: Option<u64>,
    pub maxdisk: Option<u64>,
    pub uptime: Option<u64>,
}

impl ProxmoxClient {
    /// Create a new Proxmox client
    pub fn new(host: &str, verify_ssl: bool) -> Result<Self, ApiError> {
        let base_url = if host.starts_with("http") {
            host.trim_end_matches('/').to_string()
        } else {
            format!("https://{}", host.trim_end_matches('/'))
        };

        let client = Client::builder()
            .danger_accept_invalid_certs(!verify_ssl)
            .timeout(Duration::from_secs(60))
            .connect_timeout(Duration::from_secs(30))
            .cookie_store(true)
            .build()?;

        Ok(Self {
            client,
            base_url,
            auth: None,
        })
    }

    /// Authenticate with username and password
    pub async fn login(&mut self, username: &str, password: &str, realm: &str) -> Result<(), ApiError> {
        let url = format!("{}/api2/json/access/ticket", self.base_url);

        let params = [
            ("username", format!("{}@{}", username, realm)),
            ("password", password.to_string()),
        ];

        let response = self.client.post(&url).form(&params).send().await?;

        if !response.status().is_success() {
            return Err(ApiError::AuthenticationFailed(format!(
                "Status: {}",
                response.status()
            )));
        }

        let api_response: ApiResponse<AuthResponse> = response.json().await?;

        let auth_data = api_response.data.ok_or_else(|| {
            ApiError::AuthenticationFailed("No authentication data received".to_string())
        })?;

        self.auth = Some(AuthData {
            ticket: auth_data.ticket,
            csrf_token: auth_data.csrf_token,
            is_api_token: false,
        });

        Ok(())
    }

    /// Authenticate with API token
    pub fn login_with_token(&mut self, token_id: &str, token_secret: &str) {
        // API tokens use a different auth mechanism
        self.auth = Some(AuthData {
            ticket: format!("{}={}", token_id, token_secret),
            csrf_token: String::new(),
            is_api_token: true,
        });
    }

    /// Make a GET request
    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        let url = format!("{}/api2/json{}", self.base_url, path);

        let mut request = self.client.get(&url);

        if let Some(ref auth) = self.auth {
            if auth.is_api_token {
                // API token
                request = request.header("Authorization", format!("PVEAPIToken={}", auth.ticket));
            } else {
                // Cookie auth
                request = request.header("Cookie", format!("PVEAuthCookie={}", auth.ticket));
            }
        }

        let response = request.send().await?;
        self.handle_response(response).await
    }

    /// Make a POST request
    async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &HashMap<String, String>,
    ) -> Result<T, ApiError> {
        let url = format!("{}/api2/json{}", self.base_url, path);

        let mut request = self.client.post(&url);

        if let Some(ref auth) = self.auth {
            if auth.is_api_token {
                request = request.header("Authorization", format!("PVEAPIToken={}", auth.ticket));
            } else {
                request = request
                    .header("Cookie", format!("PVEAuthCookie={}", auth.ticket))
                    .header("CSRFPreventionToken", &auth.csrf_token);
            }
        }

        let response = request.form(params).send().await?;
        self.handle_response(response).await
    }

    /// Make a PUT request
    async fn put<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &HashMap<String, String>,
    ) -> Result<T, ApiError> {
        let url = format!("{}/api2/json{}", self.base_url, path);

        let mut request = self.client.put(&url);

        if let Some(ref auth) = self.auth {
            if auth.is_api_token {
                request = request.header("Authorization", format!("PVEAPIToken={}", auth.ticket));
            } else {
                request = request
                    .header("Cookie", format!("PVEAuthCookie={}", auth.ticket))
                    .header("CSRFPreventionToken", &auth.csrf_token);
            }
        }

        let response = request.form(params).send().await?;
        self.handle_response(response).await
    }

    /// Make a DELETE request
    async fn delete<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        let url = format!("{}/api2/json{}", self.base_url, path);

        let mut request = self.client.delete(&url);

        if let Some(ref auth) = self.auth {
            if auth.is_api_token {
                request = request.header("Authorization", format!("PVEAPIToken={}", auth.ticket));
            } else {
                request = request
                    .header("Cookie", format!("PVEAuthCookie={}", auth.ticket))
                    .header("CSRFPreventionToken", &auth.csrf_token);
            }
        }

        let response = request.send().await?;
        self.handle_response(response).await
    }

    /// Handle API response
    async fn handle_response<T: DeserializeOwned>(
        &self,
        response: reqwest::Response,
    ) -> Result<T, ApiError> {
        let status = response.status();

        if status == StatusCode::UNAUTHORIZED {
            return Err(ApiError::AuthenticationFailed("Session expired".to_string()));
        }

        if status == StatusCode::FORBIDDEN {
            return Err(ApiError::PermissionDenied("Access denied".to_string()));
        }

        if status == StatusCode::NOT_FOUND {
            return Err(ApiError::NotFound("Resource not found".to_string()));
        }

        let body = response.text().await?;

        if !status.is_success() {
            // Truncate long error messages
            let msg = if body.len() > 500 {
                format!("{}...", &body[..500])
            } else {
                body
            };
            return Err(ApiError::ApiResponse {
                status: status.as_u16(),
                message: msg,
            });
        }

        let api_response: ApiResponse<T> = serde_json::from_str(&body).map_err(|e| {
            // Truncate long body in error message
            let body_preview = if body.len() > 200 {
                format!("{}...", &body[..200])
            } else {
                body.clone()
            };
            tracing::error!("JSON parse error: {} - Body preview: {}", e, body_preview);
            ApiError::InvalidResponse(format!("Failed to parse response: {}", e))
        })?;

        api_response
            .data
            .ok_or_else(|| ApiError::InvalidResponse("Empty response data".to_string()))
    }

    // ========== NODE OPERATIONS ==========

    /// Get list of nodes
    pub async fn get_nodes(&self) -> Result<Vec<Node>, ApiError> {
        self.get("/nodes").await
    }

    /// Get node status
    pub async fn get_node_status(&self, node: &str) -> Result<Node, ApiError> {
        self.get(&format!("/nodes/{}/status", node)).await
    }

    // ========== VM OPERATIONS ==========

    /// Get all VMs across all nodes
    pub async fn get_all_vms(&self) -> Result<Vec<Vm>, ApiError> {
        let nodes: Vec<Node> = self.get_nodes().await?;
        let mut all_vms = Vec::new();

        for node in nodes {
            if let Ok(vms) = self.get_vms(&node.node).await {
                all_vms.extend(vms);
            }
        }

        Ok(all_vms)
    }

    /// Get VMs on a specific node
    pub async fn get_vms(&self, node: &str) -> Result<Vec<Vm>, ApiError> {
        #[derive(Deserialize)]
        struct VmListItem {
            vmid: u32,
            name: Option<String>,
            status: Option<VmStatus>,
            template: Option<u8>,
            cpus: Option<u32>,
            maxmem: Option<u64>,
            maxdisk: Option<u64>,
            uptime: Option<u64>,
            netin: Option<u64>,
            netout: Option<u64>,
        }

        let items: Vec<VmListItem> = self.get(&format!("/nodes/{}/qemu", node)).await?;

        Ok(items
            .into_iter()
            .map(|item| Vm {
                vmid: item.vmid,
                name: item.name,
                node: node.to_string(),
                status: item.status.unwrap_or_default(),
                template: item.template.map(|t| t == 1).unwrap_or(false),
                cpus: item.cpus,
                maxmem: item.maxmem,
                maxdisk: item.maxdisk,
                uptime: item.uptime,
                netin: item.netin,
                netout: item.netout,
                vm_type: Some("qemu".to_string()),
            })
            .collect())
    }

    /// Get VM configuration
    pub async fn get_vm_config(&self, node: &str, vmid: u32) -> Result<VmConfig, ApiError> {
        self.get(&format!("/nodes/{}/qemu/{}/config", node, vmid))
            .await
    }

    /// Update VM configuration
    pub async fn update_vm_config(
        &self,
        node: &str,
        vmid: u32,
        params: HashMap<String, String>,
    ) -> Result<(), ApiError> {
        let _: Option<String> = self
            .put(&format!("/nodes/{}/qemu/{}/config", node, vmid), &params)
            .await
            .ok();
        Ok(())
    }

    /// Clone a VM
    pub async fn clone_vm(
        &self,
        node: &str,
        source_vmid: u32,
        options: &CloneOptions,
    ) -> Result<String, ApiError> {
        let mut params = HashMap::new();

        let target_vmid = options
            .target_vmid
            .unwrap_or_else(|| self.generate_random_vmid());
        params.insert("newid".to_string(), target_vmid.to_string());

        if let Some(ref name) = options.name {
            params.insert("name".to_string(), name.clone());
        }

        if let Some(ref desc) = options.description {
            params.insert("description".to_string(), desc.clone());
        }

        if options.full_clone {
            params.insert("full".to_string(), "1".to_string());
        }

        if let Some(ref target_node) = options.target_node {
            params.insert("target".to_string(), target_node.clone());
        }

        if let Some(ref storage) = options.target_storage {
            params.insert("storage".to_string(), storage.clone());
        }

        if let Some(ref pool) = options.pool {
            params.insert("pool".to_string(), pool.clone());
        }

        if let Some(ref format) = options.format {
            params.insert("format".to_string(), format.clone());
        }

        self.post(&format!("/nodes/{}/qemu/{}/clone", node, source_vmid), &params)
            .await
    }

    /// Start a VM
    pub async fn start_vm(&self, node: &str, vmid: u32) -> Result<String, ApiError> {
        self.post(
            &format!("/nodes/{}/qemu/{}/status/start", node, vmid),
            &HashMap::new(),
        )
        .await
    }

    /// Stop a VM
    pub async fn stop_vm(&self, node: &str, vmid: u32) -> Result<String, ApiError> {
        self.post(
            &format!("/nodes/{}/qemu/{}/status/stop", node, vmid),
            &HashMap::new(),
        )
        .await
    }

    /// Shutdown a VM (graceful)
    pub async fn shutdown_vm(&self, node: &str, vmid: u32) -> Result<String, ApiError> {
        self.post(
            &format!("/nodes/{}/qemu/{}/status/shutdown", node, vmid),
            &HashMap::new(),
        )
        .await
    }

    /// Reboot a VM
    pub async fn reboot_vm(&self, node: &str, vmid: u32) -> Result<String, ApiError> {
        self.post(
            &format!("/nodes/{}/qemu/{}/status/reboot", node, vmid),
            &HashMap::new(),
        )
        .await
    }

    /// Delete a VM
    pub async fn delete_vm(&self, node: &str, vmid: u32, purge: bool) -> Result<String, ApiError> {
        let path = if purge {
            format!("/nodes/{}/qemu/{}?purge=1&destroy-unreferenced-disks=1", node, vmid)
        } else {
            format!("/nodes/{}/qemu/{}", node, vmid)
        };
        self.delete(&path).await
    }

    /// Convert VM to template
    pub async fn convert_to_template(&self, node: &str, vmid: u32) -> Result<(), ApiError> {
        let _: Option<String> = self
            .post(
                &format!("/nodes/{}/qemu/{}/template", node, vmid),
                &HashMap::new(),
            )
            .await
            .ok();
        Ok(())
    }

    /// Create a new VM
    pub async fn create_vm(
        &self,
        node: &str,
        options: &CreateVmOptions,
    ) -> Result<String, ApiError> {
        let mut params = HashMap::new();

        let vmid = options.vmid.unwrap_or_else(|| self.generate_random_vmid());
        params.insert("vmid".to_string(), vmid.to_string());
        params.insert("name".to_string(), options.name.clone());
        params.insert("memory".to_string(), options.memory.to_string());
        params.insert("cores".to_string(), options.cores.to_string());
        params.insert("sockets".to_string(), options.sockets.to_string());
        params.insert("cpu".to_string(), options.cpu_type.clone());
        params.insert("ostype".to_string(), options.os_type.clone());

        // Network
        let mut net_config = format!("virtio,bridge={}", options.network_bridge);
        if let Some(vlan) = options.vlan_tag {
            net_config.push_str(&format!(",tag={}", vlan));
        }
        params.insert("net0".to_string(), net_config);

        // Disk
        params.insert(
            "scsi0".to_string(),
            format!("{}:{}", options.storage, options.disk_size),
        );
        params.insert("scsihw".to_string(), "virtio-scsi-pci".to_string());

        if options.start_on_boot {
            params.insert("onboot".to_string(), "1".to_string());
        }

        self.post(&format!("/nodes/{}/qemu", node), &params).await
    }

    // ========== CLOUD-INIT OPERATIONS ==========

    /// Configure cloud-init for a VM
    pub async fn configure_cloud_init(
        &self,
        node: &str,
        vmid: u32,
        config: &CloudInitConfig,
    ) -> Result<(), ApiError> {
        let params = config.to_api_params();

        if !params.is_empty() {
            self.update_vm_config(node, vmid, params).await?;
        }

        Ok(())
    }

    /// Regenerate cloud-init drive
    pub async fn regenerate_cloud_init(&self, node: &str, vmid: u32) -> Result<(), ApiError> {
        let _: Option<String> = self
            .post(
                &format!("/nodes/{}/qemu/{}/cloudinit", node, vmid),
                &HashMap::new(),
            )
            .await
            .ok();
        Ok(())
    }

    // ========== NETWORK OPERATIONS ==========

    /// Get network interfaces on a node
    pub async fn get_node_network(&self, node: &str) -> Result<Vec<NetworkBridge>, ApiError> {
        self.get(&format!("/nodes/{}/network", node)).await
    }

    /// Add network interface to VM
    pub async fn add_vm_network(
        &self,
        node: &str,
        vmid: u32,
        iface_num: u32,
        config: &NetworkInterface,
    ) -> Result<(), ApiError> {
        let mut params = HashMap::new();
        params.insert(format!("net{}", iface_num), config.to_proxmox_string());

        self.update_vm_config(node, vmid, params).await
    }

    /// Remove network interface from VM
    pub async fn remove_vm_network(
        &self,
        node: &str,
        vmid: u32,
        iface_num: u32,
    ) -> Result<(), ApiError> {
        let mut params = HashMap::new();
        params.insert("delete".to_string(), format!("net{}", iface_num));

        self.update_vm_config(node, vmid, params).await
    }

    /// Update VLAN tag for VM interface
    pub async fn set_vm_vlan(
        &self,
        node: &str,
        vmid: u32,
        iface_num: u32,
        vlan_tag: Option<u16>,
    ) -> Result<(), ApiError> {
        let config = self.get_vm_config(node, vmid).await?;

        let iface_key = format!("net{}", iface_num);
        let current_config: Option<String> = match iface_num {
            0 => config.net0.clone(),
            1 => config.net1.clone(),
            2 => config.net2.clone(),
            3 => config.net3.clone(),
            _ => config.extra.get(&iface_key).and_then(|v| v.as_str()).map(|s| s.to_string()),
        };

        if let Some(ref current) = current_config {
            if let Some(mut iface) = NetworkInterface::parse(&iface_key, current) {
                iface.vlan_tag = vlan_tag;

                let mut params = HashMap::new();
                params.insert(iface_key, iface.to_proxmox_string());

                self.update_vm_config(node, vmid, params).await?;
            }
        }

        Ok(())
    }

    // ========== STORAGE OPERATIONS ==========

    /// Get storage list
    pub async fn get_storage(&self, node: &str) -> Result<Vec<Storage>, ApiError> {
        self.get(&format!("/nodes/{}/storage", node)).await
    }

    /// Get storage content
    pub async fn get_storage_content(
        &self,
        node: &str,
        storage: &str,
    ) -> Result<Vec<StorageContent>, ApiError> {
        self.get(&format!("/nodes/{}/storage/{}/content", node, storage))
            .await
    }

    // ========== TASK OPERATIONS ==========

    /// Get task status
    pub async fn get_task_status(&self, node: &str, upid: &str) -> Result<TaskStatus, ApiError> {
        self.get(&format!("/nodes/{}/tasks/{}/status", node, upid))
            .await
    }

    /// Wait for task to complete
    pub async fn wait_for_task(
        &self,
        node: &str,
        upid: &str,
        timeout_secs: u64,
    ) -> Result<TaskStatus, ApiError> {
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(timeout_secs);

        loop {
            let status = self.get_task_status(node, upid).await?;

            if status.status == "stopped" {
                if let Some(ref exit) = status.exit_status {
                    if exit != "OK" {
                        return Err(ApiError::TaskFailed(format!(
                            "Task failed with: {}",
                            exit
                        )));
                    }
                }
                return Ok(status);
            }

            if start.elapsed() > timeout {
                return Err(ApiError::TaskTimeout(format!(
                    "Task {} did not complete within {} seconds",
                    upid, timeout_secs
                )));
            }

            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }

    // ========== UTILITY FUNCTIONS ==========

    /// Generate a random VMID between 100 and 999999
    fn generate_random_vmid(&self) -> u32 {
        use rand::Rng;
        rand::rng().random_range(100..999999)
    }

    /// Find next available VMID
    pub async fn find_next_vmid(&self, start: u32) -> Result<u32, ApiError> {
        let all_vms = self.get_all_vms().await?;
        let used_ids: std::collections::HashSet<u32> = all_vms.iter().map(|vm| vm.vmid).collect();

        let mut vmid = start;
        while used_ids.contains(&vmid) {
            vmid += 1;
        }

        Ok(vmid)
    }

    /// Check if authenticated
    pub fn is_authenticated(&self) -> bool {
        self.auth.is_some()
    }

    /// Get base URL
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Scan all VMs for IP configurations
    /// Returns detected IPs from cloud-init configs and network interfaces
    /// Supports both IPv4 and IPv6 addresses
    pub async fn scan_vm_ips(&self) -> Result<Vec<VmIpInfo>, ApiError> {
        let vms = self.get_all_vms().await?;
        let mut results = Vec::new();

        for vm in &vms {
            if vm.template {
                continue; // Skip templates
            }

            match self.get_vm_config(&vm.node, vm.vmid).await {
                Ok(config) => {
                    let mut vm_info = VmIpInfo {
                        vmid: vm.vmid,
                        vm_name: vm.name.clone(),
                        node: vm.node.clone(),
                        ips: Vec::new(),
                    };

                    // Extract IPs from cloud-init ipconfig (supports both IPv4 and IPv6)
                    for (iface_name, ip_config_str) in config.get_ip_configs() {
                        // Find corresponding network interface for VLAN
                        let iface_num = iface_name.trim_start_matches("ipconfig");
                        let net_key = format!("net{}", iface_num);
                        let vlan = config.get_network_interfaces()
                            .iter()
                            .find(|(k, _)| k == &net_key)
                            .and_then(|(_, v)| crate::models::parse_vlan_from_net_config(v));

                        // Parse all IPs (IPv4 and IPv6) from the config
                        let ips = crate::models::parse_all_ips_from_ipconfig(&ip_config_str);
                        for ip in ips {
                            vm_info.ips.push(VmIpEntry {
                                ip,
                                interface: iface_name.clone(),
                                vlan,
                                source: "cloud-init".to_string(),
                            });
                        }
                    }

                    if !vm_info.ips.is_empty() {
                        results.push(vm_info);
                    }
                }
                Err(_) => {
                    // Skip VMs we can't read config for
                    continue;
                }
            }
        }

        Ok(results)
    }
}

/// Information about IPs detected on a VM
#[derive(Debug, Clone)]
pub struct VmIpInfo {
    pub vmid: u32,
    pub vm_name: Option<String>,
    pub node: String,
    pub ips: Vec<VmIpEntry>,
}

/// A single IP entry detected on a VM (supports both IPv4 and IPv6)
#[derive(Debug, Clone)]
pub struct VmIpEntry {
    pub ip: std::net::IpAddr,
    pub interface: String,
    pub vlan: Option<u16>,
    pub source: String,
}
