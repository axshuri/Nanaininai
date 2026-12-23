//! Native Windows implementation of the Nanaininai platform abstractions.
//!
//! Everything in this crate is behind `cfg(windows)`. It talks to Windows
//! directly through the official `windows` crate (windows-rs):
//!
//! - IP Helper API for adapter, address, gateway, DNS, ARP and ICMP data
//! - Network List Manager COM interfaces for network profile category
//! - Windows Firewall COM interfaces (`INetFwPolicy2`, `INetFwRules`, `INetFwRule`)
//! - NetAPI32 (`NetShareEnum`, `NetShareGetInfo`, `NetShareAdd`, `NetShareDel`,
//!   `NetShareSetInfo`, `NetGetJoinInformation`) for SMB shares and workgroup
//! - Windows security descriptor / ACL APIs for share and NTFS permissions
//! - `WNet*` APIs in mpr.dll for mapped drives
//! - `GetComputerNameExW` / `SetComputerNameExW` for computer identity
//! - Service Control Manager and registry APIs for SMB services and SMB1/SMB2
//! - `IcmpSendEcho` and WinSock (`GetNameInfoW`) for discovery
//!
//! ## Documented fallback
//!
//! Persistent IPv4 address / DHCP assignment has no supported public Win32
//! API that is bound by windows-rs (the classic `INetCfg` COM setup API is not
//! available in the bindings, and `AddIPAddress` only creates temporary
//! addresses). For that single operation `apply_ip_config` invokes `netsh.exe`
//! directly (never through a shell) with strictly validated arguments. DNS
//! servers are configured with the native `SetInterfaceDnsSettings` API with a
//! `netsh` fallback. No other operation uses external executables.

#[cfg(windows)]
mod adapters;
#[cfg(windows)]
mod common;
#[cfg(windows)]
mod discovery;
#[cfg(windows)]
mod drives;
#[cfg(windows)]
mod elevation;
#[cfg(windows)]
mod firewall;
#[cfg(windows)]
mod network_config;
#[cfg(windows)]
mod shares;
#[cfg(windows)]
mod smb;

#[cfg(windows)]
pub use elevation::{
    is_admin, restart_as_admin, show_elevation_dialog, show_info_dialog, ElevationChoice,
};

#[cfg(windows)]
mod platform {
    use std::sync::Arc;

    use nanaininai_core::logging::LogSink;
    use nanaininai_services::PlatformBundle;

    use crate::adapters::{AdapterCache, WinSystem};
    use crate::discovery::WinDiscovery;
    use crate::drives::WinDrives;
    use crate::elevation::WinElevation;
    use crate::firewall::WinFirewall;
    use crate::network_config::WinNetwork;
    use crate::shares::WinShares;
    use crate::smb::WinSmb;

    /// Native Windows platform bundle.
    pub struct WindowsPlatform;

    impl WindowsPlatform {
        /// Builds all native platform services around a shared logger.
        pub fn bundle(log: Arc<dyn LogSink>) -> PlatformBundle {
            let cache = Arc::new(AdapterCache::new());
            let system = WinSystem::new(log.clone(), cache.clone());
            PlatformBundle {
                name: "windows-native".into(),
                system_info: Arc::new(system.clone()),
                network_config: Arc::new(WinNetwork::new(log.clone(), cache.clone())),
                discovery: Arc::new(WinDiscovery::new(log.clone())),
                firewall: Arc::new(WinFirewall::new(log.clone())),
                smb: Arc::new(WinSmb::new(log.clone())),
                shares: Arc::new(WinShares::new(log.clone(), cache)),
                drives: Arc::new(WinDrives::new(log)),
                elevation: Arc::new(WinElevation),
            }
        }
    }
}

#[cfg(windows)]
pub use platform::WindowsPlatform;
