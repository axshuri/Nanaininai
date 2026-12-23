use crate::models::{IpConfig, IpConfigMode};
use crate::network::IpMath;

/// Validated result with human-readable errors and warnings.
#[derive(Debug, Clone, Default)]
pub struct ValidationResult {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl ValidationResult {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn add_error(&mut self, message: impl Into<String>) {
        self.errors.push(message.into());
    }

    pub fn add_warning(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }

    pub fn render(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        for e in &self.errors {
            lines.push(format!("[FAIL] {e}"));
        }
        for w in &self.warnings {
            lines.push(format!("[WARN] {w}"));
        }
        if self.errors.is_empty() && self.warnings.is_empty() {
            return "[PASS] configuration is valid.".to_string();
        }
        lines.join("\n")
    }
}

/// Validates an IPv4 configuration before it is applied to an adapter.
pub struct IpValidator;

impl IpValidator {
    /// Validates a static IPv4 configuration.
    ///
    /// `known_ips` is an optional list of IPs known to be in use on the LAN
    /// (used for duplicate detection).
    pub fn validate_static(config: &IpConfig, known_ips: Option<&[String]>) -> ValidationResult {
        let mut r = ValidationResult::default();

        let Some(ip) = config.address.as_deref().and_then(IpMath::try_parse_ip) else {
            r.add_error(format!(
                "IP address '{}' is not a valid IPv4 address (expected e.g. 192.168.10.10).",
                config.address.as_deref().unwrap_or("(empty)")
            ));
            return r;
        };

        if !(0..=32).contains(&config.prefix_length) {
            r.add_error(format!(
                "Prefix length /{} is invalid; expected /1 to /32.",
                config.prefix_length
            ));
            return r;
        }
        let prefix = config.prefix_length as u8;

        if IpMath::is_network_or_broadcast(ip, prefix) {
            r.add_error(format!(
                "{}/{} is the network or broadcast address of its subnet and cannot be assigned to a host.",
                IpMath::to_string(ip),
                prefix
            ));
        }

        if IpMath::is_reserved(ip) {
            r.add_error(format!(
                "{} is a reserved address (loopback / link-local / multicast / broadcast) and cannot be assigned.",
                IpMath::to_string(ip)
            ));
        }

        if prefix < 8 {
            r.add_warning(format!(
                "/{prefix} is an unusually large subnet for a small LAN; verify this is intended."
            ));
        }

        // Gateway checks
        match config.gateway.as_deref() {
            None | Some("") => {
                r.add_warning(
                    "No default gateway configured; this PC will not be able to reach other subnets or the internet.",
                );
            }
            Some(gateway) => {
                if let Some(gw) = IpMath::try_parse_ip(gateway) {
                    if IpMath::is_reserved(gw) {
                        r.add_error(format!("Gateway {gateway} is a reserved address."));
                    } else if !IpMath::in_same_subnet(ip, gw, prefix) {
                        r.add_error(format!(
                            "Gateway {gateway} is outside the subnet of {}/{}.",
                            config.address.as_deref().unwrap_or(""),
                            prefix
                        ));
                    } else if gw == ip {
                        r.add_error("Gateway must not be the address of this PC.");
                    } else if IpMath::is_network_or_broadcast(gw, prefix) {
                        r.add_error(format!(
                            "Gateway {gateway} is the network/broadcast address of the subnet."
                        ));
                    }
                } else {
                    r.add_error(format!("Gateway '{gateway}' is not a valid IPv4 address."));
                }
            }
        }

        // DNS checks
        for (label, dns) in [
            ("Preferred DNS", config.preferred_dns.as_deref()),
            ("Alternate DNS", config.alternate_dns.as_deref()),
        ] {
            let Some(dns) = dns.filter(|s| !s.is_empty()) else {
                continue;
            };
            match IpMath::try_parse_ip(dns) {
                None => r.add_error(format!("{label} '{dns}' is not a valid IPv4 address.")),
                Some(dns_ip) => {
                    if IpMath::is_reserved(dns_ip) {
                        r.add_error(format!("{label} {dns} is a reserved address."));
                    } else if dns_ip == ip {
                        r.add_warning(format!(
                            "{label} points at this PC; make sure a DNS server is actually running here."
                        ));
                    }
                }
            }
        }

        if config.preferred_dns.as_deref().unwrap_or("").is_empty() {
            r.add_warning("No preferred DNS configured; hostname resolution may fail.");
        }

        // Duplicate-IP detection
        if let Some(known) = known_ips {
            for k in known {
                if IpMath::try_parse_ip(k) == Some(ip) {
                    r.add_error(format!(
                        "IP conflict: {} already appears to be in use on this LAN.",
                        config.address.as_deref().unwrap_or("")
                    ));
                    break;
                }
            }
        }

        r
    }

    /// Validates that a device with an existing config can talk to its gateway/subnet.
    pub fn validate_consistency(cfg: &IpConfig) -> ValidationResult {
        let mut r = ValidationResult::default();
        if cfg.mode == IpConfigMode::Dhcp {
            return r;
        }
        let (Some(address), Some(gateway)) = (cfg.address.as_deref(), cfg.gateway.as_deref())
        else {
            return r;
        };
        if cfg.prefix_length < 0 || cfg.prefix_length > 32 {
            return r;
        }
        let prefix = cfg.prefix_length as u8;
        if let (Some(ip), Some(gw)) = (IpMath::try_parse_ip(address), IpMath::try_parse_ip(gateway))
        {
            if !IpMath::in_same_subnet(ip, gw, prefix) {
                r.add_error(format!(
                    "IP {address}/{prefix} and gateway {gateway} are in different subnets."
                ));
            }
        }
        r
    }
}
