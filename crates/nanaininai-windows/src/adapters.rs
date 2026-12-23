//! Native system and adapter inspection through the IP Helper API, the
//! Network List Manager COM interfaces and the registry.

use std::net::Ipv6Addr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nanaininai_core::abstractions::SystemInfoProvider;
use nanaininai_core::error::CoreResult;
use nanaininai_core::logging::LogSink;
use nanaininai_core::models::{AdapterInfo, SystemInfo, WorkgroupInfo};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST,
    GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::NetworkManagement::NetManagement::{
    NetApiBufferFree, NetGetJoinInformation, NetSetupDomainName, NetSetupWorkgroupName,
    NETSETUP_JOIN_STATUS,
};
use windows::Win32::Networking::NetworkListManager::{
    INetworkListManager, NetworkListManager, NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED,
    NLM_NETWORK_CATEGORY_PRIVATE, NLM_NETWORK_CATEGORY_PUBLIC,
};
use windows::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::SystemInformation::{
    ComputerNamePhysicalDnsHostname, GetComputerNameExW,
};

use crate::common::{
    adapter_guid_string, ipv4_from_bytes, pwstr_to_string, reg_read_string, reg_read_u32, ComGuard,
};
use crate::elevation;

const RUNTIME_CACHE_TTL: Duration = Duration::from_secs(3);
const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
const IF_TYPE_TUNNEL: u32 = 131;
const IP_ADAPTER_DHCP_ENABLED_FLAG: u32 = 0x0000_0004;
const ERROR_SUCCESS: u32 = 0;

#[derive(Default)]
struct CacheInner {
    adapters: Option<(Instant, Vec<AdapterInfo>)>,
    workgroup: Option<(Instant, WorkgroupInfo)>,
}

/// Short-lived runtime cache for adapter and workgroup queries.
pub struct AdapterCache {
    inner: Mutex<CacheInner>,
}

impl AdapterCache {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(CacheInner::default()),
        }
    }

    pub fn invalidate(&self) {
        let mut g = self.inner.lock().unwrap();
        g.adapters = None;
        g.workgroup = None;
    }

    fn cached_adapters(&self, collect: impl FnOnce() -> Vec<AdapterInfo>) -> Vec<AdapterInfo> {
        {
            let g = self.inner.lock().unwrap();
            if let Some((at, list)) = &g.adapters {
                if at.elapsed() < RUNTIME_CACHE_TTL {
                    return list.clone();
                }
            }
        }
        let list = collect();
        let mut g = self.inner.lock().unwrap();
        g.adapters = Some((Instant::now(), list.clone()));
        list
    }

    fn cached_workgroup(&self, collect: impl FnOnce() -> WorkgroupInfo) -> WorkgroupInfo {
        {
            let g = self.inner.lock().unwrap();
            if let Some((at, wg)) = &g.workgroup {
                if at.elapsed() < RUNTIME_CACHE_TTL {
                    return wg.clone();
                }
            }
        }
        let wg = collect();
        let mut g = self.inner.lock().unwrap();
        g.workgroup = Some((Instant::now(), wg.clone()));
        wg
    }
}

impl Default for AdapterCache {
    fn default() -> Self {
        Self::new()
    }
}

/// System information provider backed by native Windows APIs.
#[derive(Clone)]
pub struct WinSystem {
    #[allow(dead_code)]
    log: Arc<dyn LogSink>,
    cache: Arc<AdapterCache>,
}

impl WinSystem {
    pub fn new(log: Arc<dyn LogSink>, cache: Arc<AdapterCache>) -> Self {
        Self { log, cache }
    }

    pub fn adapters_cached(&self) -> Vec<AdapterInfo> {
        let cache = self.cache.clone();
        self.cache.cached_adapters(|| collect_adapters(&cache))
    }

    pub fn workgroup_cached(&self) -> WorkgroupInfo {
        self.cache.cached_workgroup(query_workgroup)
    }
}

impl SystemInfoProvider for WinSystem {
    fn system_info(&self) -> CoreResult<SystemInfo> {
        let computer_name = unsafe {
            let mut buf = [0u16; 256];
            let mut size = buf.len() as u32;
            let ok = GetComputerNameExW(
                ComputerNamePhysicalDnsHostname,
                Some(PWSTR(buf.as_mut_ptr())),
                &mut size,
            );
            if ok.is_ok() {
                let end = buf.iter().position(|u| *u == 0).unwrap_or(buf.len());
                String::from_utf16_lossy(&buf[..end])
            } else {
                std::env::var("COMPUTERNAME").unwrap_or_else(|_| "unknown".to_string())
            }
        };

        let subkey = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let product = reg_read_string(subkey, "ProductName").unwrap_or_default();
        let display_version = reg_read_string(subkey, "DisplayVersion").unwrap_or_default();
        let build_number = reg_read_string(subkey, "CurrentBuildNumber")
            .or_else(|| reg_read_string(subkey, "CurrentBuild"))
            .unwrap_or_default();
        let major = reg_read_u32(subkey, "CurrentMajorVersionNumber").unwrap_or(10);
        let minor = reg_read_u32(subkey, "CurrentMinorVersionNumber").unwrap_or(0);
        let ubr = reg_read_u32(subkey, "UBR");
        let edition = if product.is_empty() {
            "Windows".to_string()
        } else {
            product
        };
        let windows_version = if !display_version.is_empty() {
            format!("Windows {display_version}")
        } else {
            format!("Windows {major}.{minor}")
        };
        let build = match ubr {
            Some(u) if !build_number.is_empty() => format!("{major}.{minor}.{build_number}.{u}"),
            _ if !build_number.is_empty() => format!("{major}.{minor}.{build_number}"),
            _ => format!("{major}.{minor}"),
        };

        let wg = self.workgroup_cached();
        let adapters = self.adapters_cached();
        let current_user = std::env::var("USERNAME").unwrap_or_else(|_| "unknown".to_string());

        Ok(SystemInfo {
            computer_name,
            windows_version,
            edition,
            build,
            current_user,
            workgroup: wg.workgroup,
            is_domain_joined: wg.is_domain_joined,
            is_elevated: elevation::is_admin(),
            os_platform: "Windows".to_string(),
            adapters,
        })
    }

    fn workgroup_info(&self) -> CoreResult<WorkgroupInfo> {
        Ok(self.workgroup_cached())
    }

    fn active_network_category(&self) -> Option<String> {
        self.adapters_cached()
            .into_iter()
            .find(|a| a.is_primary && a.status == "UP")
            .and_then(|a| a.network_category)
    }

    fn invalidate_cache(&self) {
        self.cache.invalidate();
    }
}

// ------------------------------------------------------------ workgroup

fn query_workgroup() -> WorkgroupInfo {
    let mut info = WorkgroupInfo::default();
    unsafe {
        let mut name_buf = PWSTR::null();
        let mut status = NETSETUP_JOIN_STATUS::default();
        let rc = NetGetJoinInformation(PCWSTR::null(), &mut name_buf, &mut status);
        if rc == ERROR_SUCCESS && !name_buf.is_null() {
            let name = pwstr_to_string(name_buf);
            let _ = NetApiBufferFree(Some(name_buf.0 as *const core::ffi::c_void));
            if status == NetSetupDomainName {
                info.is_domain_joined = true;
                info.workgroup = name;
            } else if status == NetSetupWorkgroupName {
                info.workgroup = name;
            }
            return info;
        }
    }
    // Fallback: environment variable.
    if let Ok(wg) = std::env::var("USERDOMAIN") {
        info.workgroup = wg;
    }
    info
}

// ------------------------------------------------------------- adapters

fn category_map() -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let _com = ComGuard::new();
    unsafe {
        let Ok(mgr) = CoCreateInstance::<_, INetworkListManager>(
            &NetworkListManager,
            None,
            CLSCTX_INPROC_SERVER,
        ) else {
            return map;
        };
        let Ok(connections) = mgr.GetNetworkConnections() else {
            return map;
        };
        loop {
            let mut item: [Option<
                windows::Win32::Networking::NetworkListManager::INetworkConnection,
            >; 1] = [None];
            let mut fetched: u32 = 0;
            if connections.Next(&mut item, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            let Some(conn) = item[0].take() else { break };
            let Ok(adapter_id) = conn.GetAdapterId() else {
                continue;
            };
            let Ok(network) = conn.GetNetwork() else {
                continue;
            };
            let Ok(category) = network.GetCategory() else {
                continue;
            };
            let label = if category == NLM_NETWORK_CATEGORY_PRIVATE {
                "Private"
            } else if category == NLM_NETWORK_CATEGORY_PUBLIC {
                "Public"
            } else if category == NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED {
                "DomainAuthenticated"
            } else {
                continue;
            };
            map.insert(
                adapter_guid_string(&adapter_id).to_uppercase(),
                label.to_string(),
            );
        }
    }
    map
}

fn ipv4_of(addr: &windows::Win32::Networking::WinSock::SOCKET_ADDRESS) -> Option<String> {
    unsafe {
        if addr.lpSockaddr.is_null() || (*addr.lpSockaddr).sa_family != AF_INET {
            return None;
        }
        let sin = &*(addr.lpSockaddr as *const SOCKADDR_IN);
        Some(ipv4_from_bytes(&sin.sin_addr as *const _ as *const u8))
    }
}

fn ipv6_of(addr: &windows::Win32::Networking::WinSock::SOCKET_ADDRESS) -> Option<String> {
    unsafe {
        if addr.lpSockaddr.is_null() || (*addr.lpSockaddr).sa_family != AF_INET6 {
            return None;
        }
        let sin6 = &*(addr.lpSockaddr as *const SOCKADDR_IN6);
        let mut octets = [0u8; 16];
        std::ptr::copy_nonoverlapping(
            &sin6.sin6_addr as *const _ as *const u8,
            octets.as_mut_ptr(),
            16,
        );
        // Skip link-local addresses (fe80::/10).
        if octets[0] == 0xfe && (octets[1] & 0xc0) == 0x80 {
            return None;
        }
        Some(Ipv6Addr::from(octets).to_string())
    }
}

fn collect_adapters(cache: &AdapterCache) -> Vec<AdapterInfo> {
    let mut list: Vec<AdapterInfo> = Vec::new();
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_INCLUDE_GATEWAYS;

    unsafe {
        let mut size: u32 = 16 * 1024;
        let mut buf: Vec<u64>;
        let mut attempts = 0;
        let first: *mut IP_ADAPTER_ADDRESSES_LH;
        loop {
            buf = vec![0u64; (size as usize).div_ceil(8)];
            let rc = GetAdaptersAddresses(
                AF_UNSPEC.0 as u32,
                flags,
                None,
                Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut size,
            );
            if rc == ERROR_SUCCESS {
                first = buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
                break;
            }
            if rc == ERROR_BUFFER_OVERFLOW.0 && attempts < 4 {
                attempts += 1;
                continue;
            }
            return list;
        }
        let _keep_alive = &buf;

        let categories = category_map();

        let mut p = first;
        while !p.is_null() {
            let a = &*p;
            p = a.Next;

            let if_type = a.IfType;
            if if_type == IF_TYPE_SOFTWARE_LOOPBACK || if_type == IF_TYPE_TUNNEL {
                continue;
            }
            let description = pwstr_to_string(a.Description);
            let desc_lower = description.to_lowercase();
            if desc_lower.contains("wfp")
                || desc_lower.contains("lightweight filter")
                || desc_lower.contains("qos packet scheduler")
                || desc_lower.contains("native wifi filter")
            {
                continue;
            }

            // IPv4 unicast address + prefix length.
            let mut ipv4: Option<String> = None;
            let mut prefix: Option<i32> = None;
            let mut u = a.FirstUnicastAddress;
            while !u.is_null() {
                let uni = &*u;
                if let Some(addr) = ipv4_of(&uni.Address) {
                    ipv4 = Some(addr);
                    prefix = if uni.OnLinkPrefixLength > 0 {
                        Some(uni.OnLinkPrefixLength as i32)
                    } else {
                        None
                    };
                    break;
                }
                u = uni.Next;
            }

            // Skip filter/dummy interfaces that expose no IPv4 address.
            if ipv4.is_none() {
                continue;
            }

            // IPv6 (first non-link-local).
            let mut ipv6: Option<String> = None;
            let mut u6 = a.FirstUnicastAddress;
            while !u6.is_null() {
                let uni = &*u6;
                if let Some(addr) = ipv6_of(&uni.Address) {
                    ipv6 = Some(addr);
                    break;
                }
                u6 = uni.Next;
            }

            // Gateway.
            let mut gateway: Option<String> = None;
            let mut g = a.FirstGatewayAddress;
            while !g.is_null() {
                let gw = &*g;
                if let Some(addr) = ipv4_of(&gw.Address) {
                    gateway = Some(addr);
                    break;
                }
                g = gw.Next;
            }

            // DNS servers.
            let mut dns: Vec<String> = Vec::new();
            let mut d = a.FirstDnsServerAddress;
            while !d.is_null() {
                let srv = &*d;
                if let Some(addr) = ipv4_of(&srv.Address) {
                    dns.push(addr);
                }
                d = srv.Next;
            }

            let name = pwstr_to_string(a.FriendlyName);
            let id = a.AdapterName.to_string().unwrap_or_default();
            let mac_len = (a.PhysicalAddressLength as usize).min(8);
            let mac = if mac_len > 0 {
                a.PhysicalAddress[..mac_len]
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join("-")
            } else {
                "00-00-00-00-00-00".to_string()
            };
            let status = if a.OperStatus == IfOperStatusUp {
                "UP"
            } else {
                "DOWN"
            };
            let dhcp_enabled = (a.Anonymous2.Flags & IP_ADAPTER_DHCP_ENABLED_FLAG) != 0;
            let category = categories.get(&id.to_uppercase()).cloned();

            list.push(AdapterInfo {
                id,
                name,
                description,
                status: status.to_string(),
                mac,
                ipv4,
                prefix_length: prefix,
                ipv6,
                dhcp_enabled,
                gateway,
                dns_servers: dns,
                network_category: category,
                is_primary: false,
            });
        }
    }

    // Prefer the first UP adapter with an IPv4 as primary.
    if let Some(primary) = list
        .iter_mut()
        .find(|a| a.status == "UP" && a.ipv4.is_some())
    {
        primary.is_primary = true;
    }
    let _ = cache;
    list
}

/// Returns the cached adapter list (3 second runtime TTL).
pub fn cached_adapters(cache: &AdapterCache) -> Vec<AdapterInfo> {
    cache.cached_adapters(|| collect_adapters(cache))
}

/// Drops the cached adapter and workgroup data.
#[allow(dead_code)]
pub fn invalidate_adapter_cache(cache: &AdapterCache) {
    cache.invalidate();
}
