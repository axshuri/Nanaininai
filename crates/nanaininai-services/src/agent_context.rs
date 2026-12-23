use std::sync::Arc;

use nanaininai_core::abstractions::{
    DiscoveryService, DriveMappingService, ElevationService, FirewallService, NetworkConfigService,
    ShareService, SmbService, SystemInfoProvider,
};
use nanaininai_core::configuration::ProfileStore;
use nanaininai_core::error::{CoreError, CoreResult};
use nanaininai_core::logging::LogSink;
use nanaininai_core::models::{AdapterInfo, IpConfigMode, LanDevice};
use nanaininai_core::network::{IpMath, StrictInput};

use crate::discovery::{scan_subnet, DeviceProgress};

/// The set of platform implementations injected into the application.
pub struct PlatformBundle {
    pub name: String,
    pub system_info: Arc<dyn SystemInfoProvider>,
    pub network_config: Arc<dyn NetworkConfigService>,
    pub discovery: Arc<dyn DiscoveryService>,
    pub firewall: Arc<dyn FirewallService>,
    pub smb: Arc<dyn SmbService>,
    pub shares: Arc<dyn ShareService>,
    pub drives: Arc<dyn DriveMappingService>,
    pub elevation: Arc<dyn ElevationService>,
}

/// Composition root: owns every service instance used by the CLI and TUI.
pub struct AgentContext {
    pub log: Arc<dyn LogSink>,
    pub profiles: Arc<ProfileStore>,
    pub platform: PlatformBundle,
    pub diagnostics: crate::DiagnosticService,
    pub fixes: crate::FixService,
    pub check_lan: crate::CheckLanService,
    pub prepare: crate::PrepareWorkflow,
}

impl AgentContext {
    /// Builds the context around a platform bundle and a logger.
    pub fn new(platform: PlatformBundle, log: Arc<dyn LogSink>) -> Arc<Self> {
        Self::build(platform, log, Arc::new(ProfileStore::open()))
    }

    /// Builds the context with an explicit profile store (used by tests).
    pub fn with_profiles(
        platform: PlatformBundle,
        log: Arc<dyn LogSink>,
        profiles: Arc<ProfileStore>,
    ) -> Arc<Self> {
        Self::build(platform, log, profiles)
    }

    fn build(
        platform: PlatformBundle,
        log: Arc<dyn LogSink>,
        profiles: Arc<ProfileStore>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|weak| Self {
            log,
            profiles,
            platform,
            diagnostics: crate::DiagnosticService::from_weak(weak.clone()),
            fixes: crate::FixService::from_weak(weak.clone()),
            check_lan: crate::CheckLanService::from_weak(weak.clone()),
            prepare: crate::PrepareWorkflow::from_weak(weak.clone()),
        })
    }

    pub fn is_elevated(&self) -> bool {
        self.platform.elevation.is_admin()
    }

    pub fn adapters(&self) -> CoreResult<Vec<AdapterInfo>> {
        self.platform.system_info.system_info().map(|s| s.adapters)
    }

    pub fn scan_subnet(
        &self,
        network_cidr: &str,
        timeout_ms: u64,
        progress: Option<DeviceProgress<'_>>,
    ) -> CoreResult<Vec<LanDevice>> {
        scan_subnet(
            self.platform.discovery.as_ref(),
            network_cidr,
            timeout_ms,
            progress,
        )
    }

    /// Detects the local subnet from the primary adapter, or errors with guidance.
    pub fn detect_local_cidr(&self) -> CoreResult<String> {
        let adapters = self.platform.network_config.adapters()?;
        let primary = adapters
            .iter()
            .find(|a| a.is_primary)
            .or_else(|| adapters.iter().find(|a| a.ipv4.is_some()))
            .ok_or_else(|| {
                CoreError::operation(
                    "No active adapter with an IPv4 address. Pass an explicit CIDR, e.g. 'lanagent scan 192.168.10.0/24'.",
                )
            })?;
        let ip_text = primary.ipv4.as_deref().unwrap_or("");
        let ip = IpMath::try_parse_ip(ip_text)
            .ok_or_else(|| CoreError::operation("Adapter has no valid IPv4 address."))?;
        let prefix = primary.prefix_length.unwrap_or(24).clamp(0, 32) as u8;
        Ok(format!(
            "{}/{}",
            IpMath::to_string(IpMath::network_of(ip, prefix)),
            prefix
        ))
    }

    /// Resolves an optional CIDR argument to a scan target.
    pub fn resolve_scan_cidr(&self, explicit: Option<&str>) -> CoreResult<String> {
        match explicit {
            Some(cidr) => crate::discovery::sanitize_scan_cidr(cidr),
            None => crate::discovery::sanitize_scan_cidr(&self.detect_local_cidr()?),
        }
    }

    /// Returns the current IPv4 configuration for the primary adapter.
    pub fn primary_ip_config(
        &self,
    ) -> Option<(AdapterInfo, IpConfigMode, nanaininai_core::models::IpConfig)> {
        let adapters = self.platform.network_config.adapters().ok()?;
        let primary = adapters
            .iter()
            .find(|a| a.is_primary)
            .or_else(|| adapters.iter().find(|a| a.ipv4.is_some()))?
            .clone();
        let cfg = self
            .platform
            .network_config
            .ip_config(&primary.name)
            .ok()??;
        Some((primary, cfg.mode, cfg))
    }

    /// Parses `<ip>/<prefix-or-mask>` into an IpConfig shell.
    pub fn parse_static_spec(spec: &str) -> CoreResult<(String, u8)> {
        let slash = spec
            .find('/')
            .ok_or_else(|| CoreError::invalid(format!("'{spec}' is not <ip>/<prefix-or-mask>.")))?;
        let (addr, suffix) = spec.split_at(slash);
        if IpMath::try_parse_ip(addr).is_none() {
            return Err(CoreError::invalid(format!(
                "'{spec}' is not <ip>/<prefix-or-mask>."
            )));
        }
        let prefix = IpMath::try_parse_prefix(suffix)
            .or_else(|| IpMath::try_parse_mask(suffix.strip_prefix('/').unwrap_or(suffix)))
            .ok_or_else(|| {
                CoreError::invalid(format!("'{suffix}' is not a valid prefix or mask."))
            })?;
        Ok((addr.to_string(), prefix))
    }

    /// Validates that an adapter name is safe to pass to system APIs.
    pub fn require_valid_adapter_name(name: &str) -> CoreResult<()> {
        if StrictInput::is_valid_adapter_name(name) {
            Ok(())
        } else {
            Err(CoreError::invalid(format!(
                "Adapter name '{name}' contains characters that are not allowed."
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_static_spec_with_mask_and_prefix() {
        let (addr, prefix) = AgentContext::parse_static_spec("192.168.10.10/24").unwrap();
        assert_eq!(addr, "192.168.10.10");
        assert_eq!(prefix, 24);
        let (addr, prefix) =
            AgentContext::parse_static_spec("192.168.10.10/255.255.255.0").unwrap();
        assert_eq!(addr, "192.168.10.10");
        assert_eq!(prefix, 24);
        assert!(AgentContext::parse_static_spec("banana").is_err());
        assert!(AgentContext::parse_static_spec("192.168.10.10/33").is_err());
    }
}
