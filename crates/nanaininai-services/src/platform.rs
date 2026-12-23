//! Platform factory and the non-Windows fallback implementation.
//!
//! The CLI entry point selects the native Windows platform on Windows and the
//! read-only fallback elsewhere, so the application compiles and its
//! platform-independent logic stays testable on any host.

use std::sync::Arc;

use nanaininai_core::abstractions::*;
use nanaininai_core::error::{CoreError, CoreResult};
use nanaininai_core::logging::LogSink;
use nanaininai_core::models::*;
use nanaininai_core::network::StrictInput;

use crate::agent_context::PlatformBundle;

/// Platform bundle factory.
pub struct Platform;

impl Platform {
    /// Returns the platform-independent fallback bundle.
    ///
    /// The `lanagent` binary selects the native Windows bundle on Windows
    /// (`nanaininai_windows::WindowsPlatform::bundle`) and this fallback on
    /// other hosts, which keeps the core, services, CLI and TUI testable
    /// anywhere.
    pub fn bundle(log: Arc<dyn LogSink>) -> PlatformBundle {
        let _ = log;
        StubPlatform::bundle()
    }

    /// True when the native Windows platform implementation is compiled in.
    pub fn is_native_windows() -> bool {
        cfg!(windows)
    }
}

// ------------------------------------------------------------- stub pieces

#[derive(Default)]
struct Stub;

fn unsupported<T>(what: &str) -> CoreResult<T> {
    Err(CoreError::NotSupported(format!(
        "{what} is only available on Windows."
    )))
}

impl SystemInfoProvider for Stub {
    fn system_info(&self) -> CoreResult<SystemInfo> {
        let name = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "unknown".to_string());
        let user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "unknown".to_string());
        Ok(SystemInfo {
            computer_name: name,
            windows_version: String::new(),
            edition: String::new(),
            build: String::new(),
            current_user: user,
            workgroup: String::new(),
            is_domain_joined: false,
            is_elevated: false,
            os_platform: std::env::consts::OS.to_string(),
            adapters: Vec::new(),
        })
    }

    fn workgroup_info(&self) -> CoreResult<WorkgroupInfo> {
        Ok(WorkgroupInfo {
            detail: "Workgroup information is only available on Windows.".into(),
            ..Default::default()
        })
    }

    fn active_network_category(&self) -> Option<String> {
        None
    }
}

impl NetworkConfigService for Stub {
    fn adapters(&self) -> CoreResult<Vec<AdapterInfo>> {
        Ok(Vec::new())
    }
    fn ip_config(&self, _adapter_name: &str) -> CoreResult<Option<IpConfig>> {
        Ok(None)
    }
    fn capture_rollback(&self, _adapter_name: &str) -> CoreResult<Option<RollbackSnapshot>> {
        Ok(None)
    }
    fn build_apply_plan(&self, adapter_name: &str, target: &IpConfig) -> CoreResult<OperationPlan> {
        Ok(build_apply_plan_common(adapter_name, target))
    }
    fn apply_ip_config(
        &self,
        _adapter_name: &str,
        _target: &IpConfig,
        _ctx: &OperationContext,
    ) -> OperationResult {
        OperationResult::fail(
            "This operation requires Windows.",
            Some("Nanaininai configures Windows adapters through native Windows APIs.".into()),
            None,
        )
    }
    fn rename_computer(&self, _new_name: &str, _ctx: &OperationContext) -> OperationResult {
        OperationResult::fail("This operation requires Windows.", None, None)
    }
    fn set_network_category(&self, _category: &str, _ctx: &OperationContext) -> OperationResult {
        OperationResult::fail("This operation requires Windows.", None, None)
    }
    fn is_elevated(&self) -> bool {
        false
    }
}

/// Shared plan builder for applying an IPv4 configuration to an adapter.
pub fn build_apply_plan_common(adapter_name: &str, target: &IpConfig) -> OperationPlan {
    let mut plan = OperationPlan::new(format!("Configure IPv4 on '{adapter_name}'"));
    if target.mode == IpConfigMode::Dhcp {
        plan.add_change(
            "Address",
            format!("Switch '{adapter_name}' to DHCP (automatic addressing)"),
        );
        plan.add_change(
            "DNS",
            format!("Switch '{adapter_name}' DNS servers to DHCP-assigned"),
        );
    } else {
        plan.add_change(
            "Address",
            format!(
                "Set '{adapter_name}' IPv4 to {}/{}",
                target.address.as_deref().unwrap_or(""),
                target.prefix_length
            ),
        );
        if let Some(gw) = target.gateway.as_deref().filter(|s| !s.is_empty()) {
            plan.add_change("Gateway", format!("Set default gateway to {gw}"));
        }
        if let Some(dns) = target.preferred_dns.as_deref().filter(|s| !s.is_empty()) {
            plan.add_change("DNS", format!("Set preferred DNS to {dns}"));
        }
        if let Some(dns) = target.alternate_dns.as_deref().filter(|s| !s.is_empty()) {
            plan.add_change("DNS", format!("Set alternate DNS to {dns}"));
        }
    }
    plan
}

impl DiscoveryService for Stub {
    fn scan(
        &self,
        _network_cidr: &str,
        _timeout_ms: u64,
        _progress: Option<DeviceProgress<'_>>,
    ) -> CoreResult<Vec<LanDevice>> {
        unsupported("Network discovery")
    }
    fn ping(&self, _host: &str, _count: u32, _timeout_ms: u64) -> PingResult {
        PingResult::default()
    }
    fn is_smb_port_open(&self, _host: &str, _timeout_ms: u64) -> bool {
        false
    }
}

impl FirewallService for Stub {
    fn status(&self) -> FirewallStatus {
        FirewallStatus {
            domain_enabled: true,
            private_enabled: true,
            public_enabled: true,
            rules: Vec::new(),
            detail: "Firewall information is only available on Windows.".into(),
        }
    }
    fn required_rules(&self) -> Vec<(String, Option<FirewallRuleInfo>)> {
        Vec::new()
    }
    fn enable_rule(&self, _rule_name: &str, _ctx: &OperationContext) -> OperationResult {
        OperationResult::fail("This operation requires Windows.", None, None)
    }
    fn set_all_profiles(&self, _enabled: bool, _ctx: &OperationContext) -> OperationResult {
        OperationResult::fail("This operation requires Windows.", None, None)
    }
}

impl SmbService for Stub {
    fn status(&self) -> SmbStatus {
        SmbStatus {
            detail: "SMB information is only available on Windows.".into(),
            ..Default::default()
        }
    }
    fn enable_file_sharing(&self, _ctx: &OperationContext) -> OperationResult {
        OperationResult::fail("This operation requires Windows.", None, None)
    }
}

impl ShareService for Stub {
    fn list_shares(&self) -> CoreResult<Vec<ShareInfo>> {
        Ok(Vec::new())
    }
    fn get_share(&self, _name: &str) -> CoreResult<Option<ShareInfo>> {
        Ok(None)
    }
    fn create_share(
        &self,
        _request: &CreateShareRequest,
        _ctx: &OperationContext,
    ) -> OperationResult {
        OperationResult::fail("This operation requires Windows.", None, None)
    }
    fn remove_share(&self, _share_name: &str, _ctx: &OperationContext) -> OperationResult {
        OperationResult::fail("This operation requires Windows.", None, None)
    }
    fn test_share(&self, target: &str, _test_write: bool) -> ShareTestResult {
        ShareTestResult {
            target: target.to_string(),
            steps: vec![ShareTestStep {
                name: "Path validation".into(),
                passed: false,
                detail: "SMB share tests are only available on Windows.".into(),
            }],
            success: false,
            reason: "This operation requires Windows.".into(),
        }
    }
}

impl DriveMappingService for Stub {
    fn list_mapped_drives(&self) -> CoreResult<Vec<DriveMapping>> {
        Ok(Vec::new())
    }
    fn map_drive(
        &self,
        _letter: &str,
        _remote_path: &str,
        _persistent: bool,
        _credentials: Option<&CredentialSet>,
        _ctx: &OperationContext,
    ) -> OperationResult {
        OperationResult::fail("This operation requires Windows.", None, None)
    }
    fn unmap_drive(&self, _letter: &str, _ctx: &OperationContext) -> OperationResult {
        OperationResult::fail("This operation requires Windows.", None, None)
    }
}

impl ElevationService for Stub {
    fn is_admin(&self) -> bool {
        false
    }
    fn restart_as_admin(&self, _arguments: &str) -> RestartOutcome {
        RestartOutcome::Failed
    }
}

/// Read-only fallback platform used when not running on Windows.
pub struct StubPlatform;

impl StubPlatform {
    pub fn bundle() -> PlatformBundle {
        PlatformBundle {
            name: format!("stub ({})", std::env::consts::OS),
            system_info: Arc::new(Stub),
            network_config: Arc::new(Stub),
            discovery: Arc::new(Stub),
            firewall: Arc::new(Stub),
            smb: Arc::new(Stub),
            shares: Arc::new(Stub),
            drives: Arc::new(Stub),
            elevation: Arc::new(Stub),
        }
    }
}

/// Shared helper used by mock and platform implementations to validate the
/// common preconditions for a changing operation. Returns `Some(result)` when
/// the operation must stop (dry-run, not elevated, not confirmed).
pub fn guard_change(
    ctx: &OperationContext,
    elevated: bool,
    what: &str,
    dry_run_details: Option<String>,
) -> Option<OperationResult> {
    if ctx.dry_run {
        return Some(OperationResult::dry_run_ok(
            dry_run_details.unwrap_or_else(|| "DRY RUN - no changes were made.".to_string()),
        ));
    }
    if !elevated {
        return Some(OperationResult::fail(
            format!("Administrator privileges are required to {what}."),
            Some("Current mode: LIMITED. Restart the agent as Administrator.".into()),
            None,
        ));
    }
    if !ctx.user_confirmed {
        return Some(OperationResult::fail(
            "Change was not confirmed by the user; nothing was applied.",
            None,
            None,
        ));
    }
    None
}

/// Validates a UNC target for `test_share` and returns (host, share, normalized unc).
pub fn parse_unc_target(target: &str) -> Result<(String, String, String), String> {
    if !StrictInput::is_valid_unc_path(target)
        || target.split('\\').filter(|s| !s.is_empty()).count() < 2
    {
        return Err(format!(
            "'{target}' is not a valid UNC path. Expected \\\\server\\share."
        ));
    }
    let parts: Vec<&str> = target
        .trim_end_matches('\\')
        .split('\\')
        .filter(|s| !s.is_empty())
        .collect();
    let host = parts[0].to_string();
    let share = parts[1].to_string();
    let unc = format!(r"\\{host}\{share}");
    Ok((host, share, unc))
}

/// Location of the persisted last rollback snapshot.
///
/// `%ProgramData%\Nanaininai\last-rollback.json` on Windows.
pub fn rollback_file_path() -> std::path::PathBuf {
    if cfg!(windows) {
        let base = std::env::var_os("ProgramData")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(r"C:\ProgramData"));
        base.join("Nanaininai").join("last-rollback.json")
    } else {
        std::env::temp_dir()
            .join("nanaininai")
            .join("last-rollback.json")
    }
}
