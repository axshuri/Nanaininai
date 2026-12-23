//! Subnet-scan safety and discovery helpers.

use nanaininai_core::abstractions::DiscoveryService;
use nanaininai_core::error::{CoreError, CoreResult};
use nanaininai_core::models::LanDevice;
use nanaininai_core::network::{IpMath, MAX_SCAN_PREFIX};

/// Progress callback for discovery scans.
pub type DeviceProgress<'a> = &'a (dyn Fn(&LanDevice) + Send + Sync);

/// Validates and normalises a scan target.
///
/// Rules (safety boundary):
/// - Input must be `<ip>/<prefix-or-mask>`.
/// - The prefix is hard-capped at /22 (a /16 request becomes a /22 scan of the
///   same aligned network). Wider scans are never performed.
/// - Only private IPv4 LAN ranges (10/8, 172.16/12, 192.168/16) may be scanned.
///   Arbitrary internet or remote-network scanning is not implemented.
pub fn sanitize_scan_cidr(network_cidr: &str) -> CoreResult<String> {
    let slash = network_cidr.find('/').ok_or_else(|| {
        CoreError::invalid(format!(
            "'{network_cidr}' is not valid CIDR notation (expected e.g. 192.168.10.0/24)."
        ))
    })?;
    let (ip_text, prefix_text) = network_cidr.split_at(slash);
    let network = IpMath::try_parse_ip(ip_text).ok_or_else(|| {
        CoreError::invalid(format!(
            "'{network_cidr}' is not valid CIDR notation (expected e.g. 192.168.10.0/24)."
        ))
    })?;
    let mut prefix = IpMath::try_parse_prefix(prefix_text).ok_or_else(|| {
        CoreError::invalid(format!(
            "'{network_cidr}' is not valid CIDR notation (expected e.g. 192.168.10.0/24)."
        ))
    })?;

    // Hard safety limit: never scan more than a /22 (1,022 usable hosts).
    if prefix < MAX_SCAN_PREFIX {
        prefix = MAX_SCAN_PREFIX;
    }
    let net = IpMath::network_of(network, prefix);
    if !IpMath::is_private_range(net) {
        return Err(CoreError::invalid(format!(
            "{}/{} is not a private LAN subnet. Scanning is restricted to the local private network (10/8, 172.16/12, 192.168/16) and is hard-capped at /{}.",
            IpMath::to_string(net), prefix, MAX_SCAN_PREFIX
        )));
    }
    Ok(format!("{}/{}", IpMath::to_string(net), prefix))
}

/// Applies the scan safety rules and then invokes the platform discovery service.
pub fn scan_subnet(
    discovery: &dyn DiscoveryService,
    network_cidr: &str,
    timeout_ms: u64,
    progress: Option<DeviceProgress<'_>>,
) -> CoreResult<Vec<LanDevice>> {
    let safe = sanitize_scan_cidr(network_cidr)?;
    discovery.scan(&safe, timeout_ms, progress)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_wide_subnets_to_slash_22() {
        assert_eq!(
            sanitize_scan_cidr("192.168.10.5/16").unwrap(),
            "192.168.8.0/22"
        );
        assert_eq!(sanitize_scan_cidr("10.1.2.3/8").unwrap(), "10.1.0.0/22");
        assert_eq!(
            sanitize_scan_cidr("192.168.10.0/24").unwrap(),
            "192.168.10.0/24"
        );
    }

    #[test]
    fn rejects_public_and_invalid_targets() {
        assert!(sanitize_scan_cidr("8.8.8.0/24").is_err());
        assert!(sanitize_scan_cidr("banana").is_err());
        assert!(sanitize_scan_cidr("192.168.10.0/33").is_err());
    }
}
