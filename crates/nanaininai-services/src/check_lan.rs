use std::collections::HashMap;
use std::sync::Weak;

use nanaininai_core::models::{HealthReport, LanDevice};
use nanaininai_core::network::IpMath;

use crate::AgentContext;

pub type StatusProgress<'a> = &'a (dyn Fn(&str) + Send + Sync);

/// The human-readable CHECK LAN report.
#[derive(Debug, Clone, Default)]
pub struct LanReport {
    pub network_cidr: String,
    pub gateway: Option<String>,
    pub devices: Vec<LanDevice>,
    pub issues: Vec<String>,
    pub conflicts: Vec<String>,
    pub health: Option<HealthReport>,
}

impl LanReport {
    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str("LAN REPORT\n");
        out.push_str(&format!("Network: {}\n", self.network_cidr));
        out.push_str(&format!(
            "Gateway: {}\n",
            self.gateway.as_deref().unwrap_or("-")
        ));
        let online = self.devices.iter().filter(|d| d.online).count();
        out.push('\n');
        out.push_str(&format!(
            "Devices: {online} online, {} offline\n\n",
            self.devices.len() - online
        ));
        out.push_str("IP          HOSTNAME          STATUS   LATENCY  SMB\n");
        for d in &self.devices {
            let latency = match d.latency_ms {
                Some(ms) => format!("{}ms", ms.round() as i64),
                None => "-".to_string(),
            };
            out.push_str(&format!(
                "{:<12} {:<18} {:<8} {:<8} {}\n",
                d.ip,
                d.hostname.as_deref().unwrap_or("-"),
                if d.online { "ONLINE" } else { "OFFLINE" },
                latency,
                if d.smb_available { "yes" } else { "no" }
            ));
        }
        if !self.issues.is_empty() {
            out.push_str("\nIssues:\n");
            for i in &self.issues {
                out.push_str(&format!("  [!] {i}\n"));
            }
        }
        if !self.conflicts.is_empty() {
            out.push_str("\nPossible IP conflicts:\n");
            for c in &self.conflicts {
                out.push_str(&format!("  [!!] {c}\n"));
            }
        }
        if let Some(health) = &self.health {
            out.push('\n');
            out.push_str(&health.render());
            out.push('\n');
        }
        out
    }

    pub fn online_count(&self) -> usize {
        self.devices.iter().filter(|d| d.online).count()
    }
}

/// Implements the one-action "CHECK LAN" workflow.
pub struct CheckLanService {
    ctx: Weak<AgentContext>,
}

impl CheckLanService {
    pub fn from_weak(ctx: Weak<AgentContext>) -> Self {
        Self { ctx }
    }

    fn ctx(&self) -> std::sync::Arc<AgentContext> {
        self.ctx
            .upgrade()
            .expect("AgentContext must outlive its services")
    }

    pub fn check(
        &self,
        network_cidr_override: Option<&str>,
        progress: Option<StatusProgress<'_>>,
    ) -> LanReport {
        let ctx = self.ctx();
        let mut report = LanReport::default();
        let machine_name = ctx
            .platform
            .system_info
            .system_info()
            .map(|s| s.computer_name)
            .unwrap_or_default();

        let adapter = ctx
            .platform
            .system_info
            .system_info()
            .ok()
            .and_then(|s| s.primary_adapter().cloned());
        let ip_cfg = adapter.as_ref().and_then(|a| {
            ctx.platform
                .network_config
                .ip_config(&a.name)
                .ok()
                .flatten()
        });

        // 1-2. Detect local network / subnet.
        let cidr: String = if let Some(explicit) = network_cidr_override.filter(|s| !s.is_empty()) {
            explicit.to_string()
        } else if let Some(cfg) = &ip_cfg {
            let parsed = cfg
                .address
                .as_deref()
                .and_then(IpMath::try_parse_ip)
                .filter(|_| cfg.prefix_length > 0 && cfg.prefix_length <= 32);
            match parsed {
                Some(own) => {
                    let prefix = cfg.prefix_length as u8;
                    format!(
                        "{}/{}",
                        IpMath::to_string(IpMath::network_of(own, prefix)),
                        prefix
                    )
                }
                None => {
                    report.issues.push(
                        "No local IPv4 configuration - cannot determine subnet. Configure the network first or pass an explicit subnet."
                            .into(),
                    );
                    return report;
                }
            }
        } else {
            report.issues.push(
                "No local IPv4 configuration - cannot determine subnet. Configure the network first or pass an explicit subnet."
                    .into(),
            );
            return report;
        };

        let cidr = match crate::discovery::sanitize_scan_cidr(&cidr) {
            Ok(c) => c,
            Err(e) => {
                report.issues.push(e.to_string());
                return report;
            }
        };
        report.network_cidr = cidr.clone();

        if let Some(p) = progress {
            p(&format!("Scanning {cidr} ..."));
        }
        report.devices = match ctx.scan_subnet(&cidr, 1000, None) {
            Ok(d) => d,
            Err(e) => {
                report.issues.push(format!("Scan failed: {e}"));
                Vec::new()
            }
        };
        report.gateway = ip_cfg.as_ref().and_then(|c| c.gateway.clone());

        if let Some(p) = progress {
            p("Testing SMB on found devices ...");
        }
        for dev in report.devices.iter_mut().filter(|d| d.online) {
            dev.smb_available = ctx.platform.discovery.is_smb_port_open(&dev.ip, 500);
            let name = dev.hostname.clone().unwrap_or_else(|| dev.ip.clone());

            // Firewall-related finding: TCP open but ICMP was lost during scan.
            if dev.latency_ms.is_none() && dev.smb_available {
                dev.tcp_only = true;
                report.issues.push(format!(
                    "{name}: reachable over TCP but did not answer ICMP (echo requests likely blocked by its firewall)."
                ));
            }
            if dev.online
                && !dev.smb_available
                && dev.hostname.as_deref() != Some(machine_name.as_str())
            {
                report.issues.push(format!(
                    "{name}: SMB unavailable (sharing disabled or firewalled)."
                ));
            }
        }

        // Detect obvious IP conflicts from a single ARP view: the same MAC
        // answering on several addresses indicates an address conflict.
        let mut by_mac: HashMap<String, Vec<String>> = HashMap::new();
        for dev in report
            .devices
            .iter()
            .filter(|d| d.mac.as_deref().map(|m| !m.is_empty()).unwrap_or(false))
        {
            by_mac
                .entry(dev.mac.clone().unwrap_or_default().to_uppercase())
                .or_default()
                .push(dev.ip.clone());
        }
        let mut macs: Vec<String> = by_mac.keys().cloned().collect();
        macs.sort();
        for mac in macs {
            if let Some(ips) = by_mac.get(&mac) {
                if ips.len() > 1 {
                    report.conflicts.push(format!(
                        "MAC {mac} responds on multiple addresses: {}",
                        ips.join(", ")
                    ));
                }
            }
        }

        if let Some(p) = progress {
            p("Computing health score ...");
        }
        let diagnostics = ctx.diagnostics.run_all(None);
        let mut health = ctx.diagnostics.compute_health(&diagnostics);
        health.score = (health.score - 2 * report.issues.len() as i32).clamp(0, 100);
        report.health = Some(health);

        ctx.log.info(
            "lan.report",
            Some(&cidr),
            Some(&format!(
                "{} online; {} issues",
                report.online_count(),
                report.issues.len()
            )),
        );
        report
    }
}
