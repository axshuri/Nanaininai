//! Strict validators for values that may reach system APIs or file paths.

use regex::Regex;
use std::sync::LazyLock;

use crate::network::IpMath;

static IP_RX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$").unwrap());
static SHARE_NAME_RX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,79}$").unwrap());
static COMPUTER_NAME_RX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9-]{0,14}$").unwrap());
static NT_PATH_RX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^[A-Za-z]:\\[^<>:"/\\|?*\x00-\x1f]{0,300}$"#).unwrap());
static UNC_PATH_RX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"^\\\\[A-Za-z0-9.\-]{1,253}\\[^\\/:*?"<>|\x00-\x1f]{1,80}(\\[^\\/:*?"<>|\x00-\x1f]{1,80}){0,7}$"#,
    )
    .unwrap()
});
static ADAPTER_NAME_RX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[^\"\\r\\n]{1,256}$").unwrap());
static IDENTITY_RX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^[^"\r\n;|&$]{1,120}$"#).unwrap());
static DRIVE_LETTER_RX: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[D-Zd-z]:$").unwrap());
static IP_CIDR_SPEC_RX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9]{1,3}(\.[0-9]{1,3}){3}/[A-Za-z0-9./]+$").unwrap());

/// Strict validators for values that will reach external processes or native APIs.
pub struct StrictInput;

impl StrictInput {
    pub fn is_valid_ip(s: &str) -> bool {
        IP_RX.is_match(s) && IpMath::try_parse_ip(s).is_some()
    }

    pub fn is_valid_share_name(s: &str) -> bool {
        SHARE_NAME_RX.is_match(s)
    }

    pub fn is_valid_computer_name(s: &str) -> bool {
        COMPUTER_NAME_RX.is_match(s)
    }

    pub fn is_valid_local_path(s: &str) -> bool {
        NT_PATH_RX.is_match(s)
    }

    pub fn is_valid_unc_path(s: &str) -> bool {
        UNC_PATH_RX.is_match(s)
    }

    pub fn is_valid_adapter_name(s: &str) -> bool {
        ADAPTER_NAME_RX.is_match(s)
    }

    pub fn is_valid_identity(s: &str) -> bool {
        IDENTITY_RX.is_match(s)
    }

    pub fn is_valid_drive_letter(s: &str) -> bool {
        DRIVE_LETTER_RX.is_match(s)
    }

    pub fn is_valid_cidr_spec(s: &str) -> bool {
        IP_CIDR_SPEC_RX.is_match(s)
    }

    /// Builds `\\host\share` from validated parts.
    pub fn unc_for(host_or_ip: &str, share_name: &str) -> String {
        format!(r"\\{}\{}", host_or_ip, share_name)
    }
}
