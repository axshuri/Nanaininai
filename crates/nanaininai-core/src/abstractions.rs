//! Service interfaces that isolate platform-specific code from Core and Services.

use crate::error::CoreResult;
use crate::models::{
    AdapterInfo, CreateShareRequest, DriveMapping, FirewallRuleInfo, FirewallStatus, IpConfig,
    LanDevice, OperationPlan, OperationResult, PingResult, RollbackSnapshot, ShareInfo,
    ShareTestResult, SmbStatus, SystemInfo, WorkgroupInfo,
};

/// Secure credential set handed over by the UI layer. Never persisted or logged.
#[derive(Clone, Default)]
pub struct CredentialSet {
    pub user_name: String,
    pub password: Vec<u8>,
}

impl CredentialSet {
    pub fn new(user_name: impl Into<String>, password: impl Into<Vec<u8>>) -> Self {
        Self {
            user_name: user_name.into(),
            password: password.into(),
        }
    }

    /// Overwrites and clears the password buffer.
    pub fn wipe(&mut self) {
        for b in self.password.iter_mut() {
            *b = 0;
        }
        self.password.clear();
    }
}

impl Drop for CredentialSet {
    fn drop(&mut self) {
        self.wipe();
    }
}

impl std::fmt::Debug for CredentialSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredentialSet")
            .field("user_name", &self.user_name)
            .field("password", &"<redacted>")
            .finish()
    }
}

/// Execution context for an operation: dry-run flag and explicit confirmation.
#[derive(Debug, Clone, Default)]
pub struct OperationContext {
    /// When true, no change is applied; the plan is produced instead.
    pub dry_run: bool,
    /// Whether the user explicitly confirmed the change.
    pub user_confirmed: bool,
    pub confirmed_by: Option<String>,
}

impl OperationContext {
    pub fn confirmed() -> Self {
        Self {
            dry_run: false,
            user_confirmed: true,
            confirmed_by: None,
        }
    }

    pub fn dry_run() -> Self {
        Self {
            dry_run: true,
            user_confirmed: false,
            confirmed_by: None,
        }
    }
}

/// Progress callback for discovery scans.
pub type DeviceProgress<'a> = &'a (dyn Fn(&LanDevice) + Send + Sync);

pub trait SystemInfoProvider: Send + Sync {
    fn system_info(&self) -> CoreResult<SystemInfo>;
    fn workgroup_info(&self) -> CoreResult<WorkgroupInfo>;
    fn active_network_category(&self) -> Option<String>;
    /// Drops any short-lived cache (called after configuration changes).
    fn invalidate_cache(&self) {}
}

pub trait NetworkConfigService: Send + Sync {
    fn adapters(&self) -> CoreResult<Vec<AdapterInfo>>;
    fn ip_config(&self, adapter_name: &str) -> CoreResult<Option<IpConfig>>;
    fn capture_rollback(&self, adapter_name: &str) -> CoreResult<Option<RollbackSnapshot>>;
    fn build_apply_plan(&self, adapter_name: &str, target: &IpConfig) -> CoreResult<OperationPlan>;
    fn apply_ip_config(
        &self,
        adapter_name: &str,
        target: &IpConfig,
        ctx: &OperationContext,
    ) -> OperationResult;
    fn rename_computer(&self, new_name: &str, ctx: &OperationContext) -> OperationResult;
    fn set_network_category(&self, category: &str, ctx: &OperationContext) -> OperationResult;
    fn is_elevated(&self) -> bool;
}

pub trait DiscoveryService: Send + Sync {
    fn scan(
        &self,
        network_cidr: &str,
        timeout_ms: u64,
        progress: Option<DeviceProgress<'_>>,
    ) -> CoreResult<Vec<LanDevice>>;
    fn ping(&self, host: &str, count: u32, timeout_ms: u64) -> PingResult;
    fn is_smb_port_open(&self, host: &str, timeout_ms: u64) -> bool;
}

pub trait FirewallService: Send + Sync {
    fn status(&self) -> FirewallStatus;
    /// Status of the rules the agent considers required for LAN file sharing + ICMP.
    fn required_rules(&self) -> Vec<(String, Option<FirewallRuleInfo>)>;
    /// Enables one specific required rule. Never disables profiles.
    fn enable_rule(&self, rule_name: &str, ctx: &OperationContext) -> OperationResult;
    /// Master switch: turns all firewall profiles (Domain, Private, Public) on or off.
    /// Requires elevation and explicit user confirmation. Never called by automatic workflows.
    fn set_all_profiles(&self, enabled: bool, ctx: &OperationContext) -> OperationResult;
}

pub trait SmbService: Send + Sync {
    fn status(&self) -> SmbStatus;
    fn enable_file_sharing(&self, ctx: &OperationContext) -> OperationResult;
}

pub trait ShareService: Send + Sync {
    fn list_shares(&self) -> CoreResult<Vec<ShareInfo>>;
    fn get_share(&self, name: &str) -> CoreResult<Option<ShareInfo>>;
    fn create_share(&self, request: &CreateShareRequest, ctx: &OperationContext)
        -> OperationResult;
    fn remove_share(&self, share_name: &str, ctx: &OperationContext) -> OperationResult;
    fn test_share(&self, target: &str, test_write: bool) -> ShareTestResult;
}

pub trait DriveMappingService: Send + Sync {
    fn list_mapped_drives(&self) -> CoreResult<Vec<DriveMapping>>;
    fn map_drive(
        &self,
        letter: &str,
        remote_path: &str,
        persistent: bool,
        credentials: Option<&CredentialSet>,
        ctx: &OperationContext,
    ) -> OperationResult;
    fn unmap_drive(&self, letter: &str, ctx: &OperationContext) -> OperationResult;
}

pub trait ElevationService: Send + Sync {
    fn is_admin(&self) -> bool;
    /// Relaunches the current executable elevated (Windows UAC prompt).
    fn restart_as_admin(&self, arguments: &str) -> RestartOutcome;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartOutcome {
    Started,
    DeclinedByUser,
    Failed,
}
