//! Network discovery: native ICMP echo (IP Helper), TCP connectivity checks,
//! ARP table (IP Helper), reverse name lookup (WinSock `GetNameInfoW`) and
//! SMB port (445) probing.

use std::collections::HashMap;
use std::net::{Ipv4Addr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

use nanaininai_core::abstractions::{DeviceProgress, DiscoveryService};
use nanaininai_core::error::{CoreError, CoreResult};
use nanaininai_core::logging::LogSink;
use nanaininai_core::models::{LanDevice, PingResult};
use nanaininai_core::network::{IpMath, MAX_SCAN_PREFIX};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIpNetTable2, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, ICMP_ECHO_REPLY,
    MIB_IPNET_TABLE2,
};
use windows::Win32::Networking::WinSock::{
    GetNameInfoW, WSAStartup, AF_INET, SOCKADDR, SOCKADDR_IN, WSADATA,
};

use crate::common::ipv4_from_bytes;

const IP_SUCCESS: u32 = 0;
const NI_NAMEREQD: i32 = 0x8;

static WINSOCK: Once = Once::new();

fn init_winsock() {
    WINSOCK.call_once(|| unsafe {
        let mut data = WSADATA::default();
        let _ = WSAStartup(0x0202, &mut data);
    });
}

fn tcp_open(host: &str, port: u16, timeout_ms: u64) -> bool {
    let timeout = Duration::from_millis(timeout_ms.clamp(50, 5000));
    let Ok(addrs) = (host, port).to_socket_addrs() else {
        return false;
    };
    for addr in addrs {
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return true;
        }
    }
    false
}

fn resolve_ipv4(host: &str) -> Option<u32> {
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return Some(u32::from(ip));
    }
    (host, 0u16)
        .to_socket_addrs()
        .ok()?
        .find_map(|a| match a.ip() {
            std::net::IpAddr::V4(v4) => Some(u32::from(v4)),
            _ => None,
        })
}

/// Sends one ICMP echo request. Returns latency in ms on success.
fn icmp_echo(
    handle: windows::Win32::Foundation::HANDLE,
    dest: u32,
    timeout_ms: u64,
) -> Option<f64> {
    let payload = [0x61u8; 32];
    // Reply buffer must be large enough for ICMP_ECHO_REPLY + payload; keep 8-byte alignment.
    let mut reply = [0u64; 32];
    let count = unsafe {
        IcmpSendEcho(
            handle,
            dest,
            payload.as_ptr() as *const core::ffi::c_void,
            payload.len() as u16,
            None,
            reply.as_mut_ptr() as *mut core::ffi::c_void,
            (reply.len() * 8) as u32,
            timeout_ms.clamp(1, 60_000) as u32,
        )
    };
    if count == 0 {
        return None;
    }
    let reply_ptr = reply.as_ptr() as *const ICMP_ECHO_REPLY;
    unsafe {
        if (*reply_ptr).Status == IP_SUCCESS {
            Some((*reply_ptr).RoundTripTime as f64)
        } else {
            None
        }
    }
}

fn reverse_name(ip: u32) -> Option<String> {
    init_winsock();
    let octets = ip.to_be_bytes();
    let mut sin = SOCKADDR_IN {
        sin_family: AF_INET,
        ..Default::default()
    };
    unsafe {
        // sin_addr begins at byte offset 4 in SOCKADDR_IN.
        let dst = &mut sin as *mut SOCKADDR_IN as *mut u8;
        std::ptr::copy_nonoverlapping(octets.as_ptr(), dst.add(4), 4);
    }
    let mut host = [0u16; 256];
    let rc = unsafe {
        GetNameInfoW(
            &sin as *const SOCKADDR_IN as *const SOCKADDR,
            windows::Win32::Networking::WinSock::socklen_t(
                std::mem::size_of::<SOCKADDR_IN>() as i32
            ),
            Some(&mut host),
            None,
            NI_NAMEREQD,
        )
    };
    if rc != 0 {
        return None;
    }
    let end = host.iter().position(|u| *u == 0).unwrap_or(host.len());
    let name = String::from_utf16_lossy(&host[..end]);
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn arp_table() -> HashMap<u32, String> {
    let mut map = HashMap::new();
    unsafe {
        let mut table: *mut MIB_IPNET_TABLE2 = std::ptr::null_mut();
        let rc = GetIpNetTable2(AF_INET, &mut table);
        if rc.0 != 0 || table.is_null() {
            return map;
        }
        let num = (*table).NumEntries as usize;
        let rows = (*table).Table.as_ptr();
        for i in 0..num {
            let row = &*rows.add(i);
            let family = row.Address.si_family.0;
            if family != AF_INET.0 {
                continue;
            }
            let octets_ptr = &row.Address.Ipv4.sin_addr as *const _ as *const u8;
            let ip = u32::from_be_bytes([
                *octets_ptr,
                *octets_ptr.add(1),
                *octets_ptr.add(2),
                *octets_ptr.add(3),
            ]);
            let mac_len = (row.PhysicalAddressLength as usize).min(32);
            if mac_len == 0 {
                continue;
            }
            let mac = row.PhysicalAddress[..mac_len]
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join("-");
            if mac == "FF-FF-FF-FF-FF-FF" || mac.chars().all(|c| c == '0' || c == '-') {
                continue;
            }
            map.insert(ip, mac);
        }
        FreeMibTable(table as *const core::ffi::c_void);
    }
    map
}

pub struct WinDiscovery {
    #[allow(dead_code)]
    log: Arc<dyn LogSink>,
}

impl WinDiscovery {
    pub fn new(log: Arc<dyn LogSink>) -> Self {
        Self { log }
    }
}

impl DiscoveryService for WinDiscovery {
    fn scan(
        &self,
        network_cidr: &str,
        timeout_ms: u64,
        progress: Option<DeviceProgress<'_>>,
    ) -> CoreResult<Vec<LanDevice>> {
        // Parse and enforce the hard /22 safety limit here as well.
        let slash = network_cidr.find('/').ok_or_else(|| {
            CoreError::invalid(format!(
                "'{network_cidr}' is not valid CIDR notation (expected e.g. 192.168.10.0/24)."
            ))
        })?;
        let (ip_part, prefix_part) = network_cidr.split_at(slash);
        let network = IpMath::try_parse_ip(ip_part).ok_or_else(|| {
            CoreError::invalid(format!(
                "'{network_cidr}' is not valid CIDR notation (expected e.g. 192.168.10.0/24)."
            ))
        })?;
        let mut prefix = IpMath::try_parse_prefix(prefix_part).ok_or_else(|| {
            CoreError::invalid(format!(
                "'{network_cidr}' is not valid CIDR notation (expected e.g. 192.168.10.0/24)."
            ))
        })?;
        if prefix < MAX_SCAN_PREFIX {
            prefix = MAX_SCAN_PREFIX;
        }
        let net = IpMath::network_of(network, prefix);
        if !IpMath::is_private_range(net) {
            return Err(CoreError::invalid(format!(
                "{}/{} is not a private LAN subnet; scanning is restricted to the local network.",
                IpMath::to_string(net),
                prefix
            )));
        }
        let first = IpMath::first_host(net, prefix);
        let last = IpMath::last_host(net, prefix);
        let hosts: Vec<u32> = IpMath::range(first, last).collect();

        let icmp_timeout = timeout_ms.clamp(50, 1000);
        let next = AtomicUsize::new(0);
        let found: Mutex<Vec<(u32, Option<f64>, bool)>> = Mutex::new(Vec::new());
        let worker_count = hosts.len().clamp(1, 64);

        std::thread::scope(|scope| {
            for _ in 0..worker_count {
                scope.spawn(|| {
                    let handle = match unsafe { IcmpCreateFile() } {
                        Ok(h) => h,
                        Err(_) => return,
                    };
                    let mut local: Vec<(u32, Option<f64>, bool)> = Vec::new();
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        if idx >= hosts.len() {
                            break;
                        }
                        let ip = hosts[idx];
                        if let Some(latency) = icmp_echo(handle, ip, icmp_timeout) {
                            let text = IpMath::to_string(ip);
                            let smb = tcp_open(&text, 445, 600);
                            local.push((ip, Some(latency), smb));
                        } else {
                            // A host that does not answer ICMP may still be online:
                            // probe TCP 445 before classifying it as offline.
                            let text = IpMath::to_string(ip);
                            if tcp_open(&text, 445, 300) {
                                local.push((ip, None, true));
                            }
                        }
                    }
                    unsafe {
                        let _ = IcmpCloseHandle(handle);
                    }
                    if !local.is_empty() {
                        found.lock().unwrap().extend(local);
                    }
                });
            }
        });

        let mut discovered = found.into_inner().unwrap();
        discovered.sort_by_key(|(ip, _, _)| *ip);

        let arp = arp_table();
        let mut devices: Vec<LanDevice> = Vec::new();
        for (ip, latency, smb_already) in discovered {
            let text = IpMath::to_string(ip);
            let hostname = reverse_name(ip);
            let mac = arp.get(&ip).cloned();
            let smb_available = smb_already || tcp_open(&text, 445, 600);
            let device = LanDevice {
                ip: text,
                hostname,
                mac,
                online: true,
                latency_ms: latency,
                smb_available,
                notes: if smb_available {
                    "SMB".into()
                } else {
                    String::new()
                },
                tcp_only: latency.is_none(),
            };
            if let Some(p) = progress {
                p(&device);
            }
            devices.push(device);
        }

        self.log.info(
            "discovery.scan",
            Some(network_cidr),
            Some(&format!("{} devices found", devices.len())),
        );
        Ok(devices)
    }

    fn ping(&self, host: &str, count: u32, timeout_ms: u64) -> PingResult {
        let total = count.clamp(1, 100);
        let mut result = PingResult {
            total,
            ..Default::default()
        };
        let Some(dest) = resolve_ipv4(host) else {
            return result;
        };
        let Ok(handle) = (unsafe { IcmpCreateFile() }) else {
            return result;
        };
        let mut latencies: Vec<f64> = Vec::new();
        for i in 0..total {
            if let Some(ms) = icmp_echo(handle, dest, timeout_ms) {
                result.success += 1;
                latencies.push(ms);
            }
            if i + 1 < total {
                std::thread::sleep(Duration::from_millis(150));
            }
        }
        unsafe {
            let _ = IcmpCloseHandle(handle);
        }
        if !latencies.is_empty() {
            result.min_ms = latencies.iter().cloned().fold(f64::INFINITY, f64::min);
            result.max_ms = latencies.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let avg = latencies.iter().sum::<f64>() / latencies.len() as f64;
            result.avg_ms = (avg * 10.0).round() / 10.0;
        }
        result
    }

    fn is_smb_port_open(&self, host: &str, timeout_ms: u64) -> bool {
        tcp_open(host, 445, timeout_ms)
    }
}

#[allow(dead_code)]
fn _unused(ptr: *const u8) -> String {
    unsafe { ipv4_from_bytes(ptr) }
}
