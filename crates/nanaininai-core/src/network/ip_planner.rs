use std::collections::HashSet;

use crate::models::LanProfile;
use crate::network::{IpMath, ValidationResult};

#[derive(Debug, Clone, Default)]
pub struct AllocationEntry {
    pub name: String,
    pub ip: String,
    pub is_gateway: bool,
    pub is_reserved: bool,
}

impl std::fmt::Display for AllocationEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:<16} {}", self.name, self.ip)
    }
}

#[derive(Debug, Clone, Default)]
pub struct AllocationPlan {
    pub network_cidr: String,
    pub entries: Vec<AllocationEntry>,
    pub validation: ValidationResult,
}

impl AllocationPlan {
    pub fn is_valid(&self) -> bool {
        self.validation.is_valid()
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str("NETWORK PLANNER\n");
        out.push_str(&format!("Network: {}\n\n", self.network_cidr));
        for e in &self.entries {
            let tag = if e.is_gateway {
                "  (gateway)"
            } else if e.is_reserved {
                "  (reserved)"
            } else {
                ""
            };
            out.push_str(&format!("{:<20} {}{}\n", e.name, e.ip, tag));
        }
        out
    }

    /// Human-readable allocation report including validation messages.
    pub fn render_report(&self) -> String {
        let mut out = String::new();
        if !self.validation.errors.is_empty() || !self.validation.warnings.is_empty() {
            out.push_str(&self.validation.render());
            out.push_str("\n\n");
        }
        out.push_str(&self.render());
        out
    }
}

/// Plans non-overlapping IP allocations for N hosts inside a subnet.
///
/// The planner can never produce duplicate addresses: allocations are generated
/// from a single ascending cursor and every candidate is checked against the
/// gateway, user-reserved and already-allocated sets.
pub struct IpPlanner;

impl IpPlanner {
    #[allow(clippy::too_many_arguments)]
    pub fn plan(
        network_cidr: &str,
        pc_count: i32,
        gateway: Option<&str>,
        reserved_extra: Option<&[String]>,
        start_ip: Option<&str>,
        name_prefix: &str,
        name_padding: i32,
        start_number: i32,
    ) -> AllocationPlan {
        let mut plan = AllocationPlan {
            network_cidr: network_cidr.to_string(),
            ..Default::default()
        };

        // Parse "a.b.c.d/p" (prefix or dotted mask).
        let Some(slash) = network_cidr.find('/') else {
            plan.validation.add_error(format!(
                "'{network_cidr}' is not valid CIDR notation (expected e.g. 192.168.10.0/24)."
            ));
            return plan;
        };
        let Some(network) = IpMath::try_parse_ip(&network_cidr[..slash]) else {
            plan.validation.add_error(format!(
                "'{network_cidr}' is not valid CIDR notation (expected e.g. 192.168.10.0/24)."
            ));
            return plan;
        };
        let Some(prefix) = IpMath::try_parse_prefix(&network_cidr[slash..]) else {
            plan.validation.add_error(format!(
                "'{network_cidr}' is not valid CIDR notation (expected e.g. 192.168.10.0/24)."
            ));
            return plan;
        };

        let net_addr = IpMath::network_of(network, prefix);
        if network != net_addr {
            plan.validation.add_warning(format!(
                "Network address given as {} but the actual network base of /{} is {}; planning on {}/{}.",
                IpMath::to_string(network),
                prefix,
                IpMath::to_string(net_addr),
                IpMath::to_string(net_addr),
                prefix
            ));
        }

        let first = IpMath::first_host(net_addr, prefix);
        let last = IpMath::last_host(net_addr, prefix);

        let mut blocked: HashSet<u32> = HashSet::new();
        let mut gateway_entry: Option<AllocationEntry> = None;

        if let Some(gateway) = gateway.filter(|g| !g.is_empty()) {
            match IpMath::try_parse_ip(gateway) {
                None => plan
                    .validation
                    .add_error(format!("Gateway '{gateway}' is not a valid IPv4 address.")),
                Some(gw) => {
                    if !IpMath::in_same_subnet(net_addr, gw, prefix) {
                        plan.validation.add_error(format!(
                            "Gateway {gateway} is outside {}/{}.",
                            IpMath::to_string(net_addr),
                            prefix
                        ));
                    } else {
                        blocked.insert(gw);
                        gateway_entry = Some(AllocationEntry {
                            name: "Gateway".to_string(),
                            ip: gateway.to_string(),
                            is_gateway: true,
                            is_reserved: false,
                        });
                    }
                }
            }
        }

        if let Some(reserved) = reserved_extra {
            for res in reserved {
                match IpMath::try_parse_ip(res) {
                    None => plan.validation.add_error(format!(
                        "Reserved address '{res}' is not a valid IPv4 address."
                    )),
                    Some(rip) => {
                        if !IpMath::in_same_subnet(net_addr, rip, prefix) {
                            plan.validation.add_error(format!(
                                "Reserved address {res} is outside {}/{}.",
                                IpMath::to_string(net_addr),
                                prefix
                            ));
                        } else if !blocked.insert(rip) {
                            plan.validation.add_warning(format!(
                                "Reserved address {res} is already reserved; ignoring duplicate."
                            ));
                        }
                    }
                }
            }
        }

        if pc_count < 0 {
            plan.validation.add_error("PC count must not be negative.");
        }
        if !plan.validation.errors.is_empty() {
            return plan;
        }

        let mut cursor = first;
        if let Some(start) = start_ip.filter(|s| !s.is_empty()) {
            match IpMath::try_parse_ip(start) {
                None => plan
                    .validation
                    .add_error(format!("Start IP '{start}' is not a valid IPv4 address.")),
                Some(start) => {
                    if start < first || start > last {
                        plan.validation.add_error(format!(
                            "Start IP {start} is outside the host range {} - {}.",
                            IpMath::to_string(first),
                            IpMath::to_string(last)
                        ));
                    } else {
                        cursor = start;
                    }
                }
            }
        }
        if !plan.validation.errors.is_empty() {
            return plan;
        }

        if let Some(gw) = gateway_entry {
            plan.entries.push(gw);
        }

        // Count free addresses from the cursor to the last usable host.
        let mut free: i64 = 0;
        let mut v = cursor;
        loop {
            if !blocked.contains(&v) {
                free += 1;
            }
            if v >= last {
                break;
            }
            v += 1;
        }
        if free < pc_count as i64 {
            plan.validation.add_error(format!(
                "Only {free} free addresses between {} and {}; {pc_count} requested. Reduce the count, choose a larger subnet, or move the start IP.",
                IpMath::to_string(cursor),
                IpMath::to_string(last)
            ));
            return plan;
        }

        let mut allocated: HashSet<u32> = HashSet::new();
        let mut allocated_min: Option<u32> = None;
        let mut allocated_max: Option<u32> = None;

        for i in 0..pc_count {
            // Advance to the next unblocked address.
            while blocked.contains(&cursor) && cursor < last {
                cursor += 1;
            }

            if allocated.contains(&cursor) {
                plan.validation.add_error(
                    "Internal error: planner attempted to allocate a duplicate address.",
                );
                return plan;
            }
            allocated.insert(cursor);
            allocated_min = Some(allocated_min.map_or(cursor, |m| m.min(cursor)));
            allocated_max = Some(allocated_max.map_or(cursor, |m| m.max(cursor)));

            let number = start_number + i;
            let padding = name_padding.max(1) as usize;
            plan.entries.push(AllocationEntry {
                name: format!("{name_prefix}-{number:0padding$}"),
                ip: IpMath::to_string(cursor),
                is_gateway: false,
                is_reserved: false,
            });

            if cursor >= last {
                cursor = last;
            } else {
                cursor += 1;
            }
        }

        if let (Some(min), Some(max)) = (allocated_min, allocated_max) {
            plan.validation.add_warning(format!(
                "Allocated addresses {} - {}; remember to configure the matching range on the switch/router DHCP exclusions if present.",
                IpMath::to_string(min),
                IpMath::to_string(max)
            ));
        }
        plan
    }

    /// Plans from an editable LAN profile.
    pub fn plan_profile(profile: &LanProfile) -> AllocationPlan {
        Self::plan(
            &profile.network_cidr,
            profile.pc_count,
            Some(&profile.gateway),
            Some(&profile.reserved_ips),
            Some(&profile.start_ip),
            &profile.name_prefix,
            profile.name_padding,
            1,
        )
    }
}
