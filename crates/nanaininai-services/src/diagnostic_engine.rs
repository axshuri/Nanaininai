use std::sync::{Arc, Weak};

use nanaininai_core::diagnostics::{HealthCheck, HealthScorer};
use nanaininai_core::models::{
    DiagnosticResult, DiagnosticStatus, HealthReport, IpConfig, IpConfigMode, SystemInfo,
};
use nanaininai_core::network::{IpMath, IpValidator, ValidationResult};

use crate::AgentContext;

pub type DiagnosticProgress<'a> = &'a (dyn Fn(&DiagnosticResult) + Send + Sync);

/// Runs the diagnostic battery (SCAN -> DIAGNOSE).
///
/// Every test explains what it found, why it matters, and which automated fix
/// (FixId) could address it. Every deduction in the health score is explicit.
pub struct DiagnosticService {
    ctx: Weak<AgentContext>,
}

impl DiagnosticService {
    pub fn from_weak(ctx: Weak<AgentContext>) -> Self {
        Self { ctx }
    }

    fn ctx(&self) -> CoreCtx {
        self.ctx
            .upgrade()
            .expect("AgentContext must outlive its services")
    }

    /// Combined result used by the TUI so diagnostics are fetched once and cached together.
    pub fn run_all_with_health(
        &self,
        progress: Option<DiagnosticProgress<'_>>,
    ) -> (Vec<DiagnosticResult>, HealthReport) {
        let results = self.run_all(progress);
        let health = self.compute_health(&results);
        (results, health)
    }

    pub fn run_all(&self, progress: Option<DiagnosticProgress<'_>>) -> Vec<DiagnosticResult> {
        let ctx = self.ctx();
        let mut results: Vec<DiagnosticResult> = Vec::new();

        let add = |results: &mut Vec<DiagnosticResult>, r: DiagnosticResult| {
            if let Some(p) = progress {
                p(&r);
            }
            results.push(r);
        };

        // ---------------------------------------------------------- 1. Adapter
        let sys: Option<SystemInfo> = match ctx.platform.system_info.system_info() {
            Ok(s) => Some(s),
            Err(ex) => {
                add(
                    &mut results,
                    DiagnosticResult {
                        id: "adapter".into(),
                        title: "Network Adapter".into(),
                        status: DiagnosticStatus::Skipped,
                        message: "Could not read adapter information.".into(),
                        detail: ex.to_string(),
                        recommended_action: None,
                        fix_id: None,
                        requires_admin: false,
                    },
                );
                None
            }
        };

        if let Some(sys) = &sys {
            let adapter = sys.primary_adapter();
            match adapter {
                None => add(
                    &mut results,
                    DiagnosticResult {
                        id: "adapter".into(),
                        title: "Network Adapter".into(),
                        status: DiagnosticStatus::Fail,
                        message:
                            "No active Ethernet or Wi-Fi adapter with an IPv4 address was found."
                                .into(),
                        detail: String::new(),
                        recommended_action: Some(
                            "Connect a network cable or enable a network adapter.".into(),
                        ),
                        fix_id: None,
                        requires_admin: false,
                    },
                ),
                Some(a) if a.status != "UP" => add(
                    &mut results,
                    DiagnosticResult {
                        id: "adapter".into(),
                        title: "Network Adapter".into(),
                        status: DiagnosticStatus::Fail,
                        message: format!("Adapter '{}' reports {}.", a.name, a.status),
                        detail: String::new(),
                        recommended_action: Some("Check the cable, switch port and driver.".into()),
                        fix_id: None,
                        requires_admin: false,
                    },
                ),
                Some(a) => add(
                    &mut results,
                    DiagnosticResult {
                        id: "adapter".into(),
                        title: "Network Adapter".into(),
                        status: DiagnosticStatus::Pass,
                        message: format!("{} is connected.", a.name),
                        detail: format!("MAC {}", a.mac),
                        recommended_action: None,
                        fix_id: None,
                        requires_admin: false,
                    },
                ),
            }
        }

        let Some(sys) = sys else {
            return results;
        };
        let adapter1 = sys.primary_adapter().cloned();

        // ------------------------------------------- 2/3. Link + IPv4 config
        let mut ip_cfg = IpConfig::default();
        if adapter1.is_none() {
            add(
                &mut results,
                DiagnosticResult {
                    id: "link".into(),
                    title: "Link Status".into(),
                    status: DiagnosticStatus::Fail,
                    message: "No link: the adapter has no network connection.".into(),
                    detail: String::new(),
                    recommended_action: None,
                    fix_id: None,
                    requires_admin: false,
                },
            );
            add(
                &mut results,
                DiagnosticResult {
                    id: "ipv4".into(),
                    title: "IPv4 Configuration".into(),
                    status: DiagnosticStatus::Fail,
                    message: "No IPv4 address is configured.".into(),
                    detail: String::new(),
                    recommended_action: None,
                    fix_id: None,
                    requires_admin: true,
                },
            );
        } else if let Some(adapter1) = &adapter1 {
            add(
                &mut results,
                DiagnosticResult {
                    id: "link".into(),
                    title: "Link Status".into(),
                    status: DiagnosticStatus::Pass,
                    message: format!("{} link is {}.", adapter1.name, adapter1.status),
                    detail: String::new(),
                    recommended_action: None,
                    fix_id: None,
                    requires_admin: false,
                },
            );

            ip_cfg = ctx
                .platform
                .network_config
                .ip_config(&adapter1.name)
                .ok()
                .flatten()
                .unwrap_or_default();

            if ip_cfg.address.as_deref().unwrap_or("").is_empty() {
                add(
                    &mut results,
                    DiagnosticResult {
                        id: "ipv4".into(),
                        title: "IPv4 Configuration".into(),
                        status: DiagnosticStatus::Fail,
                        message: "This PC has no IPv4 address (APIPA/self-assigned).".into(),
                        detail:
                            "Without a valid IPv4 address the PC cannot communicate on the LAN."
                                .into(),
                        recommended_action: Some(
                            "Configure DHCP or a static IPv4 address in the Network section."
                                .into(),
                        ),
                        fix_id: None,
                        requires_admin: true,
                    },
                );
            } else {
                let consistency = IpValidator::validate_consistency(&ip_cfg);
                // Other adapters' addresses are treated as known LAN addresses
                // for conflict detection. The primary adapter's own current
                // address is excluded so a static PC never conflicts with itself.
                let primary_ip = sys
                    .adapters
                    .iter()
                    .find(|a| a.is_primary)
                    .and_then(|a| a.ipv4.clone());
                let known: Vec<String> = sys
                    .adapters
                    .iter()
                    .filter(|a| !a.is_primary)
                    .filter_map(|a| a.ipv4.clone())
                    .filter(|ip| Some(ip) != primary_ip.as_ref())
                    .collect();
                let validation = if ip_cfg.mode == IpConfigMode::Static {
                    IpValidator::validate_static(&ip_cfg, Some(&known))
                } else {
                    ValidationResult::default()
                };
                let mut all_errors: Vec<String> = Vec::new();
                for e in consistency.errors.iter().chain(validation.errors.iter()) {
                    if !all_errors.contains(e) {
                        all_errors.push(e.clone());
                    }
                }
                if let Some(first) = all_errors.first() {
                    add(
                        &mut results,
                        DiagnosticResult {
                            id: "ipv4".into(),
                            title: "IPv4 Configuration".into(),
                            status: DiagnosticStatus::Fail,
                            message: first.clone(),
                            detail: all_errors.join("\n"),
                            recommended_action: Some(
                                "Fix the configuration in the Network section.".into(),
                            ),
                            fix_id: None,
                            requires_admin: true,
                        },
                    );
                } else if ip_cfg.mode == IpConfigMode::Static {
                    add(
                        &mut results,
                        DiagnosticResult {
                            id: "ipv4".into(),
                            title: "IPv4 Configuration".into(),
                            status: DiagnosticStatus::Pass,
                            message: format!(
                                "Static {}/{}",
                                ip_cfg.address.as_deref().unwrap_or(""),
                                ip_cfg.prefix_length
                            ),
                            detail: validation.warnings.join("; "),
                            recommended_action: None,
                            fix_id: None,
                            requires_admin: false,
                        },
                    );
                } else {
                    add(
                        &mut results,
                        DiagnosticResult {
                            id: "ipv4".into(),
                            title: "IPv4 Configuration".into(),
                            status: DiagnosticStatus::Pass,
                            message: format!(
                                "DHCP: {}/{}",
                                ip_cfg.address.as_deref().unwrap_or(""),
                                ip_cfg.prefix_length
                            ),
                            detail: String::new(),
                            recommended_action: None,
                            fix_id: None,
                            requires_admin: false,
                        },
                    );
                }
            }

            // ------------------------------------------------------ 4. Subnet
            let parsed_ip = ip_cfg.address.as_deref().and_then(IpMath::try_parse_ip);
            if let Some(ip) = parsed_ip {
                if (0..=32).contains(&ip_cfg.prefix_length) {
                    let prefix = ip_cfg.prefix_length as u8;
                    let net = IpMath::to_string(IpMath::network_of(ip, prefix));
                    let is_private = IpMath::is_private_range(ip);
                    add(
                        &mut results,
                        DiagnosticResult {
                            id: "subnet".into(),
                            title: "Subnet Configuration".into(),
                            status: if is_private {
                                DiagnosticStatus::Pass
                            } else {
                                DiagnosticStatus::Warn
                            },
                            message: format!("{net}/{prefix}"),
                            detail: if is_private {
                                "Private LAN address range.".into()
                            } else {
                                "The address is not in a private range (10/8, 172.16/12, 192.168/16) which is unusual for a workgroup LAN.".into()
                            },
                            recommended_action: if is_private {
                                None
                            } else {
                                Some("Use a private address range such as 192.168.10.0/24 for a school LAN.".into())
                            },
                            fix_id: None,
                            requires_admin: false,
                        },
                    );
                } else {
                    add(
                        &mut results,
                        DiagnosticResult {
                            id: "subnet".into(),
                            title: "Subnet Configuration".into(),
                            status: DiagnosticStatus::Skipped,
                            message: "No usable IPv4/prefix to derive the subnet.".into(),
                            detail: String::new(),
                            recommended_action: None,
                            fix_id: None,
                            requires_admin: false,
                        },
                    );
                }
            } else {
                add(
                    &mut results,
                    DiagnosticResult {
                        id: "subnet".into(),
                        title: "Subnet Configuration".into(),
                        status: DiagnosticStatus::Skipped,
                        message: "No usable IPv4/prefix to derive the subnet.".into(),
                        detail: String::new(),
                        recommended_action: None,
                        fix_id: None,
                        requires_admin: false,
                    },
                );
            }
        }

        // ---------------------------------------------- 5/7. Gateway + ping
        let has_gateway = ip_cfg
            .gateway
            .as_deref()
            .map(|s| !s.is_empty())
            .unwrap_or(false);
        let has_address = ip_cfg
            .address
            .as_deref()
            .map(|s| !s.is_empty())
            .unwrap_or(false);
        if has_gateway && has_address {
            let gw = ip_cfg.gateway.clone().unwrap_or_default();
            let gw_ping = ctx.platform.discovery.ping(&gw, 2, 1000);
            if gw_ping.any_success() {
                add(
                    &mut results,
                    DiagnosticResult {
                        id: "gateway".into(),
                        title: "Gateway".into(),
                        status: DiagnosticStatus::Pass,
                        message: format!("Gateway {gw} responds ({:.0} ms).", gw_ping.min_ms),
                        detail: format!(
                            "Gateway ping: {}/{} replies",
                            gw_ping.success, gw_ping.total
                        ),
                        recommended_action: None,
                        fix_id: None,
                        requires_admin: false,
                    },
                );
            } else {
                add(
                    &mut results,
                    DiagnosticResult {
                        id: "gateway".into(),
                        title: "Gateway".into(),
                        status: DiagnosticStatus::Warn,
                        message: format!("Gateway {gw} does not answer ping."),
                        detail: "The gateway may simply block ICMP while still routing traffic."
                            .into(),
                        recommended_action: Some(
                            "If internet/other subnets fail, check that the gateway address is correct and the router is online.".into(),
                        ),
                        fix_id: None,
                        requires_admin: false,
                    },
                );
            }
        } else if has_address {
            add(
                &mut results,
                DiagnosticResult {
                    id: "gateway".into(),
                    title: "Gateway".into(),
                    status: DiagnosticStatus::Warn,
                    message: "No default gateway is configured.".into(),
                    detail: "Other subnets and the internet will be unreachable.".into(),
                    recommended_action: Some(
                        "Set the gateway in the Network section (usually x.x.x.1).".into(),
                    ),
                    fix_id: None,
                    requires_admin: true,
                },
            );
        }

        // --------------------------------------------------------- 6. DNS
        match ip_cfg.preferred_dns.as_deref().filter(|s| !s.is_empty()) {
            Some(dns) => {
                let message = match ip_cfg.alternate_dns.as_deref().filter(|s| !s.is_empty()) {
                    Some(alt) => format!("DNS servers: {dns}, {alt}"),
                    None => format!("DNS servers: {dns}"),
                };
                add(
                    &mut results,
                    DiagnosticResult {
                        id: "dns".into(),
                        title: "DNS".into(),
                        status: DiagnosticStatus::Pass,
                        message,
                        detail: String::new(),
                        recommended_action: None,
                        fix_id: None,
                        requires_admin: false,
                    },
                );
            }
            None => add(
                &mut results,
                DiagnosticResult {
                    id: "dns".into(),
                    title: "DNS".into(),
                    status: DiagnosticStatus::Warn,
                    message: "No DNS server configured.".into(),
                    detail: "Hostnames cannot be resolved.".into(),
                    recommended_action: Some(
                        "Set the DNS server in the Network section (usually the router).".into(),
                    ),
                    fix_id: None,
                    requires_admin: true,
                },
            ),
        }

        // ------------------------------------- 8. LAN peer ping (connectivity)
        if let Some(own_ip) = ip_cfg.address.as_deref().and_then(IpMath::try_parse_ip) {
            if ip_cfg.prefix_length > 0 && ip_cfg.prefix_length <= 32 {
                let prefix = ip_cfg.prefix_length as u8;
                let net = IpMath::network_of(own_ip, prefix);
                let first = IpMath::first_host(net, prefix);
                let last = IpMath::last_host(net, prefix);
                let candidates: Vec<String> = IpMath::range(first, last)
                    .filter(|v| *v != own_ip)
                    .take(25)
                    .map(IpMath::to_string)
                    .collect();

                let mut peer: Option<(String, f64)> = None;
                for candidate in candidates {
                    let pr = ctx.platform.discovery.ping(&candidate, 1, 500);
                    if pr.any_success() {
                        peer = Some((candidate, pr.min_ms));
                        break;
                    }
                }
                match peer {
                    Some((ip, ms)) => add(
                        &mut results,
                        DiagnosticResult {
                            id: "peer".into(),
                            title: "LAN Peer Ping".into(),
                            status: DiagnosticStatus::Pass,
                            message: format!("Reached peer {ip} ({ms:.0} ms)."),
                            detail: "LAN connectivity confirmed with another device.".into(),
                            recommended_action: None,
                            fix_id: None,
                            requires_admin: false,
                        },
                    ),
                    None => add(
                        &mut results,
                        DiagnosticResult {
                            id: "peer".into(),
                            title: "LAN Peer Ping".into(),
                            status: DiagnosticStatus::Warn,
                            message: "No other device answered ping in the first 25 addresses."
                                .into(),
                            detail:
                                "The LAN may simply be quiet, or ICMP may be blocked between devices."
                                    .into(),
                            recommended_action: Some(
                                "Run a full Discovery scan for a definitive picture.".into(),
                            ),
                            fix_id: None,
                            requires_admin: false,
                        },
                    ),
                }
            }
        }

        // ------------------------------------- 9/11. Firewall, SMB, profile
        let fw = ctx.platform.firewall.status();
        let required = ctx.platform.firewall.required_rules();
        let smb = ctx.platform.smb.status();
        let category_fallback = ctx.platform.system_info.active_network_category();

        let missing_rules: Vec<&str> = required
            .iter()
            .filter(|(_, rule)| rule.as_ref().map(|r| !r.enabled).unwrap_or(true))
            .map(|(display, _)| display.as_str())
            .collect();

        if missing_rules.is_empty() {
            add(
                &mut results,
                DiagnosticResult {
                    id: "firewall".into(),
                    title: "Windows Firewall".into(),
                    status: DiagnosticStatus::Pass,
                    message:
                        "All required LAN rules (ICMP Echo, SMB-In, Network Discovery) are enabled."
                            .into(),
                    detail: String::new(),
                    recommended_action: None,
                    fix_id: None,
                    requires_admin: false,
                },
            );
        } else {
            add(
                &mut results,
                DiagnosticResult {
                    id: "firewall".into(),
                    title: "Windows Firewall".into(),
                    status: DiagnosticStatus::Warn,
                    message: format!(
                        "{} required rule(s) disabled: {}.",
                        missing_rules.len(),
                        missing_rules.join(", ")
                    ),
                    detail: "Disabled rules block ping and/or file sharing between LAN PCs."
                        .into(),
                    recommended_action: Some(
                        "Enable the specific rules in the Firewall section (never disable whole profiles).".into(),
                    ),
                    fix_id: Some("firewall.enableRequiredRules".into()),
                    requires_admin: true,
                },
            );
        }

        if !fw.domain_enabled && !fw.private_enabled && !fw.public_enabled {
            add(
                &mut results,
                DiagnosticResult {
                    id: "firewall.profiles".into(),
                    title: "Windows Firewall".into(),
                    status: DiagnosticStatus::Warn,
                    message: "All firewall profiles are DISABLED.".into(),
                    detail: "This is a security risk. Nanaininai enables specific rules instead of disabling profiles.".into(),
                    recommended_action: Some(
                        "Turn the firewall profiles back ON in the Firewall section (or Windows Security).".into(),
                    ),
                    fix_id: None,
                    requires_admin: true,
                },
            );
        }

        if smb.server_running && smb.client_running {
            add(
                &mut results,
                DiagnosticResult {
                    id: "sharing".into(),
                    title: "File Sharing".into(),
                    status: DiagnosticStatus::Pass,
                    message: "SMB client and server services are running.".into(),
                    detail: String::new(),
                    recommended_action: None,
                    fix_id: None,
                    requires_admin: false,
                },
            );
        } else {
            add(
                &mut results,
                DiagnosticResult {
                    id: "sharing".into(),
                    title: "File Sharing".into(),
                    status: DiagnosticStatus::Fail,
                    message: format!(
                        "SMB {}{} not running.",
                        if smb.server_running { "" } else { "server " },
                        if smb.client_running { "" } else { "client" }
                    ),
                    detail:
                        "File sharing and drive mapping need the LanmanServer/LanmanWorkstation services."
                            .into(),
                    recommended_action: Some(
                        "Enable File and Printer Sharing in the Sharing section.".into(),
                    ),
                    fix_id: Some("smb.enableFileSharing".into()),
                    requires_admin: true,
                },
            );
        }

        // ---------------------------------- 10. SMB connectivity to own server
        if smb.server_running && has_address {
            let addr = ip_cfg.address.clone().unwrap_or_default();
            if ctx.platform.discovery.is_smb_port_open(&addr, 800) {
                add(
                    &mut results,
                    DiagnosticResult {
                        id: "smb".into(),
                        title: "SMB Connectivity".into(),
                        status: DiagnosticStatus::Pass,
                        message: format!("SMB (port 445) reachable on {addr}."),
                        detail: String::new(),
                        recommended_action: None,
                        fix_id: None,
                        requires_admin: false,
                    },
                );
            } else {
                add(
                    &mut results,
                    DiagnosticResult {
                        id: "smb".into(),
                        title: "SMB Connectivity".into(),
                        status: DiagnosticStatus::Warn,
                        message: "Port 445 is not answering on this PC.".into(),
                        detail: "The SMB-In firewall rule may be disabled.".into(),
                        recommended_action: Some(
                            "Enable the 'File and Printer Sharing (SMB-In)' rule in the Firewall section."
                                .into(),
                        ),
                        fix_id: Some("firewall.enableRequiredRules".into()),
                        requires_admin: true,
                    },
                );
            }
        }

        // ---------------------------------------------- 12. Network profile
        let category = adapter1
            .as_ref()
            .and_then(|a| a.network_category.clone())
            .filter(|c| !c.is_empty())
            .or(category_fallback)
            .filter(|c| !c.is_empty());
        match category.as_deref() {
            Some("Public") => add(
                &mut results,
                DiagnosticResult {
                    id: "profile".into(),
                    title: "Network Profile".into(),
                    status: DiagnosticStatus::Warn,
                    message: "Current network profile: Public.".into(),
                    detail: "File sharing may be restricted on Public networks.".into(),
                    recommended_action: Some(
                        "Switch the network profile to Private (with confirmation).".into(),
                    ),
                    fix_id: Some("network.setPrivate".into()),
                    requires_admin: true,
                },
            ),
            Some(cat) => add(
                &mut results,
                DiagnosticResult {
                    id: "profile".into(),
                    title: "Network Profile".into(),
                    status: DiagnosticStatus::Pass,
                    message: format!("Current network profile: {cat}."),
                    detail: String::new(),
                    recommended_action: None,
                    fix_id: None,
                    requires_admin: false,
                },
            ),
            None => {}
        }

        results
    }

    /// Computes the transparent health score for a diagnostic list.
    ///
    /// Deduction table (warnings): gateway 5, dns 1, firewall 5, profile 3,
    /// subnet 2, peer 2, anything else 3. Hard failures pass 15, which the
    /// scorer doubles to 30. Every deduction carries the check message as its
    /// visible reason.
    pub fn compute_health(&self, results: &[DiagnosticResult]) -> HealthReport {
        let checks: Vec<HealthCheck> = results
            .iter()
            .map(|r| {
                let deduction = match r.status {
                    DiagnosticStatus::Warn => match r.id.as_str() {
                        "gateway" => 5,
                        "dns" => 1,
                        "firewall" => 5,
                        "profile" => 3,
                        "subnet" => 2,
                        "peer" => 2,
                        _ => 3,
                    },
                    DiagnosticStatus::Fail => 15,
                    _ => 0,
                };
                HealthCheck::new(r.title.clone(), r.status, deduction, r.message.clone())
            })
            .collect();
        HealthScorer::compute(&checks)
    }
}

type CoreCtx = Arc<AgentContext>;
