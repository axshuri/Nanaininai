//! SMB status and file-sharing enablement through the Service Control Manager
//! and documented SMB server registry parameters.

use std::sync::Arc;

use nanaininai_core::abstractions::{OperationContext, SmbService};
use nanaininai_core::logging::LogSink;
use nanaininai_core::models::{OperationResult, SmbStatus};
use nanaininai_services::platform::guard_change;
use windows::core::PCWSTR;
use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, StartServiceW, SC_HANDLE,
    SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START,
    SERVICE_START_PENDING, SERVICE_STATUS,
};

use crate::common::{reg_read_u32, reg_write_u32, wide};
use crate::elevation;

const LANMAN_SERVER_PARAMS: &str = r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters";
const LANMAN_SERVER_KEY: &str = r"SYSTEM\CurrentControlSet\Services\LanmanServer";

fn service_running(service_name: &str) -> bool {
    unsafe {
        let Ok(scm) = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) else {
            return false;
        };
        let wide_name = wide(service_name);
        let ok = match OpenServiceW(scm, PCWSTR(wide_name.as_ptr()), SERVICE_QUERY_STATUS) {
            Ok(svc) => {
                let mut status = SERVICE_STATUS::default();
                let running = QueryServiceStatus(svc, &mut status).is_ok()
                    && (status.dwCurrentState == SERVICE_RUNNING
                        || status.dwCurrentState == SERVICE_START_PENDING);
                let _ = CloseServiceHandle(svc);
                running
            }
            Err(_) => false,
        };
        let _ = CloseServiceHandle(scm);
        ok
    }
}

fn start_automatic_service(service_name: &str) -> Result<(), String> {
    unsafe {
        let scm =
            OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT).map_err(|e| {
                format!(
                    "Could not open the Service Control Manager: {}",
                    e.message()
                )
            })?;
        let wide_name = wide(service_name);
        let result = (|| -> Result<(), String> {
            let svc: SC_HANDLE = OpenServiceW(
                scm,
                PCWSTR(wide_name.as_ptr()),
                SERVICE_START | SERVICE_QUERY_STATUS,
            )
            .map_err(|e| format!("Could not open service '{service_name}': {}", e.message()))?;
            let inner = (|| -> Result<(), String> {
                let mut status = SERVICE_STATUS::default();
                QueryServiceStatus(svc, &mut status).map_err(|e| {
                    format!("Could not query service '{service_name}': {}", e.message())
                })?;
                if status.dwCurrentState != SERVICE_RUNNING
                    && status.dwCurrentState != SERVICE_START_PENDING
                {
                    StartServiceW(svc, None).map_err(|e| {
                        format!("Could not start service '{service_name}': {}", e.message())
                    })?;
                }
                Ok(())
            })();
            let _ = CloseServiceHandle(svc);
            inner
        })();
        let _ = CloseServiceHandle(scm);
        result
    }
}

pub struct WinSmb {
    log: Arc<dyn LogSink>,
}

impl WinSmb {
    pub fn new(log: Arc<dyn LogSink>) -> Self {
        Self { log }
    }
}

impl SmbService for WinSmb {
    fn status(&self) -> SmbStatus {
        let client_running = service_running("LanmanWorkstation");
        let server_running = service_running("LanmanServer");
        // SMB1 defaults to disabled on modern Windows; SMB2 defaults to enabled.
        let smb1_supported = reg_read_u32(LANMAN_SERVER_PARAMS, "SMB1")
            .map(|v| v != 0)
            .unwrap_or(false);
        let smb2_enabled = reg_read_u32(LANMAN_SERVER_PARAMS, "SMB2")
            .map(|v| v != 0)
            .unwrap_or(true);
        let mut s = SmbStatus {
            client_running,
            server_running,
            file_sharing_enabled: Some(server_running && smb2_enabled),
            network_discovery_enabled: Some(
                service_running("FDResPub") && service_running("SSDPSRV"),
            ),
            smb1_supported,
            detail: String::new(),
        };
        if !smb2_enabled {
            s.detail = "The SMB2 protocol is disabled in the server configuration.".to_string();
        } else if !s.smb1_supported {
            s.detail = "SMB1 is disabled (recommended).".to_string();
        }
        s
    }

    fn enable_file_sharing(&self, ctx: &OperationContext) -> OperationResult {
        if ctx.dry_run {
            return OperationResult::dry_run_ok(
                "1. Start the 'Server' (LanmanServer) service and set it to automatic\n2. Enable SMB2 protocol (SMB1 stays disabled)\n3. Enable the 'File and Printer Sharing' firewall rules"
                    .to_string(),
            );
        }
        if let Some(stop) = guard_change(ctx, elevation::is_admin(), "enable file sharing", None) {
            return stop;
        }

        // Start the Server service and set its startup type to Automatic.
        let service_result = start_automatic_service("LanmanServer");
        if let Err(e) = service_result {
            self.log
                .error("smb.enableSharing", Some("LanmanServer"), Some(&e));
            return OperationResult::fail(
                "Could not enable file sharing.",
                Some(format!(
                    "Possible causes:\n- Nanaininai is not running as Administrator\n- Domain policy controls the SMB configuration\n\nTechnical details:\n{e}"
                )),
                None,
            );
        }
        // Service startup type: Automatic = 2 (HKLM\SYSTEM\CurrentControlSet\Services\LanmanServer\Start).
        if let Err(e) = reg_write_u32(LANMAN_SERVER_KEY, "Start", 2) {
            self.log
                .warn("smb.enableSharing.startup", Some("LanmanServer"), Some(&e));
        }

        // Enable SMB2, keep SMB1 disabled. Never enable SMB1.
        let smb2 = reg_write_u32(LANMAN_SERVER_PARAMS, "SMB2", 1);
        let smb1 = reg_write_u32(LANMAN_SERVER_PARAMS, "SMB1", 0);
        if let Err(e) = smb2 {
            self.log
                .error("smb.enableSharing", Some("LanmanServer"), Some(&e));
            return OperationResult::fail(
                "Could not enable file sharing.",
                Some(format!(
                    "Possible causes:\n- Nanaininai is not running as Administrator\n- Domain policy controls the SMB configuration\n\nTechnical details:\n{e}"
                )),
                None,
            );
        }
        if let Err(e) = smb1 {
            self.log
                .warn("smb.enableSharing.smb1", Some("LanmanServer"), Some(&e));
        }

        self.log.success(
            "smb.enableSharing",
            Some("LanmanServer"),
            Some(&format!(
                "SMB2 enabled, SMB1 disabled, confirmed={}",
                ctx.user_confirmed
            )),
        );
        OperationResult::ok(
            "File sharing enabled (SMB2 on, SMB1 off). Firewall rules may still need to be enabled in the Firewall section.",
            None,
        )
    }
}
