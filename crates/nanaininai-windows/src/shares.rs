//! SMB share management through NetAPI32 (`NetShareEnum`, `NetShareGetInfo`,
//! `NetShareAdd`, `NetShareSetInfo`, `NetShareDel`) and Windows security
//! descriptor / ACL APIs for share and NTFS permissions.

use std::ffi::c_void;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use nanaininai_core::abstractions::{OperationContext, ShareService};
use nanaininai_core::error::CoreResult;
use nanaininai_core::logging::LogSink;
use nanaininai_core::models::{
    CreateShareRequest, OperationResult, PermissionEntry, ShareInfo, ShareTestResult, ShareTestStep,
};
use nanaininai_core::network::StrictInput;
use nanaininai_services::platform::{guard_change, parse_unc_target};
use windows::core::BOOL;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::NetworkManagement::NetManagement::NetApiBufferFree;
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, GetNamedSecurityInfoW, SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    AddAccessAllowedAceEx, GetAce, GetAclInformation, GetLengthSid, GetSecurityDescriptorDacl,
    InitializeAcl, InitializeSecurityDescriptor, LookupAccountNameW, LookupAccountSidW,
    SetSecurityDescriptorDacl, ACCESS_ALLOWED_ACE, ACE_FLAGS, ACE_HEADER, ACE_REVISION, ACL,
    ACL_INFORMATION_CLASS, ACL_REVISION, ACL_SIZE_INFORMATION, DACL_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SID_NAME_USE,
};
use windows::Win32::Storage::FileSystem::{
    NetShareAdd, NetShareDel, NetShareEnum, NetShareGetInfo, NetShareSetInfo, SHARE_INFO_1,
    SHARE_INFO_2, SHARE_INFO_502, SHARE_TYPE, STYPE_DISKTREE, STYPE_SPECIAL,
};

use crate::common::{pwstr_to_string, wide};
use crate::elevation;

const MAX_PREFERRED_LENGTH: u32 = 0xFFFF_FFFF;
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
const ACCESS_DENIED_ACE_TYPE: u8 = 1;
const SECURITY_DESCRIPTOR_REVISION: u32 = 1;

// Share access masks as stored in share security descriptors.
const SHARE_ACCESS_READ: u32 = 0x0012_00A9;
const SHARE_ACCESS_CHANGE: u32 = 0x0013_01BF;
const SHARE_ACCESS_FULL: u32 = 0x001F_01FF;

// NTFS file access masks (.NET FileSystemRights values).
const FS_FULL_CONTROL: u32 = 0x001F_01FF;
const FS_MODIFY: u32 = 0x0003_01BF;
const FS_READ_AND_EXECUTE: u32 = 0x0002_00A9;
const FS_READ: u32 = 0x0002_0089;
const FS_WRITE: u32 = 0x0000_0116;
const FS_DELETE: u32 = 0x0001_0000;

fn acl_size_information_class() -> ACL_INFORMATION_CLASS {
    // AclSizeInformation = 2 in the ACL_INFORMATION_CLASS enumeration.
    ACL_INFORMATION_CLASS(2)
}

fn sid_to_name(sid: PSID) -> String {
    let mut name = [0u16; 256];
    let mut name_len = name.len() as u32;
    let mut domain = [0u16; 256];
    let mut domain_len = domain.len() as u32;
    let mut sid_use = SID_NAME_USE::default();
    let ok = unsafe {
        LookupAccountSidW(
            PCWSTR::null(),
            sid,
            Some(PWSTR(name.as_mut_ptr())),
            &mut name_len,
            Some(PWSTR(domain.as_mut_ptr())),
            &mut domain_len,
            &mut sid_use,
        )
    };
    if ok.is_ok() {
        let n = String::from_utf16_lossy(&name[..(name_len as usize).min(name.len())]);
        let d = String::from_utf16_lossy(&domain[..(domain_len as usize).min(domain.len())]);
        if d.is_empty() {
            n
        } else {
            format!("{d}\\{n}")
        }
    } else {
        let mut out = PWSTR::null();
        if unsafe { ConvertSidToStringSidW(sid, &mut out) }.is_ok() && !out.is_null() {
            let s = unsafe { out.to_string().unwrap_or_default() };
            unsafe {
                LocalFree(Some(HLOCAL(out.0 as *mut c_void)));
            }
            s
        } else {
            String::new()
        }
    }
}

fn lookup_account_sid_buffer(name: &str) -> Option<Vec<u8>> {
    let wide_name = wide(name);
    let mut sid_size: u32 = 64;
    let mut domain_size: u32 = 64;
    for _ in 0..5 {
        let mut sid_buf = vec![0u8; sid_size as usize];
        let mut domain_buf = vec![0u16; domain_size as usize];
        let mut sid_use = SID_NAME_USE::default();
        let ok = unsafe {
            LookupAccountNameW(
                PCWSTR::null(),
                PCWSTR(wide_name.as_ptr()),
                Some(PSID(sid_buf.as_mut_ptr() as *mut c_void)),
                &mut sid_size,
                Some(PWSTR(domain_buf.as_mut_ptr())),
                &mut domain_size,
                &mut sid_use,
            )
        };
        if ok.is_ok() {
            return Some(sid_buf);
        }
        if sid_size as usize <= sid_buf.len() && domain_size as usize <= domain_buf.len() {
            return None;
        }
    }
    None
}

/// Walks the ACEs of a DACL and calls `f(ace_type, access_mask, sid)`.
///
/// # Safety
/// `dacl` must be a valid ACL pointer.
unsafe fn walk_dacl(dacl: *mut ACL, mut f: impl FnMut(u8, u32, PSID)) {
    let mut info = ACL_SIZE_INFORMATION::default();
    if GetAclInformation(
        dacl,
        &mut info as *mut ACL_SIZE_INFORMATION as *mut c_void,
        std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32,
        acl_size_information_class(),
    )
    .is_err()
    {
        return;
    }
    for i in 0..info.AceCount {
        let mut pace: *mut c_void = std::ptr::null_mut();
        if GetAce(dacl, i, &mut pace).is_err() || pace.is_null() {
            continue;
        }
        let header = &*(pace as *const ACE_HEADER);
        let ace_type = header.AceType;
        if ace_type == ACCESS_ALLOWED_ACE_TYPE || ace_type == ACCESS_DENIED_ACE_TYPE {
            let ace = &*(pace as *const ACCESS_ALLOWED_ACE);
            let sid = PSID(&ace.SidStart as *const u32 as *mut c_void);
            f(ace_type, ace.Mask, sid);
        }
    }
}

fn share_rights(mask: u32) -> String {
    if mask & SHARE_ACCESS_FULL == SHARE_ACCESS_FULL {
        "Full".to_string()
    } else if mask & SHARE_ACCESS_CHANGE == SHARE_ACCESS_CHANGE {
        "Change".to_string()
    } else if mask & SHARE_ACCESS_READ == SHARE_ACCESS_READ {
        "Read".to_string()
    } else if mask & 0x2 != 0 || mask & 0x100 != 0 {
        "Change".to_string()
    } else {
        "Read".to_string()
    }
}

fn ntfs_rights(mask: u32) -> String {
    if mask & FS_FULL_CONTROL == FS_FULL_CONTROL {
        return "Full Control".to_string();
    }
    if mask & FS_MODIFY == FS_MODIFY {
        return "Modify".to_string();
    }
    if mask & FS_READ_AND_EXECUTE == FS_READ_AND_EXECUTE {
        return "Read & Execute".to_string();
    }
    let mut parts = Vec::new();
    if mask & FS_READ == FS_READ {
        parts.push("Read");
    }
    if mask & FS_WRITE == FS_WRITE {
        parts.push("Write");
    }
    if mask & FS_DELETE != 0 {
        parts.push("Delete");
    }
    if parts.is_empty() {
        format!("0x{mask:08X}")
    } else {
        parts.join(" + ")
    }
}

fn ace_type_label(ace_type: u8) -> String {
    if ace_type == ACCESS_DENIED_ACE_TYPE {
        "Deny".to_string()
    } else {
        "Allow".to_string()
    }
}

fn share_security_entries(sd: PSECURITY_DESCRIPTOR) -> Vec<PermissionEntry> {
    let mut entries = Vec::new();
    if sd.0.is_null() {
        return entries;
    }
    unsafe {
        let mut present = BOOL::default();
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut defaulted = BOOL::default();
        if GetSecurityDescriptorDacl(sd, &mut present, &mut dacl, &mut defaulted).is_err()
            || !present.as_bool()
            || dacl.is_null()
        {
            return entries;
        }
        walk_dacl(dacl, |ace_type, mask, sid| {
            entries.push(PermissionEntry {
                identity: sid_to_name(sid),
                rights: share_rights(mask),
                ace_type: ace_type_label(ace_type),
            });
        });
    }
    entries
}

fn ntfs_permissions(local_path: &str) -> Vec<PermissionEntry> {
    let mut entries = Vec::new();
    if local_path.is_empty() || !Path::new(local_path).exists() {
        return entries;
    }
    let wide_path = wide(local_path);
    unsafe {
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut sd = PSECURITY_DESCRIPTOR::default();
        let rc = GetNamedSecurityInfoW(
            PCWSTR(wide_path.as_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&mut dacl),
            None,
            &mut sd,
        );
        if rc.0 != 0 {
            return entries;
        }
        if !dacl.is_null() {
            walk_dacl(dacl, |ace_type, mask, sid| {
                entries.push(PermissionEntry {
                    identity: sid_to_name(sid),
                    rights: ntfs_rights(mask),
                    ace_type: ace_type_label(ace_type),
                });
            });
        }
        if !sd.0.is_null() {
            LocalFree(Some(HLOCAL(sd.0)));
        }
    }
    entries
}

fn fetch_share_detail(name: &str) -> Option<(String, String, Vec<PermissionEntry>)> {
    let wide_name = wide(name);
    unsafe {
        let mut buf: *mut u8 = std::ptr::null_mut();
        let rc = NetShareGetInfo(PCWSTR::null(), PCWSTR(wide_name.as_ptr()), 502, &mut buf);
        if rc != 0 || buf.is_null() {
            return None;
        }
        let info = &*(buf as *const SHARE_INFO_502);
        let path = pwstr_to_string(info.shi502_path);
        let remark = pwstr_to_string(info.shi502_remark);
        let perms = share_security_entries(info.shi502_security_descriptor);
        let _ = NetApiBufferFree(Some(buf as *const c_void));
        Some((path, remark, perms))
    }
}

fn tcp_connect(host: &str, port: u16, timeout: Duration) -> bool {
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

pub struct WinShares {
    #[allow(dead_code)]
    log: Arc<dyn LogSink>,
    #[allow(dead_code)]
    cache: Arc<crate::adapters::AdapterCache>,
}

impl WinShares {
    pub fn new(log: Arc<dyn LogSink>, cache: Arc<crate::adapters::AdapterCache>) -> Self {
        Self { log, cache }
    }

    fn list_shares_inner(&self) -> Vec<ShareInfo> {
        let mut list = Vec::new();
        unsafe {
            let mut buf: *mut u8 = std::ptr::null_mut();
            let mut entries_read: u32 = 0;
            let mut total_entries: u32 = 0;
            let mut resume: u32 = 0;
            let rc = NetShareEnum(
                PCWSTR::null(),
                1,
                &mut buf,
                MAX_PREFERRED_LENGTH,
                &mut entries_read,
                &mut total_entries,
                Some(&mut resume),
            );
            if (rc != 0 && rc != 234) || buf.is_null() {
                return list;
            }
            let names: Vec<(String, String)> = (0..entries_read)
                .map(|i| {
                    let info = &*(buf as *const SHARE_INFO_1).add(i as usize);
                    let name = pwstr_to_string(info.shi1_netname);
                    let remark = pwstr_to_string(info.shi1_remark);
                    let share_type = info.shi1_type;
                    (name, remark, share_type)
                })
                .filter(|(name, _, share_type)| {
                    share_type.0 == STYPE_DISKTREE.0
                        && (share_type.0 & STYPE_SPECIAL.0) == 0
                        && !name.ends_with('$')
                        && !name.is_empty()
                })
                .map(|(n, r, _)| (n, r))
                .collect();
            let _ = NetApiBufferFree(Some(buf as *const c_void));

            for (name, remark) in names {
                let (path, detail_remark, share_permissions) =
                    fetch_share_detail(&name).unwrap_or_default();
                list.push(ShareInfo {
                    name,
                    local_path: path,
                    description: if detail_remark.is_empty() {
                        remark
                    } else {
                        detail_remark
                    },
                    share_permissions,
                    ntfs_permissions: Vec::new(),
                });
            }
            for share in list.iter_mut() {
                share.ntfs_permissions = ntfs_permissions(&share.local_path);
            }
        }
        list
    }
}

impl ShareService for WinShares {
    fn list_shares(&self) -> CoreResult<Vec<ShareInfo>> {
        Ok(self.list_shares_inner())
    }

    fn get_share(&self, name: &str) -> CoreResult<Option<ShareInfo>> {
        Ok(self
            .list_shares_inner()
            .into_iter()
            .find(|s| s.name.eq_ignore_ascii_case(name)))
    }

    fn create_share(
        &self,
        request: &CreateShareRequest,
        ctx: &OperationContext,
    ) -> OperationResult {
        if !StrictInput::is_valid_share_name(&request.share_name) {
            return OperationResult::fail(
                format!("Share name '{}' is invalid.", request.share_name),
                Some("Use 1-80 characters: letters, digits, dot, underscore or hyphen.".into()),
                None,
            );
        }
        if !StrictInput::is_valid_local_path(&request.local_path) {
            return OperationResult::fail(
                format!(
                    "Folder path '{}' is not a valid local NTFS path.",
                    request.local_path
                ),
                Some("Example: D:\\SchoolShare".into()),
                None,
            );
        }
        let access = match request.access_level.as_str() {
            "Read" => "Read",
            "Change" => "Change",
            "Full" => "Full",
            _ => "",
        };
        if access.is_empty() {
            return OperationResult::fail(
                format!(
                    "Access level '{}' is not valid. Expected Read, Change or Full.",
                    request.access_level
                ),
                None,
                None,
            );
        }
        let mut identities: Vec<String> = Vec::new();
        for id in &request.allowed_identities {
            if !StrictInput::is_valid_identity(id) {
                return OperationResult::fail(
                    format!("Account '{id}' contains characters that are not allowed."),
                    None,
                    None,
                );
            }
            identities.push(id.clone());
        }
        if identities.is_empty() {
            identities.push("Authenticated Users".into());
        }
        if access == "Full"
            && identities
                .iter()
                .any(|i| i.eq_ignore_ascii_case("Everyone"))
        {
            return OperationResult::fail(
                "Refusing to grant Everyone Full Control.",
                Some("Restrict the access level or the account list first.".into()),
                None,
            );
        }

        if ctx.dry_run {
            return OperationResult::dry_run_ok(format!(
                "1. Create SMB share '{}' pointing to '{}'\n2. Grant {access} share access to {}\n3. Remove the default 'Everyone: Read' grant\nNote: NTFS permissions of the folder are not modified automatically - check them in the Sharing section.",
                request.share_name,
                request.local_path,
                identities.join(", ")
            ));
        }
        if let Some(stop) = guard_change(ctx, elevation::is_admin(), "create a share", None) {
            return stop;
        }
        if !Path::new(&request.local_path).is_dir() {
            return OperationResult::fail(
                format!("Folder '{}' does not exist.", request.local_path),
                Some("Create the folder first, then share it.".into()),
                None,
            );
        }

        // Build SID buffers for the allowed identities.
        let mut sid_buffers: Vec<Vec<u8>> = Vec::new();
        for id in &identities {
            match lookup_account_sid_buffer(id) {
                Some(buf) => sid_buffers.push(buf),
                None => {
                    return OperationResult::fail(
                        format!("Could not resolve account '{id}'."),
                        Some("Check the account name. Use names such as 'Authenticated Users' or 'DOMAIN\\user'.".into()),
                        None,
                    );
                }
            }
        }

        let access_mask = match access {
            "Full" => SHARE_ACCESS_FULL,
            "Change" => SHARE_ACCESS_CHANGE,
            _ => SHARE_ACCESS_READ,
        };

        let netname = wide(&request.share_name);
        let remark = wide(&request.description);
        let path = wide(&request.local_path);
        let mut sid_size_total: usize = 0;
        for buf in sid_buffers.iter_mut() {
            sid_size_total +=
                unsafe { GetLengthSid(PSID(buf.as_mut_ptr() as *mut c_void)) } as usize;
        }

        let sd_result: Result<(), String> = (|| -> Result<(), String> {
            unsafe {
                // Build security descriptor + DACL in aligned buffers.
                let acl_bytes =
                    64 + sid_buffers.len() * (16 + sid_size_total / sid_buffers.len().max(1));
                let mut acl_buf: Vec<u32> = vec![0u32; (acl_bytes / 4).max(32)];
                let acl_ptr = acl_buf.as_mut_ptr() as *mut ACL;
                let acl_len = (acl_buf.len() * 4) as u32;
                InitializeAcl(acl_ptr, acl_len, ACL_REVISION).map_err(|e| e.message())?;
                for buf in sid_buffers.iter_mut() {
                    let sid = PSID(buf.as_mut_ptr() as *mut c_void);
                    AddAccessAllowedAceEx(acl_ptr, ACL_REVISION, ACE_FLAGS(0), access_mask, sid)
                        .map_err(|e| e.message())?;
                }
                let mut sd_buf: Vec<u64> = vec![0u64; 8];
                let sd_ptr = PSECURITY_DESCRIPTOR(sd_buf.as_mut_ptr() as *mut c_void);
                InitializeSecurityDescriptor(sd_ptr, SECURITY_DESCRIPTOR_REVISION)
                    .map_err(|e| e.message())?;
                SetSecurityDescriptorDacl(sd_ptr, true, Some(acl_ptr as *const ACL), false)
                    .map_err(|e| e.message())?;

                let info2 = SHARE_INFO_2 {
                    shi2_netname: PWSTR(netname.as_ptr() as *mut u16),
                    shi2_type: SHARE_TYPE(STYPE_DISKTREE.0),
                    shi2_remark: PWSTR(remark.as_ptr() as *mut u16),
                    shi2_permissions: Default::default(),
                    shi2_max_uses: 0xFFFF_FFFF,
                    shi2_current_uses: 0,
                    shi2_path: PWSTR(path.as_ptr() as *mut u16),
                    shi2_passwd: PWSTR::null(),
                };
                let rc = NetShareAdd(
                    PCWSTR::null(),
                    2,
                    &info2 as *const SHARE_INFO_2 as *const u8,
                    None,
                );
                if rc != 0 {
                    return Err(format!("NetShareAdd returned error {rc}."));
                }

                // Replace the default 'Everyone: Read' share ACL with our DACL.
                let info502 = SHARE_INFO_502 {
                    shi502_netname: PWSTR(netname.as_ptr() as *mut u16),
                    shi502_type: SHARE_TYPE(STYPE_DISKTREE.0),
                    shi502_remark: PWSTR(remark.as_ptr() as *mut u16),
                    shi502_permissions: Default::default(),
                    shi502_max_uses: 0xFFFF_FFFF,
                    shi502_current_uses: 0,
                    shi502_path: PWSTR(path.as_ptr() as *mut u16),
                    shi502_passwd: PWSTR::null(),
                    shi502_reserved: 0,
                    shi502_security_descriptor: sd_ptr,
                };
                let rc = NetShareSetInfo(
                    PCWSTR::null(),
                    PCWSTR(netname.as_ptr()),
                    502,
                    &info502 as *const SHARE_INFO_502 as *const u8,
                    None,
                );
                if rc != 0 {
                    // Roll back the share so no default-ACL share is left behind.
                    let _ = NetShareDel(PCWSTR::null(), PCWSTR(netname.as_ptr()), Some(0));
                    return Err(format!("NetShareSetInfo returned error {rc}."));
                }
                Ok(())
            }
        })();

        match sd_result {
            Ok(()) => {
                self.log.success(
                    "share.create",
                    Some(&request.share_name),
                    Some(&format!(
                        "path={} access={access} identities={} confirmed={}",
                        request.local_path,
                        identities.join(","),
                        ctx.user_confirmed
                    )),
                );
                let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "localhost".into());
                OperationResult::ok(
                    "Share created.",
                    Some(format!(
                        "Local Path:\n{}\n\nNetwork Path:\n\\\\{host}\\{}\n\nShare Name:\n{}\n\nAccess: {access} for {}",
                        request.local_path,
                        request.share_name,
                        request.share_name,
                        identities.join(", ")
                    )),
                )
            }
            Err(e) => {
                self.log
                    .error("share.create", Some(&request.share_name), Some(&e));
                OperationResult::fail(
                    format!("Could not create share '{}'.", request.share_name),
                    Some(format!(
                        "Possible causes:\n- A share with this name already exists\n- Nanaininai is not running as Administrator\n- The Server service is not running\n\nTechnical details:\n{e}"
                    )),
                    None,
                )
            }
        }
    }

    fn remove_share(&self, share_name: &str, ctx: &OperationContext) -> OperationResult {
        if !StrictInput::is_valid_share_name(share_name) {
            return OperationResult::fail(
                format!("Share name '{share_name}' is invalid."),
                None,
                None,
            );
        }
        if ctx.dry_run {
            return OperationResult::dry_run_ok(format!(
                "1. Remove SMB share '{share_name}' (the folder on disk is NOT deleted)."
            ));
        }
        if let Some(stop) = guard_change(ctx, elevation::is_admin(), "remove a share", None) {
            return stop;
        }
        let wide_name = wide(share_name);
        let rc = unsafe { NetShareDel(PCWSTR::null(), PCWSTR(wide_name.as_ptr()), Some(0)) };
        if rc == 0 {
            self.log.success(
                "share.remove",
                Some(share_name),
                Some(&format!("confirmed={}", ctx.user_confirmed)),
            );
            OperationResult::ok(
                format!("Share '{share_name}' removed. The folder on disk was not deleted."),
                None,
            )
        } else {
            self.log.error(
                "share.remove",
                Some(share_name),
                Some(&format!("NetShareDel error {rc}")),
            );
            OperationResult::fail(
                format!("Could not remove share '{share_name}'."),
                Some(format!("NetShareDel returned error {rc}.")),
                Some(rc as i32),
            )
        }
    }

    fn test_share(&self, target: &str, test_write: bool) -> ShareTestResult {
        let mut result = ShareTestResult {
            target: target.to_string(),
            ..Default::default()
        };
        let (host, share, unc) = match parse_unc_target(target) {
            Ok(v) => v,
            Err(reason) => {
                result.steps.push(ShareTestStep {
                    name: "Path validation".into(),
                    passed: false,
                    detail: reason.clone(),
                });
                result.reason = reason;
                return result;
            }
        };

        // 1. Host reachable on TCP 445 (ICMP may be blocked).
        let tcp_ok = tcp_connect(&host, 445, Duration::from_millis(1500));
        result.steps.push(ShareTestStep {
            name: "Host reachable (SMB port 445)".into(),
            passed: tcp_ok,
            detail: if tcp_ok {
                "connected".into()
            } else {
                "no response on port 445".into()
            },
        });
        if !tcp_ok {
            result.reason = format!(
                "The host did not answer on port 445. Possible causes:\n- The computer is offline\n- 'Server' service not running on {host}\n- Firewall rule 'File and Printer Sharing (SMB-In)' disabled on {host}"
            );
            return result;
        }

        // 2. Share existence / read via the UNC path (Windows authentication).
        match std::fs::read_dir(&unc) {
            Ok(mut entries) => {
                let non_empty = entries.next().is_some();
                result.steps.push(ShareTestStep {
                    name: "Share exists and is readable".into(),
                    passed: true,
                    detail: if non_empty {
                        "entries listed".into()
                    } else {
                        "share exists but is empty".into()
                    },
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                result.steps.push(ShareTestStep {
                    name: "Share exists and is readable".into(),
                    passed: false,
                    detail: "access denied".into(),
                });
                result.reason = "Authentication succeeded but access was denied.\nPossible causes:\n- Share permissions do not include your account\n- NTFS permissions deny read access to the folder\n- You may be connecting as a guest with no share access".into();
                return result;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                result.steps.push(ShareTestStep {
                    name: "Share exists".into(),
                    passed: false,
                    detail: "share not found".into(),
                });
                result.reason = format!(
                    "Share '{share}' was not found on {host}.\nPossible causes:\n- Share name misspelled\n- Share removed on {host}"
                );
                return result;
            }
            Err(e) => {
                result.steps.push(ShareTestStep {
                    name: "Share reachable".into(),
                    passed: false,
                    detail: e.to_string(),
                });
                result.reason = format!(
                    "Network error while opening the share.\nPossible causes:\n- SMB signing or authentication policy mismatch\n- Server offline mid-test\n\nTechnical details:\n{e}"
                );
                return result;
            }
        }

        // 3. Write test (only when requested).
        if test_write {
            let probe = format!(
                r"{}\nanaininai-probe-{}.tmp",
                unc.trim_end_matches('\\'),
                std::process::id()
            );
            match std::fs::write(&probe, b"nanaininai write probe") {
                Ok(()) => {
                    let _ = std::fs::remove_file(&probe);
                    result.steps.push(ShareTestStep {
                        name: "Write access".into(),
                        passed: true,
                        detail: "probe file created and removed".into(),
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    result.steps.push(ShareTestStep {
                        name: "Write access".into(),
                        passed: false,
                        detail: "denied".into(),
                    });
                    result.reason = "NTFS or share permissions deny write access.\nThis is expected for a Read-only share; grant Change rights if write is required.".into();
                }
                Err(e) => {
                    result.steps.push(ShareTestStep {
                        name: "Write access".into(),
                        passed: false,
                        detail: e.to_string(),
                    });
                    result.reason = format!("Write test failed: {e}");
                }
            }
        }

        result.success = result.steps.iter().all(|s| s.passed);
        result
    }
}

#[allow(dead_code)]
fn _ace_revision(_: ACE_REVISION) {}
