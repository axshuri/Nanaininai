//! In-memory mock platform for Core and Service tests.
//!
//! This is test infrastructure only; the real Windows implementations live in
//! `nanaininai-windows`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use nanaininai_core::abstractions::*;
use nanaininai_core::error::{CoreError, CoreResult};
use nanaininai_core::logging::LogSink;
use nanaininai_core::models::*;
use nanaininai_core::network::{IpMath, IpValidator, StrictInput, ValidationResult};

use crate::agent_context::PlatformBundle;
use crate::platform::{build_apply_plan_common, guard_change, parse_unc_target};

/// Mutable state backing the mock platform. Tests inspect it to assert that
/// dry-run never changes anything and that changes are recorded.
#[derive(Debug, Clone)]
pub struct MockState {
    pub system_info: SystemInfo,
    pub workgroup: WorkgroupInfo,
    pub category: Option<String>,
    pub ip_configs: HashMap<String, IpConfig>,
    /// Devices that answer ICMP: IP -> latency in ms.
    pub ping_responders: HashMap<String, f64>,
    /// Hosts with TCP port 445 open.
    pub smb_open: HashSet<String>,
    /// Devices returned by a scan (online devices within the scanned subnet).
    pub devices: Vec<LanDevice>,
    pub firewall: FirewallStatus,
    pub required_rules: Vec<(String, Option<FirewallRuleInfo>)>,
    pub smb: SmbStatus,
    pub shares: Vec<ShareInfo>,
    pub drives: Vec<DriveMapping>,
    pub elevated: bool,
    /// Side-effect call log (e.g. "apply_ip_config:192.168.10.12/24").
    pub calls: Vec<String>,
    /// Local paths that "exist" for share creation.
    pub existing_paths: HashSet<String>,
}

impl Default for MockState {
    fn default() -> Self {
        Self {
            system_info: SystemInfo {
                computer_name: "PC-TEST-01".into(),
                windows_version: "Windows 11".into(),
                edition: "Windows 11 Pro".into(),
                build: "10.0.26100".into(),
                current_user: "tester".into(),
                workgroup: "SCHOOL".into(),
                is_domain_joined: false,
                is_elevated: true,
                os_platform: "Windows".into(),
                adapters: Vec::new(),
            },
            workgroup: WorkgroupInfo {
                workgroup: "SCHOOL".into(),
                is_domain_joined: false,
                detail: String::new(),
            },
            category: Some("Private".into()),
            ip_configs: HashMap::new(),
            ping_responders: HashMap::new(),
            smb_open: HashSet::new(),
            devices: Vec::new(),
            firewall: FirewallStatus {
                domain_enabled: true,
                private_enabled: true,
                public_enabled: true,
                rules: Vec::new(),
                detail: String::new(),
            },
            required_rules: vec![
                (
                    "ICMPv4 Echo Request (ping)".into(),
                    Some(FirewallRuleInfo {
                        name: "File and Printer Sharing (Echo Request - ICMPv4-In)".into(),
                        group: "File and Printer Sharing".into(),
                        enabled: true,
                        direction: "In".into(),
                        action: "Allow".into(),
                        profiles: "Any".into(),
                    }),
                ),
                (
                    "File and Printer Sharing (SMB-In)".into(),
                    Some(FirewallRuleInfo {
                        name: "File and Printer Sharing (SMB-In)".into(),
                        group: "File and Printer Sharing".into(),
                        enabled: true,
                        direction: "In".into(),
                        action: "Allow".into(),
                        profiles: "Any".into(),
                    }),
                ),
                (
                    "Network Discovery".into(),
                    Some(FirewallRuleInfo {
                        name: "Network Discovery (LLMNR-UDP-In)".into(),
                        group: "Network Discovery".into(),
                        enabled: true,
                        direction: "In".into(),
                        action: "Allow".into(),
                        profiles: "Any".into(),
                    }),
                ),
            ],
            smb: SmbStatus {
                client_running: true,
                server_running: true,
                file_sharing_enabled: Some(true),
                network_discovery_enabled: Some(true),
                smb1_supported: false,
                detail: String::new(),
            },
            shares: Vec::new(),
            drives: Vec::new(),
            elevated: true,
            calls: Vec::new(),
            existing_paths: HashSet::new(),
        }
    }
}

impl MockState {
    /// Builds a healthy single-PC LAN fixture (192.168.10.10/24, gateway .1).
    pub fn healthy_lan() -> Self {
        let mut s = MockState::default();
        let adapter = AdapterInfo {
            id: "adapter-1".into(),
            name: "Ethernet".into(),
            description: "Test Ethernet".into(),
            status: "UP".into(),
            mac: "AA-BB-CC-DD-EE-01".into(),
            ipv4: Some("192.168.10.10".into()),
            prefix_length: Some(24),
            ipv6: None,
            dhcp_enabled: false,
            gateway: Some("192.168.10.1".into()),
            dns_servers: vec!["192.168.10.1".into(), "8.8.8.8".into()],
            network_category: Some("Private".into()),
            is_primary: true,
        };
        s.system_info.adapters = vec![adapter];
        s.ip_configs.insert(
            "Ethernet".into(),
            IpConfig {
                mode: IpConfigMode::Static,
                address: Some("192.168.10.10".into()),
                prefix_length: 24,
                gateway: Some("192.168.10.1".into()),
                preferred_dns: Some("192.168.10.1".into()),
                alternate_dns: Some("8.8.8.8".into()),
            },
        );
        s.ping_responders.insert("192.168.10.1".into(), 1.0);
        s.ping_responders.insert("192.168.10.20".into(), 2.0);
        s.smb_open.insert("192.168.10.10".into());
        s.smb_open.insert("192.168.10.20".into());
        s.devices = vec![
            LanDevice {
                ip: "192.168.10.10".into(),
                hostname: Some("PC-TEST-01".into()),
                mac: Some("AA-BB-CC-DD-EE-01".into()),
                online: true,
                latency_ms: Some(1.0),
                smb_available: true,
                notes: "SMB".into(),
                tcp_only: false,
            },
            LanDevice {
                ip: "192.168.10.20".into(),
                hostname: Some("PC-TEST-02".into()),
                mac: Some("AA-BB-CC-DD-EE-02".into()),
                online: true,
                latency_ms: Some(2.0),
                smb_available: true,
                notes: "SMB".into(),
                tcp_only: false,
            },
        ];
        s.shares.push(ShareInfo {
            name: "SchoolShare".into(),
            local_path: r"D:\SchoolShare".into(),
            description: "School share".into(),
            share_permissions: vec![PermissionEntry {
                identity: "Authenticated Users".into(),
                rights: "Read".into(),
                ace_type: "Allow".into(),
            }],
            ntfs_permissions: vec![PermissionEntry {
                identity: "BUILTIN\\Users".into(),
                rights: "Read & execute".into(),
                ace_type: "Allow".into(),
            }],
        });
        s.existing_paths.insert(r"D:\SchoolShare".into());
        s.existing_paths.insert(r"D:\NewShare".into());
        s
    }

    fn adapter_mut(&mut self) -> Option<&mut AdapterInfo> {
        self.system_info.adapters.iter_mut().find(|a| a.is_primary)
    }
}

#[derive(Clone)]
struct Mock {
    state: Arc<Mutex<MockState>>,
    log: Option<Arc<dyn LogSink>>,
}

impl Mock {
    fn lock(&self) -> MutexGuard<'_, MockState> {
        self.state.lock().unwrap()
    }
    fn elevated(&self) -> bool {
        self.lock().elevated
    }
    /// Mirrors the structured logging done by the native Windows platform.
    fn log_result(&self, op: &str, target: Option<&str>, result: &OperationResult) {
        if let Some(log) = &self.log {
            if result.dry_run {
                log.info(&format!("{op}.dryRun"), target, Some(&result.message));
            } else if result.success {
                log.success(op, target, Some(&result.message));
            } else {
                log.error(op, target, Some(&result.message));
            }
        }
    }
}

/// Builder-style handle around the mock platform.
pub struct MockPlatform {
    pub state: Arc<Mutex<MockState>>,
}

impl MockPlatform {
    pub fn new(state: MockState) -> Self {
        Self {
            state: Arc::new(Mutex::new(state)),
        }
    }

    pub fn healthy_lan() -> Self {
        Self::new(MockState::healthy_lan())
    }

    pub fn state(&self) -> MutexGuard<'_, MockState> {
        self.state.lock().unwrap()
    }

    pub fn bundle(&self) -> PlatformBundle {
        self.bundle_with_log(None)
    }

    /// Builds the bundle with structured logging enabled (as on Windows).
    pub fn bundle_with_log(&self, log: Option<Arc<dyn LogSink>>) -> PlatformBundle {
        let mock = Mock {
            state: self.state.clone(),
            log,
        };
        PlatformBundle {
            name: "mock".into(),
            system_info: Arc::new(mock.clone()),
            network_config: Arc::new(mock.clone()),
            discovery: Arc::new(mock.clone()),
            firewall: Arc::new(mock.clone()),
            smb: Arc::new(mock.clone()),
            shares: Arc::new(mock.clone()),
            drives: Arc::new(mock.clone()),
            elevation: Arc::new(mock),
        }
    }
}

impl SystemInfoProvider for Mock {
    fn system_info(&self) -> CoreResult<SystemInfo> {
        let mut info = self.lock().system_info.clone();
        info.is_elevated = self.elevated();
        info.adapters = self.lock().system_info.adapters.clone();
        Ok(info)
    }

    fn workgroup_info(&self) -> CoreResult<WorkgroupInfo> {
        Ok(self.lock().workgroup.clone())
    }

    fn active_network_category(&self) -> Option<String> {
        let g = self.lock();
        g.system_info
            .adapters
            .iter()
            .find(|a| a.is_primary && a.status == "UP")
            .and_then(|a| a.network_category.clone())
            .or_else(|| g.category.clone())
    }
}

impl NetworkConfigService for Mock {
    fn adapters(&self) -> CoreResult<Vec<AdapterInfo>> {
        Ok(self.lock().system_info.adapters.clone())
    }

    fn ip_config(&self, adapter_name: &str) -> CoreResult<Option<IpConfig>> {
        Ok(self.lock().ip_configs.get(adapter_name).cloned())
    }

    fn capture_rollback(&self, adapter_name: &str) -> CoreResult<Option<RollbackSnapshot>> {
        Ok(self
            .ip_config(adapter_name)?
            .map(|previous| RollbackSnapshot {
                adapter: adapter_name.to_string(),
                previous,
                ..Default::default()
            }))
    }

    fn build_apply_plan(&self, adapter_name: &str, target: &IpConfig) -> CoreResult<OperationPlan> {
        Ok(build_apply_plan_common(adapter_name, target))
    }

    fn apply_ip_config(
        &self,
        adapter_name: &str,
        target: &IpConfig,
        ctx: &OperationContext,
    ) -> OperationResult {
        if !StrictInput::is_valid_adapter_name(adapter_name) {
            return OperationResult::fail(
                format!("Adapter name '{adapter_name}' contains characters that are not allowed."),
                None,
                None,
            );
        }
        let validation = if target.mode == IpConfigMode::Dhcp {
            ValidationResult::default()
        } else {
            IpValidator::validate_static(target, None)
        };
        if !validation.is_valid() {
            return OperationResult::fail(
                "Configuration is invalid and was not applied.",
                Some(validation.errors.join("\n")),
                None,
            );
        }
        let plan = build_apply_plan_common(adapter_name, target);
        if let Some(stop) = guard_change(
            ctx,
            self.elevated(),
            "change network configuration",
            Some(plan.render(true)),
        ) {
            return stop;
        }
        let mut g = self.lock();
        let snapshot = g.ip_configs.get(adapter_name).cloned();
        g.calls.push(format!(
            "apply_ip_config:{adapter_name}:{}",
            target.summary()
        ));
        g.ip_configs
            .insert(adapter_name.to_string(), target.clone());
        // Reflect the new configuration in adapter info and re-populate DNS.
        if let Some(a) = g.adapter_mut() {
            a.ipv4 = target.address.clone();
            a.prefix_length = Some(target.prefix_length);
            a.gateway = target.gateway.clone();
            a.dhcp_enabled = target.mode == IpConfigMode::Dhcp;
            a.dns_servers = [target.preferred_dns.clone(), target.alternate_dns.clone()]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
                .collect();
        }
        let rollback = snapshot
            .map(|p| RollbackSnapshot {
                adapter: adapter_name.to_string(),
                previous: p,
                ..Default::default()
            })
            .map(|r| r.render())
            .unwrap_or_else(|| "No previous configuration".into());
        let result = OperationResult::ok(
            format!(
                "Static IPv4 applied to '{adapter_name}': {}.",
                target.summary()
            ),
            Some(rollback),
        );
        self.log_result("network.apply", Some(adapter_name), &result);
        result
    }

    fn rename_computer(&self, new_name: &str, ctx: &OperationContext) -> OperationResult {
        if !StrictInput::is_valid_computer_name(new_name) {
            return OperationResult::fail(
                format!("'{new_name}' is not a valid computer name."),
                Some(
                    "Up to 15 characters; letters, digits and hyphens only; no spaces or dots."
                        .into(),
                ),
                None,
            );
        }
        if let Some(stop) = guard_change(
            ctx,
            self.elevated(),
            "rename the computer",
            Some(format!(
                "1. Rename computer '{}' to '{new_name}'. Restart required afterwards.",
                self.lock().system_info.computer_name
            )),
        ) {
            return stop;
        }
        let mut g = self.lock();
        let old = g.system_info.computer_name.clone();
        g.calls.push(format!("rename_computer:{old}->{new_name}"));
        g.system_info.computer_name = new_name.to_string();
        let result = OperationResult::ok(
            format!("Computer renamed to '{new_name}'. A restart is required for the new name to take effect."),
            None,
        );
        self.log_result("computer.rename", Some(new_name), &result);
        result
    }

    fn set_network_category(&self, category: &str, ctx: &OperationContext) -> OperationResult {
        let allowed = ["Private", "Public", "DomainAuthenticated"];
        if !allowed.iter().any(|a| a.eq_ignore_ascii_case(category)) {
            return OperationResult::fail(
                format!("Network category '{category}' is not valid. Expected Private, Public or DomainAuthenticated."),
                None,
                None,
            );
        }
        if let Some(stop) = guard_change(
            ctx,
            self.elevated(),
            "change the network profile",
            Some(format!(
                "1. Change the active network connection profile to {category}."
            )),
        ) {
            return stop;
        }
        let mut g = self.lock();
        g.calls.push(format!("set_network_category:{category}"));
        g.category = Some(category.to_string());
        if let Some(a) = g.adapter_mut() {
            a.network_category = Some(category.to_string());
        }
        OperationResult::ok(
            format!("Network profile changed to {category}. File sharing works best on Private networks."),
            None,
        )
    }

    fn is_elevated(&self) -> bool {
        self.elevated()
    }
}

impl DiscoveryService for Mock {
    fn scan(
        &self,
        network_cidr: &str,
        _timeout_ms: u64,
        progress: Option<DeviceProgress<'_>>,
    ) -> CoreResult<Vec<LanDevice>> {
        // The mock still enforces the same safety boundary as the real service.
        let safe = crate::discovery::sanitize_scan_cidr(network_cidr)?;
        let slash = safe.find('/').unwrap();
        let network =
            IpMath::try_parse_ip(&safe[..slash]).ok_or_else(|| CoreError::invalid("bad cidr"))?;
        let prefix = IpMath::try_parse_prefix(&safe[slash..])
            .ok_or_else(|| CoreError::invalid("bad cidr"))?;
        let g = self.lock();
        let mut out: Vec<LanDevice> = g
            .devices
            .iter()
            .filter(|d| {
                d.ip.parse::<std::net::Ipv4Addr>()
                    .map(|v| IpMath::in_same_subnet(u32::from(v), network, prefix))
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        out.sort_by_key(|d| {
            d.ip.parse::<std::net::Ipv4Addr>()
                .map(u32::from)
                .unwrap_or(0)
        });
        for d in &out {
            if let Some(p) = progress {
                p(d);
            }
        }
        Ok(out)
    }

    fn ping(&self, host: &str, count: u32, _timeout_ms: u64) -> PingResult {
        let count = count.clamp(1, 100);
        let g = self.lock();
        let total = count;
        match g.ping_responders.get(host) {
            Some(ms) => PingResult {
                total,
                success: total,
                min_ms: *ms,
                avg_ms: *ms,
                max_ms: *ms,
            },
            None => PingResult {
                total,
                success: 0,
                min_ms: 0.0,
                avg_ms: 0.0,
                max_ms: 0.0,
            },
        }
    }

    fn is_smb_port_open(&self, host: &str, _timeout_ms: u64) -> bool {
        self.lock().smb_open.contains(host)
    }
}

impl FirewallService for Mock {
    fn status(&self) -> FirewallStatus {
        self.lock().firewall.clone()
    }

    fn required_rules(&self) -> Vec<(String, Option<FirewallRuleInfo>)> {
        self.lock().required_rules.clone()
    }

    fn enable_rule(&self, rule_name: &str, ctx: &OperationContext) -> OperationResult {
        let mut g = self.lock();
        let known = g
            .required_rules
            .iter()
            .filter_map(|(_, r)| r.as_ref())
            .any(|r| r.name.eq_ignore_ascii_case(rule_name));
        if !known {
            return OperationResult::fail(
                format!("Rule '{rule_name}' is not one of the rules Nanaininai manages."),
                Some("Only the required LAN-sharing rules (ICMP Echo, SMB-In, Network Discovery) can be enabled.".into()),
                None,
            );
        }
        let elevated = g.elevated;
        if let Some(stop) = guard_change(
            ctx,
            elevated,
            "change firewall rules",
            Some(format!("1. Enable inbound firewall rule '{rule_name}'.")),
        ) {
            return stop;
        }
        g.calls.push(format!("enable_rule:{rule_name}"));
        for (_, rule) in g.required_rules.iter_mut() {
            if let Some(r) = rule {
                if r.name.eq_ignore_ascii_case(rule_name) {
                    r.enabled = true;
                }
            }
        }
        let result = OperationResult::ok(format!("Rule '{rule_name}' enabled."), None);
        self.log_result("firewall.enableRule", Some(rule_name), &result);
        result
    }

    fn set_all_profiles(&self, enabled: bool, ctx: &OperationContext) -> OperationResult {
        let elevated = self.lock().elevated;
        let state_word = if enabled { "ON" } else { "OFF" };
        if let Some(stop) = guard_change(
            ctx,
            elevated,
            "change the firewall state",
            Some(format!(
                "1. Set all firewall profiles (Domain, Private, Public) state {}.",
                state_word.to_lowercase()
            )),
        ) {
            return stop;
        }
        let mut g = self.lock();
        g.calls.push(format!("set_all_profiles:{state_word}"));
        g.firewall.domain_enabled = enabled;
        g.firewall.private_enabled = enabled;
        g.firewall.public_enabled = enabled;
        let result = if enabled {
            OperationResult::ok(
                "All firewall profiles (Domain, Private, Public) are now ENABLED.",
                None,
            )
        } else {
            OperationResult::ok(
                "All firewall profiles (Domain, Private, Public) are now DISABLED.\n\nWARNING: the Windows Firewall is now completely off. Turn it back on when you are finished.",
                None,
            )
        };
        self.log_result("firewall.setAllProfiles", Some(state_word), &result);
        result
    }
}

impl SmbService for Mock {
    fn status(&self) -> SmbStatus {
        self.lock().smb.clone()
    }

    fn enable_file_sharing(&self, ctx: &OperationContext) -> OperationResult {
        let elevated = self.lock().elevated;
        if let Some(stop) = guard_change(
            ctx,
            elevated,
            "enable file sharing",
            Some("1. Start the 'Server' (LanmanServer) service and set it to automatic\n2. Enable SMB2 protocol (SMB1 stays disabled)\n3. Enable the 'File and Printer Sharing' firewall rules".into()),
        ) {
            return stop;
        }
        let mut g = self.lock();
        g.calls.push("enable_file_sharing".into());
        g.smb.server_running = true;
        g.smb.client_running = true;
        g.smb.smb1_supported = false;
        g.smb.file_sharing_enabled = Some(true);
        let result = OperationResult::ok(
            "File sharing enabled (SMB2 on, SMB1 off). Firewall rules may still need to be enabled in the Firewall section.",
            None,
        );
        self.log_result("smb.enableSharing", Some("LanmanServer"), &result);
        result
    }
}

impl ShareService for Mock {
    fn list_shares(&self) -> CoreResult<Vec<ShareInfo>> {
        Ok(self.lock().shares.clone())
    }

    fn get_share(&self, name: &str) -> CoreResult<Option<ShareInfo>> {
        Ok(self
            .lock()
            .shares
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
            .cloned())
    }

    fn create_share(
        &self,
        request: &CreateShareRequest,
        ctx: &OperationContext,
    ) -> OperationResult {
        if !StrictInput::is_valid_share_name(&request.share_name) {
            return OperationResult::fail(
                format!("Share name '{}' is invalid.", request.share_name),
                Some("Use 1-80 characters: letters, digits, dot, underscore or hyphen.".into()),
                None,
            );
        }
        if !StrictInput::is_valid_local_path(&request.local_path) {
            return OperationResult::fail(
                format!(
                    "Folder path '{}' is not a valid local NTFS path.",
                    request.local_path
                ),
                Some("Example: D:\\SchoolShare".into()),
                None,
            );
        }
        let access = match request.access_level.as_str() {
            "Read" => "Read",
            "Change" => "Change",
            "Full" => "Full",
            _ => "",
        };
        if access.is_empty() {
            return OperationResult::fail(
                format!(
                    "Access level '{}' is not valid. Expected Read, Change or Full.",
                    request.access_level
                ),
                None,
                None,
            );
        }
        let mut identities: Vec<String> = Vec::new();
        for id in &request.allowed_identities {
            if !StrictInput::is_valid_identity(id) {
                return OperationResult::fail(
                    format!("Account '{id}' contains characters that are not allowed."),
                    None,
                    None,
                );
            }
            identities.push(id.clone());
        }
        if identities.is_empty() {
            identities.push("Authenticated Users".into());
        }
        if access == "Full"
            && identities
                .iter()
                .any(|i| i.eq_ignore_ascii_case("Everyone"))
        {
            return OperationResult::fail(
                "Refusing to grant Everyone Full Control.",
                Some("Restrict the access level or the account list first.".into()),
                None,
            );
        }
        if ctx.dry_run {
            return OperationResult::dry_run_ok(format!(
                "1. Create SMB share '{}' pointing to '{}'\n2. Grant {access} share access to {}\n3. Remove the default 'Everyone: Read' grant\nNote: NTFS permissions of the folder are not modified automatically - check them in the Sharing section.",
                request.share_name,
                request.local_path,
                identities.join(", ")
            ));
        }
        let elevated = self.lock().elevated;
        if let Some(stop) = guard_change(ctx, elevated, "create a share", None) {
            return stop;
        }
        let mut g = self.lock();
        if !g.existing_paths.contains(&request.local_path) {
            return OperationResult::fail(
                format!("Folder '{}' does not exist.", request.local_path),
                Some("Create the folder first, then share it.".into()),
                None,
            );
        }
        if g.shares
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case(&request.share_name))
        {
            return OperationResult::fail(
                format!("Could not create share '{}'.", request.share_name),
                Some("Possible causes:\n- A share with this name already exists\n- Nanaininai is not running as Administrator\n- The Server service is not running".into()),
                None,
            );
        }
        g.calls.push(format!("create_share:{}", request.share_name));
        g.shares.push(ShareInfo {
            name: request.share_name.clone(),
            local_path: request.local_path.clone(),
            description: request.description.clone(),
            share_permissions: identities
                .iter()
                .map(|i| PermissionEntry {
                    identity: i.clone(),
                    rights: access.to_string(),
                    ace_type: "Allow".into(),
                })
                .collect(),
            ntfs_permissions: Vec::new(),
        });
        let result = OperationResult::ok(
            "Share created.",
            Some(format!(
                "Local Path:\n{}\n\nShare Name:\n{}\n\nAccess: {access} for {}",
                request.local_path,
                request.share_name,
                identities.join(", ")
            )),
        );
        self.log_result("share.create", Some(&request.share_name), &result);
        result
    }

    fn remove_share(&self, share_name: &str, ctx: &OperationContext) -> OperationResult {
        if !StrictInput::is_valid_share_name(share_name) {
            return OperationResult::fail(
                format!("Share name '{share_name}' is invalid."),
                None,
                None,
            );
        }
        if let Some(stop) = guard_change(
            ctx,
            self.lock().elevated,
            "remove a share",
            Some(format!(
                "1. Remove SMB share '{share_name}' (the folder on disk is NOT deleted)."
            )),
        ) {
            return stop;
        }
        let mut g = self.lock();
        if !g
            .shares
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case(share_name))
        {
            return OperationResult::fail(
                format!("Could not remove share '{share_name}'."),
                None,
                None,
            );
        }
        g.calls.push(format!("remove_share:{share_name}"));
        g.shares
            .retain(|s| !s.name.eq_ignore_ascii_case(share_name));
        let result = OperationResult::ok(
            format!("Share '{share_name}' removed. The folder on disk was not deleted."),
            None,
        );
        self.log_result("share.remove", Some(share_name), &result);
        result
    }

    fn test_share(&self, target: &str, test_write: bool) -> ShareTestResult {
        let mut result = ShareTestResult {
            target: target.to_string(),
            ..Default::default()
        };
        let (host, share, _unc) = match parse_unc_target(target) {
            Ok(v) => v,
            Err(reason) => {
                result.steps.push(ShareTestStep {
                    name: "Path validation".into(),
                    passed: false,
                    detail: reason.clone(),
                });
                result.reason = reason;
                return result;
            }
        };
        let g = self.lock();
        let tcp_ok = g.smb_open.contains(&host);
        result.steps.push(ShareTestStep {
            name: "Host reachable (SMB port 445)".into(),
            passed: tcp_ok,
            detail: if tcp_ok {
                "connected".into()
            } else {
                "no response on port 445".into()
            },
        });
        if !tcp_ok {
            result.reason = format!(
                "The host did not answer on port 445. Possible causes:\n- The computer is offline\n- 'Server' service not running on {host}\n- Firewall rule 'File and Printer Sharing (SMB-In)' disabled on {host}"
            );
            return result;
        }
        let Some(share_info) = g
            .shares
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(&share))
        else {
            result.steps.push(ShareTestStep {
                name: "Share exists".into(),
                passed: false,
                detail: "share not found".into(),
            });
            result.reason = format!(
                "Share '{share}' was not found on {host}.\nPossible causes:\n- Share name misspelled\n- Share removed on {host}"
            );
            return result;
        };
        result.steps.push(ShareTestStep {
            name: "Share exists and is readable".into(),
            passed: true,
            detail: "entries listed".into(),
        });
        if test_write {
            let can_write = share_info.share_permissions.iter().any(|p| {
                p.ace_type.eq_ignore_ascii_case("Allow")
                    && (p.rights.eq_ignore_ascii_case("Change")
                        || p.rights.eq_ignore_ascii_case("Full"))
            });
            if can_write {
                result.steps.push(ShareTestStep {
                    name: "Write access".into(),
                    passed: true,
                    detail: "probe file created and removed".into(),
                });
            } else {
                result.steps.push(ShareTestStep {
                    name: "Write access".into(),
                    passed: false,
                    detail: "denied".into(),
                });
                result.reason = "NTFS or share permissions deny write access.\nThis is expected for a Read-only share; grant Change rights if write is required.".into();
            }
        }
        result.success = result.steps.iter().all(|s| s.passed);
        result
    }
}

impl DriveMappingService for Mock {
    fn list_mapped_drives(&self) -> CoreResult<Vec<DriveMapping>> {
        Ok(self.lock().drives.clone())
    }

    fn map_drive(
        &self,
        letter: &str,
        remote_path: &str,
        persistent: bool,
        _credentials: Option<&CredentialSet>,
        ctx: &OperationContext,
    ) -> OperationResult {
        if !StrictInput::is_valid_drive_letter(letter) {
            return OperationResult::fail(
                format!("'{letter}' is not a valid drive letter. Expected e.g. Z:"),
                None,
                None,
            );
        }
        if !StrictInput::is_valid_unc_path(remote_path) {
            return OperationResult::fail(
                format!("'{remote_path}' is not a valid network path."),
                Some("Expected \\\\server\\share.".into()),
                None,
            );
        }
        let upper = letter.to_uppercase();
        if let Some(stop) = guard_change(
            ctx,
            self.lock().elevated,
            "map a network drive",
            Some(format!(
                "1. Map {upper} to {remote_path}\n2. Persistent: {}",
                if persistent {
                    "YES (reconnect at sign-in)"
                } else {
                    "no"
                }
            )),
        ) {
            return stop;
        }
        let mut g = self.lock();
        if g.drives
            .iter()
            .any(|d| d.letter.eq_ignore_ascii_case(&upper))
        {
            return OperationResult::fail(
                format!("Drive {upper} is already in use."),
                Some("Disconnect it first (Drives section) or choose another letter.".into()),
                None,
            );
        }
        g.calls.push(format!("map_drive:{upper}->{remote_path}"));
        g.drives.push(DriveMapping {
            letter: upper.clone(),
            remote_path: remote_path.to_string(),
            persistent,
            status: "OK".into(),
        });
        OperationResult::ok(
            "Drive mapped.",
            Some(format!(
                "{upper} -> {remote_path}\n\nPersistent:\n{}",
                if persistent { "YES" } else { "no" }
            )),
        )
    }

    fn unmap_drive(&self, letter: &str, ctx: &OperationContext) -> OperationResult {
        if !StrictInput::is_valid_drive_letter(letter) {
            return OperationResult::fail(
                format!("'{letter}' is not a valid drive letter."),
                None,
                None,
            );
        }
        let upper = letter.to_uppercase();
        if let Some(stop) = guard_change(
            ctx,
            self.lock().elevated,
            "disconnect a network drive",
            Some(format!("1. Disconnect drive {upper}.")),
        ) {
            return stop;
        }
        let mut g = self.lock();
        if !g
            .drives
            .iter()
            .any(|d| d.letter.eq_ignore_ascii_case(&upper))
        {
            return OperationResult::fail(
                format!("Could not disconnect {upper}."),
                Some("Drive not found.".into()),
                None,
            );
        }
        g.calls.push(format!("unmap_drive:{upper}"));
        g.drives.retain(|d| !d.letter.eq_ignore_ascii_case(&upper));
        OperationResult::ok(format!("Drive {upper} disconnected."), None)
    }
}

impl ElevationService for Mock {
    fn is_admin(&self) -> bool {
        self.elevated()
    }
    fn restart_as_admin(&self, _arguments: &str) -> RestartOutcome {
        RestartOutcome::Started
    }
}
