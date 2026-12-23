//! Domain models shared by Core, Services, CLI and TUI.

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

// ------------------------------------------------------------------ enums

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IpConfigMode {
    Dhcp,
    Static,
}

impl IpConfigMode {
    pub fn label(self) -> &'static str {
        match self {
            IpConfigMode::Dhcp => "DHCP",
            IpConfigMode::Static => "Static",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            IpConfigMode::Dhcp => "Dhcp",
            IpConfigMode::Static => "Static",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum DiagnosticStatus {
    Pass,
    Warn,
    Fail,
    #[default]
    Skipped,
    Info,
}

impl DiagnosticStatus {
    pub fn symbol(self) -> &'static str {
        match self {
            DiagnosticStatus::Pass => "[PASS]",
            DiagnosticStatus::Warn => "[WARN]",
            DiagnosticStatus::Fail => "[FAIL]",
            DiagnosticStatus::Info => "[INFO]",
            DiagnosticStatus::Skipped => "[SKIP]",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            DiagnosticStatus::Pass => "PASS",
            DiagnosticStatus::Warn => "WARN",
            DiagnosticStatus::Fail => "FAIL",
            DiagnosticStatus::Skipped => "SKIPPED",
            DiagnosticStatus::Info => "INFO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogEventLevel {
    Info,
    Success,
    Warn,
    Error,
}

impl LogEventLevel {
    pub fn name(self) -> &'static str {
        match self {
            LogEventLevel::Info => "Info",
            LogEventLevel::Success => "Success",
            LogEventLevel::Warn => "Warn",
            LogEventLevel::Error => "Error",
        }
    }

    /// Severity ordering used by log-level filtering (Info and Success = 0).
    pub fn severity(self) -> u8 {
        match self {
            LogEventLevel::Info | LogEventLevel::Success => 0,
            LogEventLevel::Warn => 1,
            LogEventLevel::Error => 2,
        }
    }
}

// ------------------------------------------------------------- network

/// IPv4 configuration for a single adapter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpConfig {
    pub mode: IpConfigMode,
    pub address: Option<String>,
    pub prefix_length: i32,
    pub gateway: Option<String>,
    pub preferred_dns: Option<String>,
    pub alternate_dns: Option<String>,
}

impl Default for IpConfig {
    fn default() -> Self {
        Self {
            mode: IpConfigMode::Dhcp,
            address: None,
            prefix_length: 24,
            gateway: None,
            preferred_dns: None,
            alternate_dns: None,
        }
    }
}

impl IpConfig {
    pub fn summary(&self) -> String {
        if self.mode == IpConfigMode::Dhcp {
            return "DHCP".to_string();
        }
        format!(
            "Static {}/{} GW:{} DNS:{}",
            self.address.as_deref().unwrap_or(""),
            self.prefix_length,
            self.gateway.as_deref().unwrap_or("-"),
            self.preferred_dns.as_deref().unwrap_or("-")
        )
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub status: String,
    pub mac: String,
    pub ipv4: Option<String>,
    pub prefix_length: Option<i32>,
    pub ipv6: Option<String>,
    pub dhcp_enabled: bool,
    pub gateway: Option<String>,
    pub dns_servers: Vec<String>,
    pub network_category: Option<String>,
    pub is_primary: bool,
}

impl std::fmt::Display for AdapterInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} ({}) {}",
            self.name,
            self.status,
            self.ipv4.as_deref().unwrap_or("no IPv4")
        )
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub computer_name: String,
    pub windows_version: String,
    pub edition: String,
    pub build: String,
    pub current_user: String,
    pub workgroup: String,
    pub is_domain_joined: bool,
    pub is_elevated: bool,
    pub os_platform: String,
    pub adapters: Vec<AdapterInfo>,
}

impl SystemInfo {
    /// Primary adapter: first marked primary, otherwise first with an IPv4 address.
    pub fn primary_adapter(&self) -> Option<&AdapterInfo> {
        self.adapters
            .iter()
            .find(|a| a.is_primary)
            .or_else(|| self.adapters.iter().find(|a| a.ipv4.is_some()))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkgroupInfo {
    pub workgroup: String,
    pub is_domain_joined: bool,
    pub detail: String,
}

// -------------------------------------------------------------- firewall

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirewallRuleInfo {
    pub name: String,
    pub group: String,
    pub enabled: bool,
    pub direction: String,
    pub action: String,
    pub profiles: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirewallStatus {
    pub domain_enabled: bool,
    pub private_enabled: bool,
    pub public_enabled: bool,
    pub rules: Vec<FirewallRuleInfo>,
    pub detail: String,
}

// ------------------------------------------------------------------- SMB

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmbStatus {
    pub client_running: bool,
    pub server_running: bool,
    pub file_sharing_enabled: Option<bool>,
    pub network_discovery_enabled: Option<bool>,
    pub smb1_supported: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionEntry {
    pub identity: String,
    pub rights: String,
    #[serde(rename = "type")]
    pub ace_type: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareInfo {
    pub name: String,
    pub local_path: String,
    pub description: String,
    pub share_permissions: Vec<PermissionEntry>,
    pub ntfs_permissions: Vec<PermissionEntry>,
}

impl ShareInfo {
    pub fn network_path(&self) -> String {
        format!(
            r"\\{}\{}",
            std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_else(|_| "localhost".to_string()),
            self.name
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateShareRequest {
    pub local_path: String,
    pub share_name: String,
    pub description: String,
    /// `Read`, `Change` or `Full`.
    pub access_level: String,
    pub allowed_identities: Vec<String>,
}

impl Default for CreateShareRequest {
    fn default() -> Self {
        Self {
            local_path: String::new(),
            share_name: String::new(),
            description: String::new(),
            access_level: "Read".to_string(),
            allowed_identities: vec!["Authenticated Users".to_string()],
        }
    }
}

// ---------------------------------------------------------------- drives

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveMapping {
    pub letter: String,
    pub remote_path: String,
    pub persistent: bool,
    pub status: String,
}

// ------------------------------------------------------------- discovery

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanDevice {
    pub ip: String,
    pub hostname: Option<String>,
    pub mac: Option<String>,
    pub online: bool,
    pub latency_ms: Option<f64>,
    pub smb_available: bool,
    pub notes: String,
    /// True when the device answered TCP (SMB) but did not answer ICMP.
    #[serde(default)]
    pub tcp_only: bool,
}

impl std::fmt::Display for LanDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let latency = match self.latency_ms {
            Some(ms) => format!("{}ms", ms.round() as i64),
            None => "-".to_string(),
        };
        write!(
            f,
            "{:<16} {:<18} {:<8} {}",
            self.ip,
            self.hostname.as_deref().unwrap_or("?"),
            if self.online { "ONLINE" } else { "OFFLINE" },
            latency
        )
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PingResult {
    pub total: u32,
    pub success: u32,
    pub min_ms: f64,
    pub avg_ms: f64,
    pub max_ms: f64,
}

impl PingResult {
    pub fn lost(&self) -> u32 {
        self.total.saturating_sub(self.success)
    }

    pub fn any_success(&self) -> bool {
        self.success > 0
    }
}

// ----------------------------------------------------------- diagnostics

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticResult {
    pub id: String,
    pub title: String,
    pub status: DiagnosticStatus,
    pub message: String,
    pub detail: String,
    pub recommended_action: Option<String>,
    /// Identifier describing an automated fix for this finding.
    pub fix_id: Option<String>,
    /// Whether applying the suggested fix requires Administrator privileges.
    #[serde(default)]
    pub requires_admin: bool,
}

impl DiagnosticResult {
    pub fn symbol(&self) -> &'static str {
        match self.status {
            DiagnosticStatus::Pass => "[OK]",
            DiagnosticStatus::Warn => "[!]",
            DiagnosticStatus::Fail => "[X]",
            DiagnosticStatus::Info => "[i]",
            DiagnosticStatus::Skipped => "[-]",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthItem {
    pub name: String,
    pub status: DiagnosticStatus,
    pub deduction: i32,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthReport {
    pub score: i32,
    pub items: Vec<HealthItem>,
}

impl HealthReport {
    pub const MAX_SCORE: i32 = 100;

    pub fn deductions(&self) -> impl Iterator<Item = &HealthItem> {
        self.items.iter().filter(|i| i.deduction > 0)
    }

    pub fn render(&self) -> String {
        let mut lines = vec![format!("LAN HEALTH: {} / {}", self.score, Self::MAX_SCORE)];
        for item in &self.items {
            let mark = match item.status {
                DiagnosticStatus::Pass => 'v',
                DiagnosticStatus::Warn => '!',
                _ => 'x',
            };
            let mut line = format!("  {:<24} {}  {}", item.name, mark, item.reason);
            if item.deduction > 0 {
                line.push_str(&format!("  (-{})", item.deduction));
            }
            lines.push(line);
        }
        lines.join("\n")
    }
}

// --------------------------------------------------------------- logging

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub timestamp: DateTime<Local>,
    pub level: LogEventLevel,
    pub operation: String,
    pub target: Option<String>,
    pub previous_state: Option<String>,
    pub new_state: Option<String>,
    pub result: Option<String>,
    pub error_message: Option<String>,
    pub confirmed_by_user: bool,
    pub dry_run: bool,
}

impl Default for LogEntry {
    fn default() -> Self {
        Self {
            timestamp: Local::now(),
            level: LogEventLevel::Info,
            operation: String::new(),
            target: None,
            previous_state: None,
            new_state: None,
            result: None,
            error_message: None,
            confirmed_by_user: false,
            dry_run: false,
        }
    }
}

impl LogEntry {
    pub fn format(&self) -> String {
        let mut parts: Vec<String> = vec![
            format!("[{}]", self.level.name().to_uppercase()),
            self.timestamp.format("%Y-%m-%d %H:%M:%S").to_string(),
            self.operation.clone(),
        ];
        if let Some(v) = self.target.as_deref().filter(|s| !s.is_empty()) {
            parts.push(format!("target={v}"));
        }
        if let Some(v) = self.previous_state.as_deref().filter(|s| !s.is_empty()) {
            parts.push(format!("old={v}"));
        }
        if let Some(v) = self.new_state.as_deref().filter(|s| !s.is_empty()) {
            parts.push(format!("new={v}"));
        }
        if let Some(v) = self.result.as_deref().filter(|s| !s.is_empty()) {
            parts.push(format!("result={v}"));
        }
        if self.dry_run {
            parts.push("(dry-run)".to_string());
        }
        if let Some(v) = self.error_message.as_deref().filter(|s| !s.is_empty()) {
            parts.push(format!("error={v}"));
        }
        parts.join(" ")
    }
}

// ------------------------------------------------------------- operations

/// A single change that an operation would perform (preview / dry-run).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedChange {
    pub index: i32,
    pub description: String,
    pub category: String,
}

impl std::fmt::Display for PlannedChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}. {}", self.index, self.description)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationPlan {
    pub title: String,
    pub warning: String,
    pub requires_admin: bool,
    pub changes: Vec<PlannedChange>,
}

impl Default for OperationPlan {
    fn default() -> Self {
        Self {
            title: String::new(),
            warning: "Applying this configuration may temporarily interrupt network connectivity."
                .to_string(),
            requires_admin: true,
            changes: Vec::new(),
        }
    }
}

impl OperationPlan {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Default::default()
        }
    }

    pub fn add_change(&mut self, category: &str, description: impl Into<String>) {
        self.changes.push(PlannedChange {
            index: self.changes.len() as i32 + 1,
            description: description.into(),
            category: category.to_string(),
        });
    }

    pub fn render(&self, dry_run: bool) -> String {
        let mut out = String::new();
        out.push_str(if dry_run {
            "DRY RUN - the following changes WOULD be made:"
        } else {
            "OPERATION PLAN"
        });
        out.push('\n');
        out.push_str(&self.title);
        out.push_str("\n\n");
        for c in &self.changes {
            out.push_str(&format!(
                "  {}. [{}] {}\n",
                c.index, c.category, c.description
            ));
        }
        if self.changes.is_empty() {
            out.push_str("  (no changes)\n");
        }
        if !dry_run && !self.warning.is_empty() {
            out.push('\n');
            out.push_str("WARNING: ");
            out.push_str(&self.warning);
            out.push('\n');
        }
        if dry_run {
            out.push_str("\nNo changes were made.\n");
        }
        out
    }
}

/// Result of an operation executed against the system.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationResult {
    pub success: bool,
    pub message: String,
    pub details: Option<String>,
    pub exit_code: Option<i32>,
    pub dry_run: bool,
}

impl OperationResult {
    pub fn ok(message: impl Into<String>, details: Option<String>) -> Self {
        Self {
            success: true,
            message: message.into(),
            details,
            exit_code: None,
            dry_run: false,
        }
    }

    pub fn fail(
        message: impl Into<String>,
        details: Option<String>,
        exit_code: Option<i32>,
    ) -> Self {
        Self {
            success: false,
            message: message.into(),
            details,
            exit_code,
            dry_run: false,
        }
    }

    pub fn dry_run_ok(details: String) -> Self {
        Self {
            success: true,
            message: "DRY RUN - no changes were made.".to_string(),
            details: Some(details),
            exit_code: None,
            dry_run: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollbackSnapshot {
    pub taken_at: DateTime<Local>,
    pub adapter: String,
    pub previous: IpConfig,
}

impl Default for RollbackSnapshot {
    fn default() -> Self {
        Self {
            taken_at: Local::now(),
            adapter: String::new(),
            previous: IpConfig::default(),
        }
    }
}

impl RollbackSnapshot {
    pub fn render(&self) -> String {
        let mode = match self.previous.mode {
            IpConfigMode::Dhcp => "DHCP",
            IpConfigMode::Static => "Static",
        };
        format!(
            "BACKUP\nAdapter: {}\nPrevious IPv4: {}\nPrevious IP: {}\nPrevious Gateway: {}\nPrevious DNS: {}",
            self.adapter,
            mode,
            self.previous.address.as_deref().unwrap_or("-"),
            self.previous.gateway.as_deref().unwrap_or("-"),
            self.previous.preferred_dns.as_deref().unwrap_or("-"),
        )
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareTestStep {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

impl std::fmt::Display for ShareTestStep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mark = if self.passed { 'v' } else { 'x' };
        if self.detail.is_empty() {
            write!(f, "{} {}", mark, self.name)
        } else {
            write!(f, "{} {} - {}", mark, self.name, self.detail)
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareTestResult {
    pub target: String,
    pub steps: Vec<ShareTestStep>,
    pub success: bool,
    pub reason: String,
}

impl ShareTestResult {
    pub fn render(&self) -> String {
        let mut out = format!("SMB TEST RESULT for {}\n", self.target);
        for s in &self.steps {
            let mark = if s.passed { 'v' } else { 'x' };
            if s.detail.is_empty() {
                out.push_str(&format!("  {} {}\n", mark, s.name));
            } else {
                out.push_str(&format!("  {} {} ({})\n", mark, s.name, s.detail));
            }
        }
        if !self.success {
            out.push_str(&format!("Reason: {}\n", self.reason));
        }
        out
    }
}

// --------------------------------------------------------------- profiles

/// Editable LAN profile (for example the 18-PC school LAN example).
///
/// Field names use PascalCase on disk for compatibility with the original
/// `profiles.json` written by the C# implementation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct LanProfile {
    pub name: String,
    pub network_cidr: String,
    pub gateway: String,
    pub start_ip: String,
    pub pc_count: i32,
    pub name_prefix: String,
    pub name_padding: i32,
    pub reserved_ips: Vec<String>,
    pub preferred_dns: Option<String>,
    pub alternate_dns: Option<String>,
}

impl Default for LanProfile {
    fn default() -> Self {
        Self {
            name: "SCHOOL-18-PC".to_string(),
            network_cidr: "192.168.10.0/24".to_string(),
            gateway: "192.168.10.1".to_string(),
            start_ip: "192.168.10.10".to_string(),
            pc_count: 18,
            name_prefix: "SCHOOL-PC".to_string(),
            name_padding: 2,
            reserved_ips: Vec::new(),
            preferred_dns: None,
            alternate_dns: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_report_render_marks_deductions() {
        let report = HealthReport {
            score: 95,
            items: vec![HealthItem {
                name: "Gateway".into(),
                status: DiagnosticStatus::Warn,
                deduction: 5,
                reason: "no answer".into(),
            }],
        };
        let text = report.render();
        assert!(text.contains("LAN HEALTH: 95 / 100"));
        assert!(text.contains("(-5)"));
    }

    #[test]
    fn lan_profile_uses_pascal_case_on_disk() {
        let p = LanProfile::default();
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"NetworkCidr\":\"192.168.10.0/24\""));
        let back: LanProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(back.pc_count, 18);
    }
}
