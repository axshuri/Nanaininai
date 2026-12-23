//! IPv4 configuration, rollback snapshots, network profile and computer rename.

use std::sync::Arc;

use nanaininai_core::abstractions::{NetworkConfigService, OperationContext};
use nanaininai_core::error::{CoreError, CoreResult};
use nanaininai_core::logging::LogSink;
use nanaininai_core::models::{
    AdapterInfo, IpConfig, IpConfigMode, OperationPlan, OperationResult, RollbackSnapshot,
};
use nanaininai_core::network::{IpMath, IpValidator, StrictInput, ValidationResult};
use nanaininai_services::platform::{build_apply_plan_common, guard_change, rollback_file_path};
use windows::core::PCWSTR;
use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::NetworkManagement::IpHelper::{
    SetInterfaceDnsSettings, DNS_INTERFACE_SETTINGS, DNS_INTERFACE_SETTINGS_VERSION1,
    DNS_SETTING_NAMESERVER,
};
use windows::Win32::Networking::NetworkListManager::{
    INetworkListManager, NetworkListManager, NLM_NETWORK_CATEGORY,
    NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED, NLM_NETWORK_CATEGORY_PRIVATE,
    NLM_NETWORK_CATEGORY_PUBLIC,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::SystemInformation::{
    ComputerNamePhysicalDnsHostname, SetComputerNameExW,
};

use crate::adapters::{cached_adapters, AdapterCache};
use crate::common::{
    guid_from_adapter_name, humanize_netsh_failure, is_protocol_error, run_netsh, wide, ComGuard,
};
use crate::elevation;

pub struct WinNetwork {
    log: Arc<dyn LogSink>,
    cache: Arc<AdapterCache>,
}

impl WinNetwork {
    pub fn new(log: Arc<dyn LogSink>, cache: Arc<AdapterCache>) -> Self {
        Self { log, cache }
    }

    fn to_human(headline: &str, code: i32, output: &str) -> OperationResult {
        let causes = humanize_netsh_failure(code);
        OperationResult::fail(
            headline,
            Some(format!(
                "{causes}\n\nTechnical details (exit code {code}):\n{}",
                output.trim()
            )),
            Some(code),
        )
    }

    fn apply_dns_native(&self, adapter_id: &str, servers: &str) -> bool {
        let Some(guid) = guid_from_adapter_name(adapter_id) else {
            return false;
        };
        let mut value = wide(servers);
        let settings = DNS_INTERFACE_SETTINGS {
            Version: DNS_INTERFACE_SETTINGS_VERSION1,
            Flags: DNS_SETTING_NAMESERVER as u64,
            Domain: windows::core::PWSTR::null(),
            NameServer: windows::core::PWSTR(value.as_mut_ptr()),
            SearchList: windows::core::PWSTR::null(),
            RegistrationEnabled: 0,
            RegisterAdapterName: 0,
            EnableLLMNR: 0,
            QueryAdapterName: 0,
            ProfileNameServer: windows::core::PWSTR::null(),
        };
        let rc = unsafe { SetInterfaceDnsSettings(guid, &settings) };
        rc == WIN32_ERROR(0)
    }

    fn apply_dns_netsh(&self, adapter_name: &str, preferred: &str, alternate: Option<&str>) {
        let args: Vec<String> = vec![
            "interface".into(),
            "ipv4".into(),
            "set".into(),
            "dnsservers".into(),
            format!("name={adapter_name}"),
            "static".into(),
            format!("addr={preferred}"),
            "primary".into(),
        ];
        match run_netsh(&args, 30_000) {
            Ok(out) if out.exit_code == 0 => {}
            Ok(out) => self.log.warn(
                "network.apply.dns",
                Some(adapter_name),
                Some(&out.combined()),
            ),
            Err(e) => self
                .log
                .warn("network.apply.dns", Some(adapter_name), Some(&e)),
        }
        if let Some(alt) = alternate {
            let args: Vec<String> = vec![
                "interface".into(),
                "ipv4".into(),
                "add".into(),
                "dnsservers".into(),
                format!("name={adapter_name}"),
                format!("addr={alt}"),
                "index=2".into(),
            ];
            match run_netsh(&args, 30_000) {
                Ok(out) if out.exit_code == 0 => {}
                Ok(out) => self.log.warn(
                    "network.apply.dns",
                    Some(adapter_name),
                    Some(&out.combined()),
                ),
                Err(e) => self
                    .log
                    .warn("network.apply.dns", Some(adapter_name), Some(&e)),
            }
        }
    }
}

impl NetworkConfigService for WinNetwork {
    fn adapters(&self) -> CoreResult<Vec<AdapterInfo>> {
        Ok(cached_adapters(&self.cache))
    }

    fn ip_config(&self, adapter_name: &str) -> CoreResult<Option<IpConfig>> {
        let adapters = cached_adapters(&self.cache);
        let Some(a) = adapters
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(adapter_name))
        else {
            return Ok(None);
        };
        // Defensive: a half-empty adapter entry means no usable configuration.
        if a.ipv4.is_none() && a.dns_servers.is_empty() && a.gateway.is_none() {
            return Ok(None);
        }
        Ok(Some(IpConfig {
            mode: if a.dhcp_enabled {
                IpConfigMode::Dhcp
            } else {
                IpConfigMode::Static
            },
            address: a.ipv4.clone(),
            prefix_length: a.prefix_length.unwrap_or(24),
            gateway: a.gateway.clone(),
            preferred_dns: a.dns_servers.first().cloned(),
            alternate_dns: a.dns_servers.get(1).cloned(),
        }))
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
            self.log.error(
                "network.apply",
                Some(adapter_name),
                Some(&validation.errors.join("; ")),
            );
            return OperationResult::fail(
                "Configuration is invalid and was not applied.",
                Some(validation.errors.join("\n")),
                None,
            );
        }

        let plan = build_apply_plan_common(adapter_name, target);
        if ctx.dry_run {
            return OperationResult::dry_run_ok(plan.render(true));
        }
        if let Some(stop) = guard_change(
            ctx,
            elevation::is_admin(),
            "change network configuration",
            None,
        ) {
            return stop;
        }

        // Read live adapter state so the rollback snapshot reflects reality.
        self.cache.invalidate();
        let snapshot = self.capture_rollback(adapter_name).ok().flatten();
        if let Some(s) = &snapshot {
            self.log.info(
                "network.backup",
                Some(adapter_name),
                Some(&format!("saved previous {}", s.previous.summary())),
            );
            let _ = std::fs::create_dir_all(
                rollback_file_path()
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new(".")),
            );
            if let Ok(json) = serde_json::to_string_pretty(s) {
                let _ = std::fs::write(rollback_file_path(), json);
            }
        }

        let adapters = cached_adapters(&self.cache);
        let adapter_id = adapters
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(adapter_name))
            .map(|a| a.id.clone())
            .unwrap_or_default();

        if target.mode == IpConfigMode::Dhcp {
            let args: Vec<String> = vec![
                "interface".into(),
                "ipv4".into(),
                "set".into(),
                "address".into(),
                format!("name={adapter_name}"),
                "source=dhcp".into(),
            ];
            match run_netsh(&args, 30_000) {
                Err(e) => {
                    self.log
                        .error("network.apply", Some(adapter_name), Some(&e));
                    return OperationResult::fail(
                        format!("Could not switch '{adapter_name}' to DHCP."),
                        Some(e),
                        Some(-1),
                    );
                }
                Ok(out) if out.exit_code != 0 => {
                    let combined = out.combined();
                    self.log
                        .error("network.apply", Some(adapter_name), Some(&combined));
                    if is_protocol_error(&combined) {
                        return OperationResult::fail(
                            format!("Could not switch '{adapter_name}' to DHCP: the network protocol stack appears to be incomplete or not configured."),
                            Some(format!("Possible causes:\n- The adapter has no IP protocol stack bound (re-add IPv4 in the adapter properties)\n- A third-party network driver/filter is blocking configuration\n- The system is in a transient network state\n\nTechnical details:\n{combined}")),
                            Some(out.exit_code),
                        );
                    }
                    return Self::to_human(
                        "Could not switch the adapter to DHCP.",
                        out.exit_code,
                        &combined,
                    );
                }
                Ok(_) => {}
            }
            let dns_args: Vec<String> = vec![
                "interface".into(),
                "ipv4".into(),
                "set".into(),
                "dnsservers".into(),
                format!("name={adapter_name}"),
                "source=dhcp".into(),
            ];
            let _ = run_netsh(&dns_args, 30_000);
            self.cache.invalidate();
            self.log.success(
                "network.apply",
                Some(adapter_name),
                Some("switched to DHCP"),
            );
            return OperationResult::ok(
                format!("'{adapter_name}' switched to DHCP. If the PC does not receive an address within ~30 seconds, roll back the last configuration."),
                snapshot.map(|s| s.render()),
            );
        }

        // Static configuration.
        let mask = IpMath::to_string(IpMath::prefix_to_mask(
            target.prefix_length.clamp(0, 32) as u8
        ));
        let mut args: Vec<String> = vec![
            "interface".into(),
            "ipv4".into(),
            "set".into(),
            "address".into(),
            format!("name={adapter_name}"),
            "source=static".into(),
            format!("addr={}", target.address.as_deref().unwrap_or("")),
            format!("mask={mask}"),
        ];
        if let Some(gw) = target.gateway.as_deref().filter(|s| !s.is_empty()) {
            args.push(format!("gateway={gw}"));
            args.push("gwmetric=1".into());
        }
        match run_netsh(&args, 30_000) {
            Err(e) => {
                self.log
                    .error("network.apply", Some(adapter_name), Some(&e));
                return OperationResult::fail(
                    "Could not apply the static IP configuration.",
                    Some(e),
                    Some(-1),
                );
            }
            Ok(out) if out.exit_code != 0 => {
                let combined = out.combined();
                self.log
                    .error("network.apply", Some(adapter_name), Some(&combined));
                if is_protocol_error(&combined) {
                    return OperationResult::fail(
                        format!("Could not apply the static IP configuration to '{adapter_name}': the network protocol stack appears to be incomplete or not configured."),
                        Some(format!("Possible causes:\n- The adapter has no IP protocol stack bound (re-add IPv4 in the adapter properties)\n- A third-party network driver/filter is blocking configuration\n- The system is in a transient network state\n\nTechnical details:\n{combined}")),
                        Some(out.exit_code),
                    );
                }
                return Self::to_human(
                    "Could not apply the static IP configuration.",
                    out.exit_code,
                    &combined,
                );
            }
            Ok(_) => {}
        }

        // DNS servers: native SetInterfaceDnsSettings, netsh fallback.
        let preferred = target.preferred_dns.as_deref().filter(|s| !s.is_empty());
        let alternate = target.alternate_dns.as_deref().filter(|s| !s.is_empty());
        if preferred.is_some() || alternate.is_some() {
            let server_list = [preferred, alternate]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ");
            let native_ok =
                !adapter_id.is_empty() && self.apply_dns_native(&adapter_id, &server_list);
            if !native_ok {
                if let Some(p) = preferred {
                    self.apply_dns_netsh(adapter_name, p, alternate);
                }
            }
        }

        self.cache.invalidate();
        self.log.success(
            "network.apply",
            Some(adapter_name),
            Some(&format!(
                "previous={} new={}",
                snapshot
                    .as_ref()
                    .map(|s| s.previous.summary())
                    .unwrap_or_else(|| "unknown".into()),
                target.summary()
            )),
        );
        let rollback_hint = if snapshot.is_some() {
            "\n\nPrevious configuration was saved; use 'Rollback last network configuration' to undo."
        } else {
            ""
        };
        OperationResult::ok(
            format!(
                "Static IPv4 applied to '{adapter_name}': {}.{rollback_hint}",
                target.summary()
            ),
            snapshot.map(|s| s.render()),
        )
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
        let current = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "unknown".into());
        if ctx.dry_run {
            return OperationResult::dry_run_ok(format!(
                "1. Rename computer '{current}' to '{new_name}'. Restart required afterwards."
            ));
        }
        if let Some(stop) = guard_change(ctx, elevation::is_admin(), "rename the computer", None) {
            return stop;
        }

        let wide_name = wide(new_name);
        let result = unsafe {
            SetComputerNameExW(ComputerNamePhysicalDnsHostname, PCWSTR(wide_name.as_ptr()))
        };
        match result {
            Ok(()) => {
                self.log.success(
                    "computer.rename",
                    Some(&current),
                    Some(&format!("new name {new_name}; restart required")),
                );
                OperationResult::ok(
                    format!("Computer renamed to '{new_name}'. A restart is required for the new name to take effect."),
                    None,
                )
            }
            Err(e) => {
                let code = e.code().0;
                // ERROR_SUCCESS_REBOOT_REQUIRED (3010) means the rename succeeded.
                if code == 3010 {
                    self.log.success(
                        "computer.rename",
                        Some(&current),
                        Some(&format!("new name {new_name}; restart required")),
                    );
                    return OperationResult::ok(
                        format!("Computer renamed to '{new_name}'. A restart is required for the new name to take effect."),
                        None,
                    );
                }
                let (msg, exit) = match code {
                    5 => ("Access denied - run Nanaininai as Administrator.".to_string(), 5),
                    87 | 123 => (
                        "The computer name is invalid or already in use on the domain/workgroup."
                            .to_string(),
                        code,
                    ),
                    269 | 1359 => (
                        "The change was rejected (e.g. domain-joined computer requires a domain account)."
                            .to_string(),
                        code,
                    ),
                    _ => (format!("The system returned code {code}."), code),
                };
                self.log.error(
                    "computer.rename",
                    Some(&current),
                    Some(&format!("{msg} (code {code})")),
                );
                OperationResult::fail("Could not rename the computer.", Some(msg), Some(exit))
            }
        }
    }

    fn set_network_category(&self, category: &str, ctx: &OperationContext) -> OperationResult {
        let allowed = ["Private", "Public", "DomainAuthenticated"];
        let Some(target) = allowed
            .iter()
            .find(|a| a.eq_ignore_ascii_case(category))
            .copied()
        else {
            return OperationResult::fail(
                format!("Network category '{category}' is not valid. Expected Private, Public or DomainAuthenticated."),
                None,
                None,
            );
        };
        if ctx.dry_run {
            return OperationResult::dry_run_ok(format!(
                "1. Change the active network connection profile to {target}."
            ));
        }
        if let Some(stop) = guard_change(
            ctx,
            elevation::is_admin(),
            "change the network profile",
            None,
        ) {
            return stop;
        }

        let value = match target {
            "Private" => NLM_NETWORK_CATEGORY_PRIVATE,
            "Public" => NLM_NETWORK_CATEGORY_PUBLIC,
            _ => NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED,
        };

        let _com = ComGuard::new();
        let outcome: Result<(), String> = (|| unsafe {
            let mgr: INetworkListManager =
                CoCreateInstance(&NetworkListManager, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| e.message())?;
            let connections = mgr.GetNetworkConnections().map_err(|e| e.message())?;
            let mut changed = 0usize;
            loop {
                let mut item: [Option<
                    windows::Win32::Networking::NetworkListManager::INetworkConnection,
                >; 1] = [None];
                let mut fetched: u32 = 0;
                if connections.Next(&mut item, Some(&mut fetched)).is_err() || fetched == 0 {
                    break;
                }
                let Some(conn) = item[0].take() else { break };
                let connected = conn.IsConnected().map(|b| b.as_bool()).unwrap_or(false);
                if !connected {
                    continue;
                }
                let network = conn.GetNetwork().map_err(|e| e.message())?;
                network
                    .SetCategory(value as NLM_NETWORK_CATEGORY)
                    .map_err(|e| e.message())?;
                changed += 1;
            }
            if changed == 0 {
                return Err("No active network connection was found to change.".to_string());
            }
            Ok(())
        })();

        match outcome {
            Ok(()) => {
                self.cache.invalidate();
                self.log.success(
                    "network.profile",
                    Some("active connection"),
                    Some(&format!(
                        "category={target} confirmed={}",
                        ctx.user_confirmed
                    )),
                );
                OperationResult::ok(
                    format!("Network profile changed to {target}. File sharing works best on Private networks."),
                    None,
                )
            }
            Err(e) => {
                self.log
                    .error("network.profile", Some("active connection"), Some(&e));
                OperationResult::fail(
                    "Could not change the network profile.",
                    Some(format!(
                        "Possible causes:\n- Nanaininai is not running as Administrator\n- The network profile is managed by group policy\n\nTechnical details:\n{e}"
                    )),
                    None,
                )
            }
        }
    }

    fn is_elevated(&self) -> bool {
        elevation::is_admin()
    }
}

#[allow(dead_code)]
fn _unsupported_error() -> CoreError {
    CoreError::NotSupported("unused".into())
}
