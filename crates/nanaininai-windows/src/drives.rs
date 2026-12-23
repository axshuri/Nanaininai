//! Mapped network drives through the `WNet*` APIs in mpr.dll.

use std::sync::Arc;

use nanaininai_core::abstractions::{CredentialSet, DriveMappingService, OperationContext};
use nanaininai_core::error::CoreResult;
use nanaininai_core::logging::LogSink;
use nanaininai_core::models::{DriveMapping, OperationResult};
use nanaininai_core::network::StrictInput;
use nanaininai_services::platform::guard_change;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::NetworkManagement::WNet::{
    WNetAddConnection2W, WNetCancelConnection2W, WNetCloseEnum, WNetEnumResourceW, WNetOpenEnumW,
    CONNECT_UPDATE_PROFILE, NETRESOURCEW, NET_CONNECT_FLAGS, NET_RESOURCE_SCOPE, RESOURCETYPE_DISK,
    RESOURCE_CONNECTED, WNET_OPEN_ENUM_USAGE,
};

use crate::common::{pwstr_to_string, wide};

const ERROR_SUCCESS: u32 = 0;
const ERROR_MORE_DATA: u32 = 234;
const ERROR_NO_MORE_ITEMS: u32 = 259;

fn humanize(code: u32) -> String {
    match code {
        53 => "The network path was not found - check connectivity and the Server service."
            .to_string(),
        67 => {
            "The network name cannot be found - check the share name and that the server is online."
                .to_string()
        }
        85 => "The local device name is already in use.".to_string(),
        86 => "The network password was wrong.".to_string(),
        1219 => "Multiple connections to the same server with different accounts are not allowed."
            .to_string(),
        1223 => "The operation was canceled.".to_string(),
        1326 => "Authentication failed: wrong user name or password.".to_string(),
        1222 => "The network is unreachable.".to_string(),
        _ => String::new(),
    }
}

pub struct WinDrives {
    log: Arc<dyn LogSink>,
}

impl WinDrives {
    pub fn new(log: Arc<dyn LogSink>) -> Self {
        Self { log }
    }
}

impl DriveMappingService for WinDrives {
    fn list_mapped_drives(&self) -> CoreResult<Vec<DriveMapping>> {
        let mut list: Vec<DriveMapping> = Vec::new();
        unsafe {
            let mut handle = windows::Win32::Foundation::HANDLE::default();
            let rc = WNetOpenEnumW(
                RESOURCE_CONNECTED,
                RESOURCETYPE_DISK,
                WNET_OPEN_ENUM_USAGE(0),
                None,
                &mut handle,
            );
            if rc.0 == 0 {
                let mut buffer: Vec<u64> = vec![0u64; 2048]; // 16 KiB
                loop {
                    let mut count: u32 = 0;
                    let mut size: u32 = (buffer.len() * 8) as u32;
                    let rc = WNetEnumResourceW(
                        handle,
                        &mut count,
                        buffer.as_mut_ptr() as *mut core::ffi::c_void,
                        &mut size,
                    );
                    if rc.0 == ERROR_NO_MORE_ITEMS || count == 0 {
                        break;
                    }
                    if rc.0 != 0 && rc.0 != ERROR_MORE_DATA {
                        break;
                    }
                    let items = buffer.as_ptr() as *const NETRESOURCEW;
                    for i in 0..count as usize {
                        let item = &*items.add(i);
                        let local = pwstr_to_string(item.lpLocalName);
                        let remote = pwstr_to_string(item.lpRemoteName);
                        if local.is_empty() || remote.is_empty() {
                            continue;
                        }
                        list.push(DriveMapping {
                            letter: local.to_uppercase(),
                            remote_path: remote,
                            persistent: true,
                            status: "OK".to_string(),
                        });
                    }
                    if rc.0 != ERROR_MORE_DATA {
                        break;
                    }
                }
                let _ = WNetCloseEnum(handle);
            } else {
                // Fallback: query each drive letter directly.
                for letter in b'A'..=b'Z' {
                    let unit = format!("{}:", letter as char);
                    let wide_unit = wide(&unit);
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    let rc = wnet_get_connection_fallback(&wide_unit, &mut buf, &mut len);
                    if rc == ERROR_SUCCESS {
                        let remote =
                            String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)]);
                        list.push(DriveMapping {
                            letter: unit,
                            remote_path: remote,
                            persistent: true,
                            status: "OK".to_string(),
                        });
                    }
                }
            }
        }
        list.sort_by(|a, b| a.letter.cmp(&b.letter));
        Ok(list)
    }

    fn map_drive(
        &self,
        letter: &str,
        remote_path: &str,
        persistent: bool,
        credentials: Option<&CredentialSet>,
        ctx: &OperationContext,
    ) -> OperationResult {
        if !StrictInput::is_valid_drive_letter(letter) {
            return OperationResult::fail(
                format!("'{letter}' is not a valid drive letter. Expected e.g. Z:"),
                None,
                None,
            );
        }
        if !StrictInput::is_valid_unc_path(remote_path) {
            return OperationResult::fail(
                format!("'{remote_path}' is not a valid network path."),
                Some("Expected \\\\server\\share.".into()),
                None,
            );
        }
        let upper = letter.to_uppercase();
        if ctx.dry_run {
            let mut details = format!(
                "1. Map {upper} to {remote_path}\n2. Persistent: {}",
                if persistent {
                    "YES (reconnect at sign-in)"
                } else {
                    "no"
                }
            );
            details.push_str(match credentials {
                None => "\n3. Use current Windows credentials",
                Some(_) => "\n3. Use the alternate credentials provided interactively",
            });
            return OperationResult::dry_run_ok(details);
        }
        if let Some(stop) = guard_change(ctx, true, "map a network drive", None) {
            return stop;
        }

        let wide_local = wide(&upper);
        let wide_remote = wide(remote_path);
        let wide_user: Vec<u16> = credentials.map(|c| wide(&c.user_name)).unwrap_or_default();
        let wide_password: Vec<u16> = credentials
            .map(|c| {
                let text = String::from_utf8_lossy(&c.password).to_string();
                wide(&text)
            })
            .unwrap_or_default();

        let resource = NETRESOURCEW {
            dwScope: NET_RESOURCE_SCOPE(0),
            dwType: RESOURCETYPE_DISK,
            dwDisplayType: 0,
            dwUsage: 0,
            lpLocalName: PWSTR(wide_local.as_ptr() as *mut u16),
            lpRemoteName: PWSTR(wide_remote.as_ptr() as *mut u16),
            lpComment: PWSTR::null(),
            lpProvider: PWSTR::null(),
        };

        let password = if wide_password.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(wide_password.as_ptr())
        };
        let username = if wide_user.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(wide_user.as_ptr())
        };
        let flags = if persistent {
            CONNECT_UPDATE_PROFILE
        } else {
            NET_CONNECT_FLAGS(0)
        };

        let rc = unsafe { WNetAddConnection2W(&resource, password, username, flags) };
        let code = rc.0;
        match code {
            0 => {
                self.log.success(
                    "drive.map",
                    Some(&upper),
                    Some(&format!("{remote_path} persistent={persistent}")),
                );
                OperationResult::ok(
                    "Drive mapped.",
                    Some(format!(
                        "{upper} -> {remote_path}\n\nPersistent:\n{}",
                        if persistent { "YES" } else { "no" }
                    )),
                )
            }
            85 => OperationResult::fail(
                format!("Drive {upper} is already in use."),
                Some("Disconnect it first (Drives section) or choose another letter.".into()),
                Some(85),
            ),
            67 => OperationResult::fail(
                format!("The network path {remote_path} was not found."),
                Some("Possible causes:\n- Share name misspelled\n- Share does not exist on the server\n- Server offline".into()),
                Some(67),
            ),
            1326 | 5 => OperationResult::fail(
                "Authentication failed.",
                Some("Possible causes:\n- Wrong username or password\n- The account has no share permission\n- The server rejects this account".into()),
                Some(code as i32),
            ),
            1222 => OperationResult::fail(
                "The network is unreachable.",
                Some("Possible causes:\n- Cable unplugged\n- Wrong IP configuration\n- Target computer offline".into()),
                Some(1222),
            ),
            _ => {
                let hint = humanize(code);
                let details = if hint.is_empty() {
                    format!("Windows returned error {code}.")
                } else {
                    format!("Windows returned error {code}. {hint}")
                };
                OperationResult::fail(format!("Mapping failed (code {code})."), Some(details), Some(code as i32))
            }
        }
    }

    fn unmap_drive(&self, letter: &str, ctx: &OperationContext) -> OperationResult {
        if !StrictInput::is_valid_drive_letter(letter) {
            return OperationResult::fail(
                format!("'{letter}' is not a valid drive letter."),
                None,
                None,
            );
        }
        let upper = letter.to_uppercase();
        if ctx.dry_run {
            return OperationResult::dry_run_ok(format!("1. Disconnect drive {upper}."));
        }
        if let Some(stop) = guard_change(ctx, true, "disconnect a network drive", None) {
            return stop;
        }
        let wide_letter = wide(&upper);
        let rc = unsafe {
            WNetCancelConnection2W(PCWSTR(wide_letter.as_ptr()), CONNECT_UPDATE_PROFILE, true)
        };
        let code = rc.0;
        if code == 0 {
            self.log
                .success("drive.unmap", Some(&upper), Some("disconnected"));
            OperationResult::ok(format!("Drive {upper} disconnected."), None)
        } else {
            let hint = humanize(code);
            let details = if hint.is_empty() {
                format!("Windows returned error {code}.")
            } else {
                format!("{hint} (code {code})")
            };
            OperationResult::fail(
                format!("Could not disconnect {upper}."),
                Some(details),
                Some(code as i32),
            )
        }
    }
}

/// Direct fallback used when the WNet enumeration fails.
fn wnet_get_connection_fallback(local: &[u16], buf: &mut [u16], len: &mut u32) -> u32 {
    use windows::Win32::NetworkManagement::WNet::WNetGetConnectionW;
    unsafe { WNetGetConnectionW(PCWSTR(local.as_ptr()), Some(PWSTR(buf.as_mut_ptr())), len).0 }
}
