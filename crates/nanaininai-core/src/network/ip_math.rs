//! Platform-agnostic IPv4 / CIDR mathematics.

/// Pure functions over IPv4 addresses stored as `u32` (network byte order as a number).
pub struct IpMath;

impl IpMath {
    /// Parses a strict dotted-quad IPv4 address (no shorthand, no leading-zero octets).
    pub fn try_parse_ip(text: &str) -> Option<u32> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        let parts: Vec<&str> = trimmed.split('.').collect();
        if parts.len() != 4 {
            return None;
        }
        let mut result: u32 = 0;
        for part in parts {
            if part.is_empty() || part.len() > 3 {
                return None;
            }
            if !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            if part.len() > 1 && part.starts_with('0') {
                return None; // no leading zeros
            }
            let octet: u32 = part.parse().ok()?;
            if octet > 255 {
                return None;
            }
            result = (result << 8) | octet;
        }
        Some(result)
    }

    pub fn is_valid_ip(text: &str) -> bool {
        Self::try_parse_ip(text).is_some()
    }

    pub fn to_string(ip: u32) -> String {
        format!(
            "{}.{}.{}.{}",
            (ip >> 24) & 0xFF,
            (ip >> 16) & 0xFF,
            (ip >> 8) & 0xFF,
            ip & 0xFF
        )
    }

    /// Parses CIDR "/24" notation into a prefix length.
    pub fn try_parse_cidr(text: &str) -> Option<u8> {
        let t = text.trim();
        if !t.starts_with('/') {
            return None;
        }
        let digits = &t[1..];
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let p: u32 = digits.parse().ok()?;
        if p > 32 {
            return None;
        }
        Some(p as u8)
    }

    /// Parses a dotted subnet mask ("255.255.255.0") into a prefix length.
    pub fn try_parse_mask(text: &str) -> Option<u8> {
        let mask = Self::try_parse_ip(text)?;
        // Mask must be contiguous 1-bits followed by 0-bits.
        let inv = !mask;
        if (inv & inv.wrapping_add(1)) != 0 {
            return None;
        }
        Some(mask.count_ones() as u8)
    }

    /// Accepts either "/nn" CIDR or a dotted subnet mask.
    pub fn try_parse_prefix(text: &str) -> Option<u8> {
        if text.trim().starts_with('/') {
            Self::try_parse_cidr(text)
        } else {
            Self::try_parse_mask(text)
        }
    }

    pub fn popcount(v: u32) -> u32 {
        v.count_ones()
    }

    pub fn prefix_to_mask(prefix: u8) -> u32 {
        if prefix == 0 {
            0
        } else {
            u32::MAX << (32 - prefix)
        }
    }

    pub fn network_of(ip: u32, prefix: u8) -> u32 {
        ip & Self::prefix_to_mask(prefix)
    }

    pub fn broadcast_of(ip: u32, prefix: u8) -> u32 {
        Self::network_of(ip, prefix) | !Self::prefix_to_mask(prefix)
    }

    /// First usable host address (network + 1; for /31 and /32 returns network itself).
    pub fn first_host(ip: u32, prefix: u8) -> u32 {
        if prefix >= 31 {
            Self::network_of(ip, prefix)
        } else {
            Self::network_of(ip, prefix) + 1
        }
    }

    /// Last usable host address (broadcast - 1; for /31 and /32 returns broadcast).
    pub fn last_host(ip: u32, prefix: u8) -> u32 {
        if prefix >= 31 {
            Self::broadcast_of(ip, prefix)
        } else {
            Self::broadcast_of(ip, prefix) - 1
        }
    }

    pub fn usable_hosts(prefix: u8) -> i64 {
        if prefix >= 31 {
            1i64 << (32 - prefix)
        } else {
            (1i64 << (32 - prefix)) - 2
        }
    }

    /// True when `ip` is the network or broadcast address of its own subnet.
    pub fn is_network_or_broadcast(ip: u32, prefix: u8) -> bool {
        ip == Self::network_of(ip, prefix) || ip == Self::broadcast_of(ip, prefix)
    }

    pub fn in_same_subnet(a: u32, b: u32, prefix: u8) -> bool {
        Self::network_of(a, prefix) == Self::network_of(b, prefix)
    }

    /// Addresses that must never be allocated to a host (0/8, loopback, link-local, multicast, broadcast).
    pub fn is_reserved(ip: u32) -> bool {
        if ip == 0 || ip == u32::MAX {
            return true;
        }
        let first = ip >> 24;
        if first == 0 {
            return true; // 0.0.0.0/8
        }
        if first == 127 {
            return true; // loopback
        }
        if (ip & 0xFFFF_0000) == 0xA9FE_0000 {
            return true; // 169.254.0.0/16 link-local (APIPA)
        }
        if first >= 224 {
            return true; // multicast + reserved
        }
        false
    }

    pub fn is_private_range(ip: u32) -> bool {
        let a = ip >> 24;
        let b = (ip >> 16) & 0xFF;
        a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168)
    }

    pub fn increment(ip: u32) -> u32 {
        ip.saturating_add(1)
    }

    pub fn decrement(ip: u32) -> u32 {
        ip.saturating_sub(1)
    }

    /// Enumerates host addresses from start to end inclusive (no wraparound).
    pub fn range(start: u32, end: u32) -> impl Iterator<Item = u32> {
        start..=end
    }
}
