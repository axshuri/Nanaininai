//! Shared Win32 helpers: wide strings, registry, COM lifetime, process runner.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE,
    KEY_READ, KEY_SET_VALUE, KEY_WOW64_64KEY, REG_DWORD, REG_VALUE_TYPE,
};

/// Converts a Rust string to a NUL-terminated UTF-16 buffer.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Reads a NUL-terminated UTF-16 string from a `PWSTR`.
///
/// # Safety
/// `p` must be null or point to a valid NUL-terminated UTF-16 string.
pub unsafe fn pwstr_to_string(p: PWSTR) -> String {
    if p.is_null() {
        String::new()
    } else {
        p.to_string().unwrap_or_default()
    }
}

/// RAII guard that initialises COM on the current thread when needed.
pub struct ComGuard {
    uninit: bool,
}

impl ComGuard {
    pub fn new() -> Self {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            // S_OK / S_FALSE => we must call CoUninitialize.
            // RPC_E_CHANGED_MODE => COM already initialized; do not uninitialize.
            let uninit = hr.is_ok();
            Self { uninit }
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.uninit {
            unsafe { CoUninitialize() };
        }
    }
}

impl Default for ComGuard {
    fn default() -> Self {
        Self::new()
    }
}

fn open_hklm(
    subkey: &str,
    access: windows::Win32::System::Registry::REG_SAM_FLAGS,
) -> Option<HKEY> {
    let sub = wide(subkey);
    let mut key = HKEY::default();
    let err = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(sub.as_ptr()),
            None,
            access | KEY_WOW64_64KEY,
            &mut key,
        )
    };
    if err == WIN32_ERROR(0) {
        Some(key)
    } else {
        None
    }
}

/// Reads a REG_SZ value from HKLM.
pub fn reg_read_string(subkey: &str, value: &str) -> Option<String> {
    let key = open_hklm(subkey, KEY_READ)?;
    let name = wide(value);
    let mut ty = REG_VALUE_TYPE::default();
    let mut size: u32 = 0;
    let mut out = None;
    unsafe {
        let err = RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut ty),
            None,
            Some(&mut size),
        );
        if err == WIN32_ERROR(0) && size > 0 {
            let mut buf = vec![0u8; size as usize];
            let err = RegQueryValueExW(
                key,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut ty),
                Some(buf.as_mut_ptr()),
                Some(&mut size),
            );
            if err == WIN32_ERROR(0) {
                let units: Vec<u16> = buf
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
                out = Some(String::from_utf16_lossy(&units[..end]));
            }
        }
        let _ = RegCloseKey(key);
    }
    out
}

/// Reads a REG_DWORD value from HKLM.
pub fn reg_read_u32(subkey: &str, value: &str) -> Option<u32> {
    let key = open_hklm(subkey, KEY_READ)?;
    let name = wide(value);
    let mut ty = REG_VALUE_TYPE::default();
    let mut data: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let mut out = None;
    unsafe {
        let err = RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut ty),
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut size),
        );
        if err == WIN32_ERROR(0) && size >= 4 {
            out = Some(data);
        }
        let _ = RegCloseKey(key);
    }
    out
}

/// Writes a REG_DWORD value under HKLM.
pub fn reg_write_u32(subkey: &str, value: &str, data: u32) -> Result<(), String> {
    let key = open_hklm(subkey, KEY_SET_VALUE).ok_or_else(|| {
        format!("Could not open registry key HKLM\\{subkey} for writing (administrator privileges required).")
    })?;
    let name = wide(value);
    let bytes = data.to_le_bytes();
    let err = unsafe {
        RegSetValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            REG_DWORD,
            Some(bytes.as_slice()),
        )
    };
    unsafe {
        let _ = RegCloseKey(key);
    }
    if err == WIN32_ERROR(0) {
        Ok(())
    } else {
        Err(format!(
            "Could not write registry value {value} (error {}).",
            err.0
        ))
    }
}

/// Result of a short-lived external process run.
#[derive(Debug, Clone)]
pub struct ProcessOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl ProcessOutput {
    pub fn combined(&self) -> String {
        let mut parts = Vec::new();
        if !self.stdout.trim().is_empty() {
            parts.push(self.stdout.trim().to_string());
        }
        if !self.stderr.trim().is_empty() {
            parts.push(self.stderr.trim().to_string());
        }
        parts.join("\n")
    }
}

/// Runs an external executable directly (no shell) with a timeout.
pub fn run_process(file: &str, args: &[String], timeout_ms: u64) -> Result<ProcessOutput, String> {
    let mut child = Command::new(file)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not start {file}: {e}"))?;

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = stdout_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).to_string()
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = stderr_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).to_string()
    });

    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => break None,
        }
    };

    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    if timed_out {
        return Err(format!("{file} timed out after {timeout_ms} ms."));
    }
    let exit_code = status.and_then(|s| s.code()).unwrap_or(-1);
    Ok(ProcessOutput {
        exit_code,
        stdout,
        stderr,
    })
}

/// Runs `netsh.exe` with an explicit argument list (never through a shell).
///
/// Only used for persistent IPv4/DHCP address assignment and the DNS fallback;
/// see the crate-level documentation for the documented native API limitation.
pub fn run_netsh(args: &[String], timeout_ms: u64) -> Result<ProcessOutput, String> {
    run_process("netsh", args, timeout_ms)
}

/// True when output looks like an incomplete network protocol stack.
pub fn is_protocol_error(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("requested protocol") || lower.contains("has not been configured")
}

/// Formats a Windows error code with a human-readable hint.
pub fn humanize_netsh_failure(code: i32) -> &'static str {
    match code {
        5 => "Possible causes:\n- Nanaininai is not running as Administrator\n- Antivirus policy blocks configuration changes",
        87 => "Possible causes:\n- The adapter name does not match exactly (check spelling)\n- One of the values was rejected by Windows",
        -2 => "Possible causes:\n- The system was too busy to answer in time",
        _ => "Possible causes:\n- Adapter disconnected\n- Another configuration tool holds a lock\n- Insufficient privileges",
    }
}

/// Formats an IPv4 address from the first four bytes at `ptr`.
///
/// # Safety
/// `ptr` must point to at least four readable bytes.
pub unsafe fn ipv4_from_bytes(ptr: *const u8) -> String {
    let b = std::slice::from_raw_parts(ptr, 4);
    format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])
}

/// Parses "{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}" into a GUID.
pub fn guid_from_adapter_name(name: &str) -> Option<windows::core::GUID> {
    let t = name.trim().trim_start_matches('{').trim_end_matches('}');
    let parts: Vec<&str> = t.split('-').collect();
    if parts.len() != 5 {
        return None;
    }
    let data1 = u32::from_str_radix(parts[0], 16).ok()?;
    let data2 = u16::from_str_radix(parts[1], 16).ok()?;
    let data3 = u16::from_str_radix(parts[2], 16).ok()?;
    let p3 = parts[3];
    let p4 = parts[4];
    if p3.len() != 4 || p4.len() != 12 {
        return None;
    }
    let mut data4 = [0u8; 8];
    data4[0] = u8::from_str_radix(&p3[0..2], 16).ok()?;
    data4[1] = u8::from_str_radix(&p3[2..4], 16).ok()?;
    for i in 0..6 {
        data4[2 + i] = u8::from_str_radix(&p4[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(windows::core::GUID {
        data1,
        data2,
        data3,
        data4,
    })
}

/// Formats a GUID in registry format.
pub fn adapter_guid_string(g: &windows::core::GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7]
    )
}
