//! Administrator privilege detection and native elevation mechanisms.

use std::ffi::c_void;

use nanaininai_core::abstractions::{ElevationService, RestartOutcome};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDNO, IDYES, MB_ICONWARNING, MB_OK, MB_TOPMOST, MB_YESNOCANCEL, SW_SHOWNORMAL,
};

use crate::common::wide;

/// Choice returned by the start-up elevation dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevationChoice {
    Elevate,
    ContinueLimited,
    Exit,
}

/// True when the current process runs with an elevated Administrator token.
pub fn is_admin() -> bool {
    unsafe {
        let mut token = windows::Win32::Foundation::HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut TOKEN_ELEVATION as *mut c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

/// Shows a native Windows dialog asking whether to restart with Administrator rights.
///
/// Must be shown before the terminal UI starts (the terminal owns the console).
/// Choosing "Yes" leads to the standard Windows UAC prompt via [`restart_as_admin`].
pub fn show_elevation_dialog(title: &str, message: &str) -> ElevationChoice {
    let text = wide(message);
    let caption = wide(title);
    let result = unsafe {
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(caption.as_ptr()),
            MB_YESNOCANCEL | MB_ICONWARNING | MB_TOPMOST,
        )
    };
    if result == IDYES {
        ElevationChoice::Elevate
    } else if result == IDNO {
        ElevationChoice::ContinueLimited
    } else {
        ElevationChoice::Exit
    }
}

/// Shows a simple information dialog (used by the CLI limited-mode menu).
pub fn show_info_dialog(title: &str, message: &str) {
    let text = wide(message);
    let caption = wide(title);
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(caption.as_ptr()),
            MB_OK | MB_TOPMOST,
        );
    }
}

/// Relaunches the current executable through ShellExecuteExW with the `runas`
/// verb. Windows shows the UAC permission prompt. Never elevates silently.
pub fn restart_as_admin(arguments: &str) -> RestartOutcome {
    let Ok(exe) = std::env::current_exe() else {
        return RestartOutcome::Failed;
    };
    let verb = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let params = wide(arguments);

    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        hwnd: HWND::default(),
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };

    match unsafe { ShellExecuteExW(&mut info) } {
        Ok(()) => {
            if !info.hProcess.is_invalid() {
                unsafe {
                    let _ = CloseHandle(info.hProcess);
                }
            }
            RestartOutcome::Started
        }
        Err(e) => {
            // HRESULT_FROM_WIN32(ERROR_CANCELLED) = 0x800704C7: the user declined UAC.
            if e.code().0 == 0x8007_04C7u32 as i32 {
                RestartOutcome::DeclinedByUser
            } else {
                RestartOutcome::Failed
            }
        }
    }
}

/// Elevation service used by services/CLI/TUI.
pub struct WinElevation;

impl ElevationService for WinElevation {
    fn is_admin(&self) -> bool {
        is_admin()
    }

    fn restart_as_admin(&self, arguments: &str) -> RestartOutcome {
        restart_as_admin(arguments)
    }
}
