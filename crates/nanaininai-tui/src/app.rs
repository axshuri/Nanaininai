//! Application state, background task handling and key dispatch for the TUI.

use std::panic::AssertUnwindSafe;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nanaininai_core::abstractions::OperationContext;
use nanaininai_core::models::{
    CreateShareRequest, DiagnosticResult, DriveMapping, FirewallRuleInfo, FirewallStatus,
    HealthReport, IpConfig, IpConfigMode, LanDevice, LanProfile, LogEventLevel, OperationPlan,
    OperationResult, ShareInfo, SmbStatus, SystemInfo, WorkgroupInfo,
};
use nanaininai_core::network::StrictInput;
use nanaininai_services::{AgentContext, LanReport};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use crate::dialogs::{render_modal, Modal};
use crate::screens::checklan::CheckLanState;
use crate::screens::dashboard::DashboardState;
use crate::screens::diagnostics::DiagnosticsState;
use crate::screens::discovery::DiscoveryState;
use crate::screens::drives::DrivesState;
use crate::screens::firewall::FirewallState;
use crate::screens::logs::LogsState;
use crate::screens::naming::NamingState;
use crate::screens::network::NetworkState;
use crate::screens::planner::PlannerState;
use crate::screens::smb::SmbState;
use crate::screens::{hints, render_screen, ScreenId};
use crate::theme;

pub const SPINNER: [&str; 4] = ["|", "/", "-", "\\"];

/// TUI preferences that take effect immediately (all have real behaviour).
#[derive(Debug, Clone)]
pub struct Settings {
    pub scan_timeout_ms: u64,
    pub auto_load: bool,
    pub log_level: Option<LogEventLevel>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scan_timeout_ms: 1000,
            auto_load: true,
            log_level: None,
        }
    }
}

impl Settings {
    pub fn cycle_timeout(&mut self) {
        self.scan_timeout_ms = match self.scan_timeout_ms {
            500 => 1000,
            1000 => 2000,
            2000 => 3000,
            _ => 500,
        };
    }

    pub fn cycle_log_level(&mut self) {
        self.log_level = match self.log_level {
            None => Some(LogEventLevel::Info),
            Some(LogEventLevel::Info) => Some(LogEventLevel::Warn),
            Some(LogEventLevel::Warn) => Some(LogEventLevel::Error),
            _ => None,
        };
    }
}

/// Data loaded for the dashboard in one background task.
pub struct DashboardData {
    pub system: SystemInfo,
    pub ip: Option<IpConfig>,
    pub health: HealthReport,
    pub diagnostics: Vec<DiagnosticResult>,
}

/// Required firewall rules paired with their lookup status.
pub type FirewallRules = Vec<(String, Option<FirewallRuleInfo>)>;
/// Firewall profiles plus required rule status.
pub type FirewallSnapshot = (FirewallStatus, FirewallRules);
/// SMB status, shares and an optional note when shares could not be listed.
pub type SmbSnapshot = (SmbStatus, Vec<ShareInfo>, Option<String>);

/// Messages sent from background worker threads back to the UI thread.
pub enum TaskMessage {
    Dashboard(Result<DashboardData, String>),
    Diagnostics(Result<(Vec<DiagnosticResult>, HealthReport), String>),
    Scan {
        cidr: String,
        result: Result<Vec<LanDevice>, String>,
    },
    CheckLan(Result<LanReport, String>),
    Firewall(Result<FirewallSnapshot, String>),
    Smb(Result<SmbSnapshot, String>),
    Drives(Result<Vec<DriveMapping>, String>),
    Naming(Result<(SystemInfo, WorkgroupInfo), String>),
    Operation {
        label: String,
        result: OperationResult,
    },
    ShareTest {
        title: String,
        ok: bool,
        body: String,
    },
    ReportSaved(Result<String, String>),
    Progress {
        screen: ScreenId,
        line: String,
    },
    Panicked(String),
}

/// A change that requires validation, preview, explicit confirmation and (usually) admin.
#[derive(Debug, Clone)]
pub enum PendingAction {
    ApplyIp {
        adapter: String,
        config: IpConfig,
    },
    ApplyDhcp {
        adapter: String,
    },
    Fix {
        fix_id: String,
    },
    EnableRule {
        name: String,
    },
    SetAllProfiles {
        enabled: bool,
    },
    EnableSharing,
    CreateShare {
        request: CreateShareRequest,
    },
    RemoveShare {
        name: String,
    },
    MapDrive {
        letter: String,
        remote: String,
        persistent: bool,
    },
    UnmapDrive {
        letter: String,
    },
    Rename {
        name: String,
    },
    SaveProfile {
        profile: LanProfile,
    },
    RemoveProfile {
        name: String,
    },
    TestShare {
        target: String,
        write: bool,
    },
    SaveReport {
        path: String,
        text: String,
    },
}

impl PendingAction {
    /// True when the action changes the operating system or persisted profiles.
    pub fn mutates(&self) -> bool {
        !matches!(
            self,
            PendingAction::TestShare { .. } | PendingAction::SaveReport { .. }
        )
    }
}

/// Runs a confirmed (or dry-run) mutating action; returns a label and result.
pub fn perform_action(
    ctx: &Arc<AgentContext>,
    action: &PendingAction,
    op: &OperationContext,
) -> (String, OperationResult) {
    match action {
        PendingAction::ApplyIp { adapter, config } => (
            format!("Apply IPv4 configuration ({})", config.mode.label()),
            ctx.platform
                .network_config
                .apply_ip_config(adapter, config, op),
        ),
        PendingAction::ApplyDhcp { adapter } => {
            let cfg = IpConfig {
                mode: IpConfigMode::Dhcp,
                address: None,
                prefix_length: 0,
                gateway: None,
                preferred_dns: None,
                alternate_dns: None,
            };
            (
                "Apply DHCP configuration".to_string(),
                ctx.platform
                    .network_config
                    .apply_ip_config(adapter, &cfg, op),
            )
        }
        PendingAction::Fix { fix_id } => {
            (format!("Apply fix: {fix_id}"), ctx.fixes.apply(fix_id, op))
        }
        PendingAction::EnableRule { name } => (
            format!("Enable firewall rule: {name}"),
            ctx.platform.firewall.enable_rule(name, op),
        ),
        PendingAction::SetAllProfiles { enabled } => (
            format!(
                "Turn firewall {} for all profiles",
                if *enabled { "ON" } else { "OFF" }
            ),
            ctx.platform.firewall.set_all_profiles(*enabled, op),
        ),
        PendingAction::EnableSharing => (
            "Enable File and Printer Sharing".to_string(),
            ctx.platform.smb.enable_file_sharing(op),
        ),
        PendingAction::CreateShare { request } => (
            format!("Create share: {}", request.share_name),
            ctx.platform.shares.create_share(request, op),
        ),
        PendingAction::RemoveShare { name } => (
            format!("Remove share: {name}"),
            ctx.platform.shares.remove_share(name, op),
        ),
        PendingAction::MapDrive {
            letter,
            remote,
            persistent,
        } => (
            format!("Map drive {letter} -> {remote}"),
            ctx.platform
                .drives
                .map_drive(letter, remote, *persistent, None, op),
        ),
        PendingAction::UnmapDrive { letter } => (
            format!("Disconnect drive {letter}"),
            ctx.platform.drives.unmap_drive(letter, op),
        ),
        PendingAction::Rename { name } => (
            format!("Rename computer to {name}"),
            ctx.platform.network_config.rename_computer(name, op),
        ),
        PendingAction::SaveProfile { profile } => {
            let plan = profile_save_plan(ctx, profile);
            if op.dry_run {
                return (
                    "Save LAN profile".to_string(),
                    OperationResult::dry_run_ok(plan.render(true)),
                );
            }
            match ctx.profiles.upsert(profile.clone()) {
                Ok(()) => (
                    "Save LAN profile".to_string(),
                    OperationResult::ok(format!("Profile '{}' saved.", profile.name), None),
                ),
                Err(e) => (
                    "Save LAN profile".to_string(),
                    OperationResult::fail(
                        format!("Could not save profile '{}'.", profile.name),
                        Some(e.to_string()),
                        None,
                    ),
                ),
            }
        }
        PendingAction::RemoveProfile { name } => {
            if op.dry_run {
                return (
                    "Delete LAN profile".to_string(),
                    OperationResult::dry_run_ok(format!(
                        "DRY RUN - the following changes WOULD be made:\n  Delete profile '{name}'\n\nNo changes were made."
                    )),
                );
            }
            match ctx.profiles.remove(name) {
                Ok(true) => (
                    "Delete LAN profile".to_string(),
                    OperationResult::ok(format!("Profile '{name}' deleted."), None),
                ),
                Ok(false) => (
                    "Delete LAN profile".to_string(),
                    OperationResult::fail(format!("Profile '{name}' was not found."), None, None),
                ),
                Err(e) => (
                    "Delete LAN profile".to_string(),
                    OperationResult::fail(
                        format!("Could not delete profile '{name}'."),
                        Some(e.to_string()),
                        None,
                    ),
                ),
            }
        }
        PendingAction::TestShare { .. } | PendingAction::SaveReport { .. } => (
            "Read-only action".to_string(),
            OperationResult::ok("No change made.", None),
        ),
    }
}

pub fn profile_save_plan(ctx: &AgentContext, profile: &LanProfile) -> OperationPlan {
    let mut plan = OperationPlan::new(format!("Save LAN profile '{}'", profile.name));
    plan.requires_admin = false;
    plan.warning =
        "The profile is written to the profile store file shown in Settings.".to_string();
    plan.add_change(
        "Profiles",
        format!(
            "Write profile '{}' ({} PCs, {} starting at {}) to {}",
            profile.name,
            profile.pc_count,
            profile.network_cidr,
            profile.start_ip,
            ctx.profiles.file_path().display()
        ),
    );
    plan
}

/// The complete TUI application state.
pub struct App {
    pub ctx: Arc<AgentContext>,
    pub active: ScreenId,
    pub menu_index: usize,
    pub focus_content: bool,
    pub should_quit: bool,
    pub modal: Option<Modal>,
    tx: Sender<TaskMessage>,
    rx: Receiver<TaskMessage>,
    pub pending_tasks: usize,
    pub spinner: usize,
    pub settings: Settings,
    pub settings_index: usize,
    pub dashboard: DashboardState,
    pub network: NetworkState,
    pub planner: PlannerState,
    pub discovery: DiscoveryState,
    pub diagnostics: DiagnosticsState,
    pub checklan: CheckLanState,
    pub smb: SmbState,
    pub firewall: FirewallState,
    pub drives: DrivesState,
    pub naming: NamingState,
    pub logs: LogsState,
}

impl App {
    pub fn new(ctx: Arc<AgentContext>) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            ctx,
            active: ScreenId::Dashboard,
            menu_index: 0,
            focus_content: false,
            should_quit: false,
            modal: None,
            tx,
            rx,
            pending_tasks: 0,
            spinner: 0,
            settings: Settings::default(),
            settings_index: 0,
            dashboard: DashboardState::default(),
            network: NetworkState::default(),
            planner: PlannerState::default(),
            discovery: DiscoveryState::default(),
            diagnostics: DiagnosticsState::default(),
            checklan: CheckLanState::default(),
            smb: SmbState::default(),
            firewall: FirewallState::default(),
            drives: DrivesState::default(),
            naming: NamingState::default(),
            logs: LogsState::default(),
        };
        app.load_logs();
        app.load_dashboard();
        app
    }

    // ------------------------------------------------------------ background

    /// Spawns a background task; panics are converted into an error message.
    pub fn spawn<F>(&mut self, task: F)
    where
        F: FnOnce(Arc<AgentContext>, Sender<TaskMessage>) + Send + 'static,
    {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.pending_tasks += 1;
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(AssertUnwindSafe(|| task(ctx, tx.clone())));
            if result.is_err() {
                let _ = tx.send(TaskMessage::Panicked(
                    "A background task failed unexpectedly.".to_string(),
                ));
            }
        });
    }

    pub fn poll_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            self.handle_message(msg);
        }
    }

    pub fn tick(&mut self) {
        self.spinner = self.spinner.wrapping_add(1);
    }

    pub fn is_loading(&self, screen: ScreenId) -> bool {
        match screen {
            ScreenId::Dashboard => self.dashboard.loading,
            ScreenId::Network => self.network.loading,
            ScreenId::Planner => self.planner.loading,
            ScreenId::Discovery => self.discovery.loading,
            ScreenId::Diagnostics => self.diagnostics.loading,
            ScreenId::CheckLan => self.checklan.loading,
            ScreenId::Smb => self.smb.loading,
            ScreenId::Firewall => self.firewall.loading,
            ScreenId::Drives => self.drives.loading,
            ScreenId::Naming => self.naming.loading,
            ScreenId::Logs => false,
            ScreenId::Settings => false,
            ScreenId::About => false,
        }
    }

    // --------------------------------------------------------------- loaders

    pub fn load_dashboard(&mut self) {
        if self.dashboard.loading {
            return;
        }
        self.dashboard.loading = true;
        self.dashboard.error = None;
        self.spawn(|ctx, tx| {
            let result = (|| -> Result<DashboardData, String> {
                let system = ctx
                    .platform
                    .system_info
                    .system_info()
                    .map_err(|e| e.to_string())?;
                let ip = ctx.primary_ip_config().map(|(_, _, cfg)| cfg);
                let results = ctx.diagnostics.run_all(None);
                let health = ctx.diagnostics.compute_health(&results);
                Ok(DashboardData {
                    system,
                    ip,
                    health,
                    diagnostics: results,
                })
            })();
            let _ = tx.send(TaskMessage::Dashboard(result));
        });
    }

    pub fn load_network(&mut self) {
        if self.network.loading {
            return;
        }
        self.network.loading = true;
        self.network.error = None;
        self.spawn(|ctx, tx| {
            let result = ctx
                .platform
                .network_config
                .adapters()
                .map_err(|e| e.to_string());
            // Reuse the Naming channel shape is not possible, so map via a generic
            // operation message: encode adapters into a dedicated variant.
            let _ = tx.send(match result {
                Ok(adapters) => TaskMessage::Operation {
                    label: "__adapters__".to_string(),
                    result: OperationResult::ok(
                        "ok",
                        Some(
                            adapters
                                .iter()
                                .map(|a| {
                                    format!(
                                        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                                        a.name,
                                        a.status,
                                        a.mac,
                                        a.ipv4.clone().unwrap_or_default(),
                                        a.prefix_length.map(|p| p.to_string()).unwrap_or_default(),
                                        a.gateway.clone().unwrap_or_default(),
                                        a.dns_servers.join(","),
                                        if a.dhcp_enabled { "1" } else { "0" },
                                        if a.is_primary { "1" } else { "0" }
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join("\n"),
                        ),
                    ),
                },
                Err(e) => TaskMessage::Operation {
                    label: "__adapters__".to_string(),
                    result: OperationResult::fail("error", Some(e), None),
                },
            });
        });
    }

    pub fn load_planner(&mut self) {
        self.planner.profiles = self.ctx.profiles.list();
        if self.planner.selected >= self.planner.profiles.len() {
            self.planner.selected = 0;
        }
        self.planner.plan = self
            .planner
            .profiles
            .get(self.planner.selected)
            .map(nanaininai_core::network::IpPlanner::plan_profile);
        self.planner.loading = false;
        self.planner.error = None;
    }

    pub fn load_logs(&mut self) {
        self.logs.entries = self.ctx.log.entries(self.settings.log_level);
    }

    fn load_firewall(&mut self) {
        if self.firewall.loading {
            return;
        }
        self.firewall.loading = true;
        self.firewall.error = None;
        self.spawn(|ctx, tx| {
            let result = {
                let fw = &ctx.platform.firewall;
                Ok((fw.status(), fw.required_rules()))
            };
            let _ = tx.send(TaskMessage::Firewall(result));
        });
    }

    fn load_smb(&mut self) {
        if self.smb.loading {
            return;
        }
        self.smb.loading = true;
        self.smb.error = None;
        self.spawn(|ctx, tx| {
            let result = {
                let status = ctx.platform.smb.status();
                match ctx.platform.shares.list_shares() {
                    Ok(shares) => Ok((status, shares, None)),
                    Err(e) => Ok((status, Vec::new(), Some(e.to_string()))),
                }
            };
            let _ = tx.send(TaskMessage::Smb(result));
        });
    }

    fn load_drives(&mut self) {
        if self.drives.loading {
            return;
        }
        self.drives.loading = true;
        self.drives.error = None;
        self.spawn(|ctx, tx| {
            let result = ctx
                .platform
                .drives
                .list_mapped_drives()
                .map_err(|e| e.to_string());
            let _ = tx.send(TaskMessage::Drives(result));
        });
    }

    fn load_naming(&mut self) {
        if self.naming.loading {
            return;
        }
        self.naming.loading = true;
        self.naming.error = None;
        self.spawn(|ctx, tx| {
            let result = (|| -> Result<(SystemInfo, WorkgroupInfo), String> {
                let system = ctx
                    .platform
                    .system_info
                    .system_info()
                    .map_err(|e| e.to_string())?;
                let workgroup =
                    ctx.platform
                        .system_info
                        .workgroup_info()
                        .unwrap_or(WorkgroupInfo {
                            workgroup: "?".to_string(),
                            is_domain_joined: false,
                            detail: "Workgroup information could not be read.".to_string(),
                        });
                Ok((system, workgroup))
            })();
            let _ = tx.send(TaskMessage::Naming(result));
        });
    }

    pub fn run_diagnostics(&mut self) {
        if self.diagnostics.loading {
            return;
        }
        self.diagnostics.loading = true;
        self.diagnostics.error = None;
        self.diagnostics.progress = "Running diagnostics...".to_string();
        self.spawn(|ctx, tx| {
            let progress_tx = tx.clone();
            let progress = move |r: &DiagnosticResult| {
                let _ = progress_tx.send(TaskMessage::Progress {
                    screen: ScreenId::Diagnostics,
                    line: format!("{} {}: {}", r.symbol(), r.title, r.message),
                });
            };
            let results = ctx.diagnostics.run_all_with_health(Some(&progress));
            let _ = tx.send(TaskMessage::Diagnostics(Ok(results)));
        });
    }

    pub fn run_scan(&mut self) {
        if self.discovery.loading {
            return;
        }
        let cidr_text = self.discovery.cidr.value.trim().to_string();
        let resolved = match self.ctx.resolve_scan_cidr(if cidr_text.is_empty() {
            None
        } else {
            Some(cidr_text.as_str())
        }) {
            Ok(c) => c,
            Err(e) => {
                self.discovery.error = Some(e.to_string());
                return;
            }
        };
        self.discovery.cidr.set(resolved.clone());
        self.discovery.loading = true;
        self.discovery.error = None;
        self.discovery.progress = format!("Scanning {resolved}...");
        self.discovery.devices.clear();
        self.discovery.selected = 0;
        let timeout = self.settings.scan_timeout_ms;
        self.spawn(move |ctx, tx| {
            let progress_tx = tx.clone();
            let progress = move |d: &LanDevice| {
                let _ = progress_tx.send(TaskMessage::Progress {
                    screen: ScreenId::Discovery,
                    line: format!("{}", d),
                });
            };
            let result = ctx
                .scan_subnet(&resolved, timeout, Some(&progress))
                .map_err(|e| e.to_string());
            let _ = tx.send(TaskMessage::Scan {
                cidr: resolved.clone(),
                result,
            });
        });
    }

    pub fn run_checklan(&mut self) {
        if self.checklan.loading {
            return;
        }
        self.checklan.loading = true;
        self.checklan.error = None;
        self.checklan.progress = "Starting LAN check...".to_string();
        self.spawn(|ctx, tx| {
            let progress_tx = tx.clone();
            let lines = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
            let sink = lines.clone();
            let progress = move |line: &str| {
                if let Ok(mut v) = sink.lock() {
                    v.push(line.to_string());
                }
                let _ = progress_tx.send(TaskMessage::Progress {
                    screen: ScreenId::CheckLan,
                    line: line.to_string(),
                });
            };
            let result = ctx.check_lan.check(None, Some(&progress));
            let _ = tx.send(TaskMessage::CheckLan(Ok(result)));
        });
    }

    pub fn set_screen(&mut self, id: ScreenId) {
        self.active = id;
        self.menu_index = ScreenId::ALL.iter().position(|s| *s == id).unwrap_or(0);
        self.focus_content = false;
        self.modal = None;
        self.enter_screen(id);
    }

    fn enter_screen(&mut self, id: ScreenId) {
        match id {
            ScreenId::Dashboard => {
                if !self.dashboard.loaded_once && !self.dashboard.loading {
                    self.load_dashboard();
                }
            }
            ScreenId::Network => {
                if self.settings.auto_load || self.network.adapters.is_empty() {
                    self.load_network();
                }
            }
            ScreenId::Planner => self.load_planner(),
            ScreenId::Discovery => {
                if self.discovery.cidr.value.is_empty() {
                    match self.ctx.resolve_scan_cidr(None) {
                        Ok(c) => self.discovery.cidr.set(c),
                        Err(_) => self.discovery.cidr.set("192.168.10.0/24"),
                    }
                }
            }
            ScreenId::Diagnostics => {
                if !self.diagnostics.loaded_once && !self.diagnostics.loading {
                    self.run_diagnostics();
                }
            }
            ScreenId::CheckLan => {}
            ScreenId::Smb => {
                if self.settings.auto_load && !self.smb.loading {
                    self.load_smb();
                }
            }
            ScreenId::Firewall => {
                if self.settings.auto_load && !self.firewall.loading {
                    self.load_firewall();
                }
            }
            ScreenId::Drives => {
                if self.settings.auto_load && !self.drives.loading {
                    self.load_drives();
                }
            }
            ScreenId::Naming => {
                if self.settings.auto_load && !self.naming.loading {
                    self.load_naming();
                }
            }
            ScreenId::Logs => self.load_logs(),
            ScreenId::Settings | ScreenId::About => {}
        }
    }

    pub fn refresh_current(&mut self) {
        match self.active {
            ScreenId::Dashboard => {
                self.dashboard.loaded_once = false;
                self.load_dashboard();
            }
            ScreenId::Network => {
                self.network.adapters.clear();
                self.load_network();
            }
            ScreenId::Planner => self.load_planner(),
            ScreenId::Discovery => {}
            ScreenId::Diagnostics => self.run_diagnostics(),
            ScreenId::CheckLan => {}
            ScreenId::Smb => self.load_smb(),
            ScreenId::Firewall => self.load_firewall(),
            ScreenId::Drives => self.load_drives(),
            ScreenId::Naming => self.load_naming(),
            ScreenId::Logs => self.load_logs(),
            ScreenId::Settings | ScreenId::About => {}
        }
    }

    // ------------------------------------------------------------- modal flow

    /// Requests a mutating action: elevation gate -> confirmation dialog.
    pub fn request(&mut self, title: &str, plan: &OperationPlan, action: PendingAction) {
        if action.mutates() && !self.ctx.is_elevated() {
            self.modal = Some(Modal::Elevation {
                reason: Some(format!("Requested action: {title}")),
            });
            return;
        }
        let mut body = plan.render(false);
        body.push_str("\nApply these changes?");
        self.modal = Some(Modal::Confirm {
            title: title.to_string(),
            body,
            action,
        });
    }

    pub fn show_message(&mut self, title: &str, body: impl Into<String>, error: bool) {
        self.modal = Some(Modal::Message {
            title: title.to_string(),
            body: body.into(),
            error,
        });
    }

    /// Executes a confirmed action on a worker thread.
    pub fn execute_action(&mut self, action: PendingAction, dry_run: bool) {
        match action {
            PendingAction::TestShare { target, write } => self.run_test_share(target, write),
            PendingAction::SaveReport { path, text } => {
                self.pending_tasks += 1;
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let result = std::fs::write(&path, text)
                        .map(|()| path.clone())
                        .map_err(|e| format!("Could not write {path}: {e}"));
                    let _ = tx.send(TaskMessage::ReportSaved(result));
                });
            }
            other => self.execute_mutating(other, dry_run),
        }
    }

    fn execute_mutating(&mut self, action: PendingAction, dry_run: bool) {
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        self.pending_tasks += 1;
        std::thread::spawn(move || {
            let op = if dry_run {
                OperationContext::dry_run()
            } else {
                OperationContext::confirmed()
            };
            let outcome =
                std::panic::catch_unwind(AssertUnwindSafe(|| perform_action(&ctx, &action, &op)));
            match outcome {
                Ok((label, result)) => {
                    let _ = tx.send(TaskMessage::Operation { label, result });
                }
                Err(_) => {
                    let _ = tx.send(TaskMessage::Panicked(
                        "The operation failed unexpectedly.".to_string(),
                    ));
                }
            }
        });
    }

    pub fn run_test_share(&mut self, target: String, write: bool) {
        self.pending_tasks += 1;
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
                ctx.platform.shares.test_share(&target, write)
            }));
            match result {
                Ok(r) => {
                    let _ = tx.send(TaskMessage::ShareTest {
                        title: format!("Share test: {target}"),
                        ok: r.success,
                        body: r.render(),
                    });
                }
                Err(_) => {
                    let _ = tx.send(TaskMessage::Panicked(
                        "The share test failed unexpectedly.".to_string(),
                    ));
                }
            }
        });
    }

    fn handle_message(&mut self, msg: TaskMessage) {
        match msg {
            TaskMessage::Progress { screen, line } => {
                match screen {
                    ScreenId::Diagnostics => self.diagnostics.progress = line,
                    ScreenId::Discovery => self.discovery.progress = line,
                    ScreenId::CheckLan => self.checklan.progress = line,
                    _ => {}
                }
                return;
            }
            TaskMessage::Panicked(text) => {
                self.pending_tasks = self.pending_tasks.saturating_sub(1);
                self.show_message("Background task", text, true);
                return;
            }
            _ => {
                self.pending_tasks = self.pending_tasks.saturating_sub(1);
            }
        }
        match msg {
            TaskMessage::Dashboard(result) => {
                self.dashboard.loading = false;
                self.dashboard.loaded_once = true;
                match result {
                    Ok(data) => {
                        self.dashboard.system = Some(data.system);
                        self.dashboard.ip = data.ip;
                        self.dashboard.health = Some(data.health);
                        self.dashboard.diagnostics = data.diagnostics;
                        self.dashboard.error = None;
                    }
                    Err(e) => self.dashboard.error = Some(e),
                }
            }
            TaskMessage::Diagnostics(result) => {
                self.diagnostics.loading = false;
                self.diagnostics.loaded_once = true;
                match result {
                    Ok((results, health)) => {
                        if self.diagnostics.selected >= results.len() {
                            self.diagnostics.selected = 0;
                        }
                        self.diagnostics.results = results;
                        self.diagnostics.health = Some(health);
                        self.diagnostics.error = None;
                    }
                    Err(e) => self.diagnostics.error = Some(e),
                }
            }
            TaskMessage::Scan { cidr, result } => {
                self.discovery.loading = false;
                match result {
                    Ok(devices) => {
                        self.discovery.devices = devices;
                        self.discovery.selected = 0;
                        self.discovery.scanned = true;
                        self.discovery.error = None;
                        self.discovery.progress = format!("Scan of {cidr} complete.");
                    }
                    Err(e) => {
                        self.discovery.error = Some(e);
                        self.discovery.progress.clear();
                    }
                }
            }
            TaskMessage::CheckLan(result) => {
                self.checklan.loading = false;
                match result {
                    Ok(report) => {
                        self.checklan.report = Some(report);
                        self.checklan.error = None;
                        self.checklan.scroll = 0;
                    }
                    Err(e) => self.checklan.error = Some(e),
                }
            }
            TaskMessage::Firewall(result) => {
                self.firewall.loading = false;
                match result {
                    Ok((status, rules)) => {
                        self.firewall.status = Some(status);
                        self.firewall.rules = rules;
                        if self.firewall.selected >= self.firewall.rules.len() {
                            self.firewall.selected = 0;
                        }
                        self.firewall.error = None;
                    }
                    Err(e) => self.firewall.error = Some(e),
                }
            }
            TaskMessage::Smb(result) => {
                self.smb.loading = false;
                match result {
                    Ok((status, shares, shares_note)) => {
                        self.smb.status = Some(status);
                        self.smb.shares = shares;
                        self.smb.shares_note = shares_note;
                        if self.smb.selected >= self.smb.shares.len() {
                            self.smb.selected = 0;
                        }
                        self.smb.error = None;
                    }
                    Err(e) => self.smb.error = Some(e),
                }
            }
            TaskMessage::Drives(result) => {
                self.drives.loading = false;
                match result {
                    Ok(drives) => {
                        self.drives.drives = drives;
                        if self.drives.selected >= self.drives.drives.len() {
                            self.drives.selected = 0;
                        }
                        self.drives.error = None;
                    }
                    Err(e) => self.drives.error = Some(e),
                }
            }
            TaskMessage::Naming(result) => {
                self.naming.loading = false;
                match result {
                    Ok((info, workgroup)) => {
                        self.naming.new_name.set(info.computer_name.clone());
                        self.naming.info = Some(info);
                        self.naming.workgroup = Some(workgroup);
                        self.naming.error = None;
                    }
                    Err(e) => self.naming.error = Some(e),
                }
            }
            TaskMessage::Operation { label, result } => {
                if label == "__adapters__" {
                    if let Some(details) = result.details.as_deref() {
                        let adapters = parse_adapters(details);
                        self.network.adapters = adapters;
                        if self.network.selected >= self.network.adapters.len() {
                            self.network.selected = 0;
                        }
                        self.network.error = None;
                        self.network.fill_fields_from_selected();
                    } else {
                        self.network.error = Some(result.message.clone());
                    }
                    return;
                }
                let error = !result.success;
                let mut body = result.message.clone();
                if let Some(details) = result.details.as_deref().filter(|d| !d.is_empty()) {
                    body.push_str("\n\n");
                    body.push_str(details);
                }
                self.show_message(&label, body, error);
                self.refresh_current();
            }
            TaskMessage::ShareTest { title, ok, body } => {
                self.show_message(&title, body, !ok);
            }
            TaskMessage::ReportSaved(result) => match result {
                Ok(path) => {
                    self.show_message("Report saved", format!("Saved report to:\n{path}"), false)
                }
                Err(e) => self.show_message("Report not saved", e, true),
            },
            TaskMessage::Progress { .. } | TaskMessage::Panicked(_) => {}
        }
    }

    // ------------------------------------------------------------ key events

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }
        if self.modal.is_some() {
            self.handle_modal_key(key);
            return;
        }
        match key.code {
            KeyCode::Char('?') => {
                self.modal = Some(Modal::Help {
                    title: self.active.title().to_string(),
                    body: self.active.help().to_string(),
                });
                return;
            }
            KeyCode::Tab | KeyCode::BackTab => {
                if self.focus_content
                    && self.active == ScreenId::Smb
                    && self.smb.testing
                    && key.code == KeyCode::Tab
                {
                    self.smb.test_write = !self.smb.test_write;
                    return;
                }
                self.focus_content = !self.focus_content;
                return;
            }
            KeyCode::F(5) => {
                if self.active == ScreenId::Planner {
                    self.load_planner();
                } else if self.active == ScreenId::Logs {
                    self.load_logs();
                } else {
                    self.refresh_current();
                }
                return;
            }
            _ => {}
        }
        if !self.focus_content {
            self.handle_sidebar_key(key);
            return;
        }
        match key.code {
            KeyCode::Esc => {
                // Screens may consume Esc first (leave edit mode), otherwise
                // Esc returns focus to the sidebar.
                if !self.screen_escape() {
                    self.focus_content = false;
                }
            }
            _ => match self.active {
                ScreenId::Dashboard => {
                    if matches!(key.code, KeyCode::Char('r'))
                        && !key.modifiers.contains(KeyModifiers::CONTROL)
                    {
                        self.refresh_current();
                    }
                }
                ScreenId::Network => self.network_key(key),
                ScreenId::Planner => self.planner_key(key),
                ScreenId::Discovery => self.discovery_key(key),
                ScreenId::Diagnostics => self.diagnostics_key(key),
                ScreenId::CheckLan => self.checklan_key(key),
                ScreenId::Smb => self.smb_key(key),
                ScreenId::Firewall => self.firewall_key(key),
                ScreenId::Drives => self.drives_key(key),
                ScreenId::Naming => self.naming_key(key),
                ScreenId::Logs => self.logs_key(key),
                ScreenId::Settings => self.settings_key(key),
                ScreenId::About => {}
            },
        }
    }

    /// Gives the active screen a chance to consume Esc (edit modes). Returns
    /// true when the key was consumed by the screen.
    fn screen_escape(&mut self) -> bool {
        match self.active {
            ScreenId::Network => {
                if self.network.editing {
                    self.network.editing = false;
                    true
                } else {
                    false
                }
            }
            ScreenId::Discovery => {
                if self.discovery.editing_cidr {
                    self.discovery.editing_cidr = false;
                    true
                } else {
                    false
                }
            }
            ScreenId::Planner => {
                if self.planner.editing {
                    self.planner.editing = false;
                    true
                } else {
                    false
                }
            }
            ScreenId::Smb => {
                if self.smb.testing {
                    self.smb.testing = false;
                    true
                } else if self.smb.creating {
                    self.smb.creating = false;
                    true
                } else {
                    false
                }
            }
            ScreenId::Drives => {
                if self.drives.mapping {
                    self.drives.mapping = false;
                    true
                } else {
                    false
                }
            }
            ScreenId::Naming if self.naming.editing => {
                self.naming.editing = false;
                true
            }
            _ => false,
        }
    }

    fn handle_sidebar_key(&mut self, key: KeyEvent) {
        let count = ScreenId::ALL.len();
        match key.code {
            KeyCode::Up => self.menu_index = (self.menu_index + count - 1) % count,
            KeyCode::Down => self.menu_index = (self.menu_index + 1) % count,
            KeyCode::Enter | KeyCode::Right => {
                let id = ScreenId::ALL[self.menu_index % count];
                self.set_screen(id);
                self.focus_content = true;
            }
            KeyCode::Char(c @ '1'..='9') => {
                let idx = (c as u8 - b'1') as usize;
                if idx < count {
                    self.set_screen(ScreenId::ALL[idx]);
                }
            }
            KeyCode::Char('q') => self.modal = Some(Modal::ConfirmQuit),
            KeyCode::Char('e') | KeyCode::Char('E') => {
                self.modal = Some(Modal::Elevation { reason: None });
            }
            _ => {}
        }
    }

    fn handle_modal_key(&mut self, key: KeyEvent) {
        let modal = match self.modal.take() {
            Some(m) => m,
            None => return,
        };
        match modal {
            Modal::Confirm {
                title,
                body,
                action,
            } => match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                    self.execute_action(action, false);
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    // Declined: close the dialog without applying anything.
                    let _ = (&title, &body);
                }
                _ => {
                    self.modal = Some(Modal::Confirm {
                        title,
                        body,
                        action,
                    });
                }
            },
            Modal::Message { .. } => {
                if matches!(
                    key.code,
                    KeyCode::Enter
                        | KeyCode::Esc
                        | KeyCode::Char(' ')
                        | KeyCode::Char('y')
                        | KeyCode::Char('Y')
                ) {
                    // closed
                } else {
                    // ignore other keys, keep the message until dismissed
                }
            }
            Modal::Elevation { reason } => match key.code {
                KeyCode::Char('r') | KeyCode::Char('R') => {
                    if self.ctx.is_elevated() {
                        self.show_message(
                            "Administrator mode",
                            "This session is already running as Administrator.",
                            false,
                        );
                    } else {
                        use nanaininai_core::abstractions::RestartOutcome;
                        match self.ctx.platform.elevation.restart_as_admin("") {
                            RestartOutcome::Started => {
                                self.should_quit = true;
                            }
                            RestartOutcome::DeclinedByUser => self.show_message(
                                "Elevation cancelled",
                                "The Windows elevation prompt was declined. No changes were made.",
                                false,
                            ),
                            RestartOutcome::Failed => self.show_message(
                                "Elevation failed",
                                "Nanaininai could not restart as Administrator. You can continue in read-only mode.",
                                true,
                            ),
                        }
                    }
                }
                KeyCode::Char('c') | KeyCode::Char('C') => {
                    // Continue in read-only mode: close the dialog.
                }
                KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => {
                    // Cancel: stay in limited mode without quitting.
                }
                _ => {
                    self.modal = Some(Modal::Elevation { reason });
                }
            },
            Modal::Help { title, body } => {
                if !matches!(key.code, KeyCode::Esc | KeyCode::Enter) {
                    self.modal = Some(Modal::Help { title, body });
                }
            }
            Modal::ConfirmQuit => match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => self.should_quit = true,
                _ => {}
            },
        }
    }

    // ------------------------------------------------------ screen handlers

    fn network_key(&mut self, key: KeyEvent) {
        use nanaininai_core::models::IpConfigMode;
        use nanaininai_core::network::{IpMath, IpValidator};
        const ROWS: usize = 12;
        let st = &mut self.network;
        if st.editing {
            let handled = st
                .fields
                .get_mut(st.focus.saturating_sub(1))
                .map(|f| f.handle_key(key))
                .unwrap_or(false);
            if handled {
                return;
            }
            if matches!(key.code, KeyCode::Enter | KeyCode::Esc) {
                st.editing = false;
            }
            return;
        }
        match key.code {
            KeyCode::Up => st.focus = (st.focus + ROWS - 1) % ROWS,
            KeyCode::Down => st.focus = (st.focus + 1) % ROWS,
            KeyCode::Left if st.focus == 0 && !st.adapters.is_empty() => {
                st.selected = (st.selected + st.adapters.len() - 1) % st.adapters.len();
                st.fill_fields_from_selected();
            }
            KeyCode::Right if st.focus == 0 && !st.adapters.is_empty() => {
                st.selected = (st.selected + 1) % st.adapters.len();
                st.fill_fields_from_selected();
            }
            KeyCode::Left | KeyCode::Right if st.focus == 6 => {
                st.dhcp = !st.dhcp;
                st.validation = None;
                st.plan = None;
            }
            _ => {}
        }
        let mut activate: Option<char> = None;
        if st.focus >= 1 && st.focus <= 5 {
            if key.code == KeyCode::Enter {
                st.editing = true;
                return;
            }
        } else if key.code == KeyCode::Enter {
            activate = Some(match st.focus {
                0 => 'f',
                6 => 'm',
                7 => 'v',
                8 => 'p',
                9 => 'a',
                10 => 'd',
                11 => 'r',
                _ => return,
            });
        }
        if activate.is_none() {
            if let KeyCode::Char(c) = key.code {
                let c = c.to_ascii_lowercase();
                if matches!(c, 'f' | 'm' | 'v' | 'p' | 'a' | 'd' | 'r') {
                    activate = Some(c);
                }
            }
        }
        let Some(cmd) = activate else { return };

        let adapter_name = st.selected_adapter().map(|a| a.name.clone());
        // Same as the original TUI: the configured address is not checked for a
        // conflict against the adapter's own current address.
        let known: Vec<String> = Vec::new();
        match cmd {
            'm' => {
                st.dhcp = !st.dhcp;
                st.validation = None;
                st.plan = None;
            }
            'f' => st.fill_fields_from_selected(),
            'r' => {
                if let Some(name) = adapter_name {
                    match self.ctx.platform.network_config.capture_rollback(&name) {
                        Ok(Some(snapshot)) => st.rollback_text = Some(snapshot.render()),
                        Ok(None) => st.rollback_text = Some("No backup available yet.".to_string()),
                        Err(e) => st.rollback_text = Some(format!("Rollback snapshot failed: {e}")),
                    }
                }
            }
            'v' | 'p' | 'a' | 'd' => {
                if st.dhcp {
                    let mut plan = OperationPlan::new("Switch adapter to DHCP");
                    if let Some(name) = &adapter_name {
                        plan.add_change(
                            "IPv4",
                            format!("Configure adapter '{name}' to obtain IPv4 and DNS automatically (DHCP)"),
                        );
                        plan.add_change(
                            "Verification",
                            "Re-read adapter configuration after applying".to_string(),
                        );
                    }
                    match cmd {
                        'v' => {
                            st.result = Some("DHCP mode: no static values to validate.".to_string())
                        }
                        'p' => st.plan = Some(plan),
                        'a' => {
                            if let Some(name) = adapter_name {
                                self.request(
                                    "Apply DHCP configuration",
                                    &plan,
                                    PendingAction::ApplyDhcp { adapter: name },
                                );
                            } else {
                                self.show_message("Network", "No adapter selected.", true);
                            }
                        }
                        'd' => {
                            if let Some(name) = adapter_name {
                                st.result = Some(plan.render(true));
                                self.execute_action(
                                    PendingAction::ApplyDhcp { adapter: name },
                                    true,
                                );
                            }
                        }
                        _ => {}
                    }
                    return;
                }
                let address = st.fields[0].value.trim().to_string();
                let prefix_text = st.fields[1].value.trim().to_string();
                let gateway = st.fields[2].value.trim().to_string();
                let dns = st.fields[3].value.trim().to_string();
                let alt_dns = st.fields[4].value.trim().to_string();

                let mut errors: Vec<String> = Vec::new();
                let parse_prefix = |text: &str| -> Option<u8> {
                    if !text.starts_with('/') && !text.contains('.') {
                        // Bare prefix length such as "24" (as shown by adapters).
                        text.parse::<u8>().ok().filter(|p| *p <= 32)
                    } else {
                        IpMath::try_parse_prefix(text)
                    }
                };
                let prefix = if prefix_text.is_empty() {
                    st.selected_adapter()
                        .and_then(|a| a.prefix_length)
                        .map(|p| p as u8)
                        .unwrap_or(24)
                } else {
                    match parse_prefix(&prefix_text) {
                        Some(p) => p,
                        None => {
                            errors.push(format!(
                                "'{prefix_text}' is not a valid prefix (0-32) or subnet mask."
                            ));
                            24
                        }
                    }
                };
                let cfg = IpConfig {
                    mode: IpConfigMode::Static,
                    address: Some(address.clone()),
                    prefix_length: prefix as i32,
                    gateway: if gateway.is_empty() {
                        None
                    } else {
                        Some(gateway.clone())
                    },
                    preferred_dns: if dns.is_empty() {
                        None
                    } else {
                        Some(dns.clone())
                    },
                    alternate_dns: if alt_dns.is_empty() {
                        None
                    } else {
                        Some(alt_dns.clone())
                    },
                };
                let mut validation = IpValidator::validate_static(&cfg, Some(&known));
                for e in errors {
                    validation.add_error(e);
                }
                let adapter_display = adapter_name
                    .clone()
                    .unwrap_or_else(|| "Ethernet".to_string());
                let plan = self
                    .ctx
                    .platform
                    .network_config
                    .build_apply_plan(&adapter_display, &cfg)
                    .unwrap_or_default();
                match cmd {
                    'v' => {
                        st.validation = Some(validation);
                        st.result = None;
                    }
                    'p' => {
                        st.validation = Some(validation);
                        st.plan = Some(plan);
                    }
                    'a' => {
                        st.validation = Some(validation.clone());
                        st.plan = Some(plan.clone());
                        if !validation.is_valid() {
                            let text = validation.render();
                            self.show_message("Validation failed", text, true);
                        } else if let Some(name) = adapter_name {
                            self.request(
                                "Apply static IPv4 configuration",
                                &plan,
                                PendingAction::ApplyIp {
                                    adapter: name,
                                    config: cfg,
                                },
                            );
                        } else {
                            self.show_message("Network", "No adapter selected.", true);
                        }
                    }
                    'd' => {
                        if !validation.is_valid() {
                            let text = validation.render();
                            self.show_message("Validation failed", text, true);
                        } else if let Some(name) = adapter_name {
                            st.result = Some(plan.render(true));
                            self.execute_action(
                                PendingAction::ApplyIp {
                                    adapter: name,
                                    config: cfg,
                                },
                                true,
                            );
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn planner_key(&mut self, key: KeyEvent) {
        let st = &mut self.planner;
        if st.editing {
            match key.code {
                KeyCode::Up => {
                    st.field_idx = (st.field_idx + st.fields.len() - 1) % st.fields.len()
                }
                KeyCode::Down => st.field_idx = (st.field_idx + 1) % st.fields.len(),
                KeyCode::Enter | KeyCode::Esc => st.editing = false,
                _ => {
                    if let Some(field) = st.fields.get_mut(st.field_idx) {
                        field.handle_key(key);
                    }
                }
            }
            return;
        }
        match key.code {
            KeyCode::Up if !st.profiles.is_empty() => {
                st.selected = (st.selected + st.profiles.len() - 1) % st.profiles.len();
                self.load_planner_selection();
            }
            KeyCode::Down if !st.profiles.is_empty() => {
                st.selected = (st.selected + 1) % st.profiles.len();
                self.load_planner_selection();
            }
            KeyCode::Enter | KeyCode::Char('p') => {
                st.plan = st
                    .profiles
                    .get(st.selected)
                    .map(nanaininai_core::network::IpPlanner::plan_profile);
            }
            KeyCode::Char('e') => {
                st.begin_edit();
                if !st.editing {
                    self.show_message(
                        "IP Planner",
                        "No profile selected. Press [n] to create one.",
                        true,
                    );
                }
            }
            KeyCode::Char('n') => {
                let mut base = st.profiles.get(st.selected).cloned().unwrap_or_default();
                base.name = "NEW-PROFILE".to_string();
                st.profiles.push(base);
                st.selected = st.profiles.len() - 1;
                st.begin_edit();
            }
            KeyCode::Char('s') => self.save_edited_profile(),
            KeyCode::Char('x') => {
                let Some(profile) = st.profiles.get(st.selected).cloned() else {
                    return;
                };
                let mut plan = OperationPlan::new(format!("Delete LAN profile '{}'", profile.name));
                plan.requires_admin = false;
                plan.add_change(
                    "Profiles",
                    format!(
                        "Remove profile '{}' from {}",
                        profile.name,
                        self.ctx.profiles.file_path().display()
                    ),
                );
                self.request(
                    "Delete profile",
                    &plan,
                    PendingAction::RemoveProfile { name: profile.name },
                );
            }
            _ => {}
        }
    }

    fn save_edited_profile(&mut self) {
        let profile = match self.planner.build_profile() {
            Ok(p) => p,
            Err(e) => {
                self.show_message("Profile not saved", e, true);
                return;
            }
        };
        let plan = nanaininai_core::network::IpPlanner::plan_profile(&profile);
        if !plan.is_valid() {
            self.show_message("Profile not saved", plan.validation.render(), true);
            return;
        }
        let plan = profile_save_plan(&self.ctx, &profile);
        self.planner.editing = false;
        self.request(
            "Save profile",
            &plan,
            PendingAction::SaveProfile { profile },
        );
    }

    fn load_planner_selection(&mut self) {
        let st = &mut self.planner;
        st.plan = st
            .profiles
            .get(st.selected)
            .map(nanaininai_core::network::IpPlanner::plan_profile);
        st.error = None;
    }

    fn discovery_key(&mut self, key: KeyEvent) {
        if self.discovery.editing_cidr {
            if self.discovery.cidr.handle_key(key) {
                return;
            }
            if key.code == KeyCode::Enter {
                self.discovery.editing_cidr = false;
                self.run_scan();
            }
            return;
        }
        match key.code {
            KeyCode::Up if !self.discovery.devices.is_empty() => {
                self.discovery.selected = (self.discovery.selected + self.discovery.devices.len()
                    - 1)
                    % self.discovery.devices.len();
            }
            KeyCode::Down if !self.discovery.devices.is_empty() => {
                self.discovery.selected =
                    (self.discovery.selected + 1) % self.discovery.devices.len();
            }
            KeyCode::Char('c') => self.discovery.editing_cidr = true,
            KeyCode::Char('s') => self.run_scan(),
            _ => {}
        }
    }

    fn diagnostics_key(&mut self, key: KeyEvent) {
        let st = &mut self.diagnostics;
        match key.code {
            KeyCode::Up if !st.results.is_empty() => {
                st.selected = (st.selected + st.results.len() - 1) % st.results.len();
            }
            KeyCode::Down if !st.results.is_empty() => {
                st.selected = (st.selected + 1) % st.results.len();
            }
            KeyCode::Char('r') => self.run_diagnostics(),
            KeyCode::Char('f') | KeyCode::Char('d') => {
                let Some(result) = st.results.get(st.selected).cloned() else {
                    return;
                };
                let Some(fix_id) = result.fix_id.clone() else {
                    self.show_message(
                        "Diagnostics",
                        format!("'{}' has no automatic fix.", result.title),
                        false,
                    );
                    return;
                };
                let plan = self.ctx.fixes.build_plan(&fix_id);
                if key.code == KeyCode::Char('d') {
                    self.execute_action(PendingAction::Fix { fix_id }, true);
                } else {
                    self.request(&plan.title.clone(), &plan, PendingAction::Fix { fix_id });
                }
            }
            _ => {}
        }
    }

    fn checklan_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Up => self.checklan.scroll = self.checklan.scroll.saturating_sub(1),
            KeyCode::Down => self.checklan.scroll = self.checklan.scroll.saturating_add(1),
            KeyCode::PageUp => self.checklan.scroll = self.checklan.scroll.saturating_sub(15),
            KeyCode::PageDown => self.checklan.scroll = self.checklan.scroll.saturating_add(15),
            KeyCode::Char('r') => self.run_checklan(),
            KeyCode::Char('s') => {
                let Some(report) = &self.checklan.report else {
                    self.show_message(
                        "Check LAN",
                        "Run the LAN check before saving a report.",
                        false,
                    );
                    return;
                };
                let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                let dir = std::env::var_os("USERPROFILE")
                    .map(std::path::PathBuf::from)
                    .map(|p| p.join("Desktop"))
                    .filter(|p| p.is_dir())
                    .unwrap_or_else(|| {
                        std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
                    });
                let path = dir.join(format!("lan-report-{stamp}.txt"));
                let text = report.render();
                self.execute_action(
                    PendingAction::SaveReport {
                        path: path.display().to_string(),
                        text,
                    },
                    false,
                );
            }
            _ => {}
        }
    }

    fn firewall_key(&mut self, key: KeyEvent) {
        let st = &mut self.firewall;
        match key.code {
            KeyCode::Up if !st.rules.is_empty() => {
                st.selected = (st.selected + st.rules.len() - 1) % st.rules.len();
            }
            KeyCode::Down if !st.rules.is_empty() => {
                st.selected = (st.selected + 1) % st.rules.len();
            }
            KeyCode::Char('r') => self.load_firewall(),
            KeyCode::Char('e') | KeyCode::Char('d') => {
                let Some((display, rule)) = st.rules.get(st.selected).cloned() else {
                    self.show_message("Firewall", "No rule selected.", true);
                    return;
                };
                let Some(rule) = rule else {
                    self.show_message(
                        "Firewall",
                        format!(
                            "Rule '{display}' was not found on this system. No changes were made."
                        ),
                        true,
                    );
                    return;
                };
                if rule.enabled {
                    self.show_message(
                        "Firewall",
                        format!("Rule '{}' is already enabled.", rule.name),
                        false,
                    );
                    return;
                }
                let mut plan = OperationPlan::new(format!("Enable firewall rule '{}'", rule.name));
                plan.requires_admin = true;
                plan.warning = "Only this specific inbound rule is enabled. Firewall profiles are not changed.".to_string();
                plan.add_change(
                    "Firewall",
                    format!(
                        "Enable inbound rule '{}' (group: {})",
                        rule.name, rule.group
                    ),
                );
                plan.add_change(
                    "Verification",
                    "Re-read rule and profile status after applying".to_string(),
                );
                if key.code == KeyCode::Char('d') {
                    self.execute_action(PendingAction::EnableRule { name: rule.name }, true);
                } else {
                    self.request(
                        "Enable firewall rule",
                        &plan,
                        PendingAction::EnableRule { name: rule.name },
                    );
                }
            }
            KeyCode::Char('m') => {
                let all_on = st
                    .status
                    .as_ref()
                    .map(|s| s.domain_enabled && s.private_enabled && s.public_enabled)
                    .unwrap_or(false);
                let enable = !all_on;
                let mut plan = OperationPlan::new(if enable {
                    "Turn ON Windows Firewall for all profiles"
                } else {
                    "Turn OFF Windows Firewall for ALL profiles"
                });
                plan.requires_admin = true;
                if enable {
                    plan.warning = "All three firewall profiles will be enabled.".to_string();
                    plan.add_change(
                        "Firewall",
                        "Enable Domain, Private and Public firewall profiles",
                    );
                } else {
                    plan.warning = "This disables the Windows Firewall for Domain, Private and Public networks and exposes this PC to network attacks.".to_string();
                    plan.add_change(
                        "Firewall",
                        "DISABLE Domain, Private and Public firewall profiles",
                    );
                }
                self.request(
                    if enable {
                        "Enable firewall"
                    } else {
                        "Disable firewall (all profiles)"
                    },
                    &plan,
                    PendingAction::SetAllProfiles { enabled: enable },
                );
            }
            _ => {}
        }
    }

    fn drives_key(&mut self, key: KeyEvent) {
        if self.drives.mapping {
            let st = &mut self.drives;
            match key.code {
                KeyCode::Up => st.field_idx = (st.field_idx + 3 - 1) % 3,
                KeyCode::Down => st.field_idx = (st.field_idx + 1) % 3,
                KeyCode::Enter if st.field_idx == 2 => st.persistent = !st.persistent,
                KeyCode::Left | KeyCode::Right if st.field_idx == 2 => {
                    st.persistent = !st.persistent
                }
                KeyCode::Enter => self.submit_map_drive(),
                _ => {
                    if st.field_idx < 2 {
                        if let Some(field) = st.fields.get_mut(st.field_idx) {
                            field.handle_key(key);
                        }
                    }
                }
            }
            return;
        }
        match key.code {
            KeyCode::Up if !self.drives.drives.is_empty() => {
                self.drives.selected = (self.drives.selected + self.drives.drives.len() - 1)
                    % self.drives.drives.len();
            }
            KeyCode::Down if !self.drives.drives.is_empty() => {
                self.drives.selected = (self.drives.selected + 1) % self.drives.drives.len();
            }
            KeyCode::Char('r') => self.load_drives(),
            KeyCode::Char('m') => {
                self.drives.ensure_fields();
                self.drives.mapping = true;
                self.drives.field_idx = 0;
                self.drives.fields[0].set("Z:");
                self.drives.fields[1].set(r"\\192.168.10.10\Share");
                self.drives.persistent = true;
            }
            KeyCode::Char('x') => {
                let Some(drive) = self.drives.drives.get(self.drives.selected).cloned() else {
                    self.show_message("Network Drives", "No mapped drive selected.", false);
                    return;
                };
                let mut plan =
                    OperationPlan::new(format!("Disconnect network drive {}", drive.letter));
                plan.requires_admin = false;
                plan.add_change(
                    "Drive",
                    format!(
                        "Disconnect {} (currently mapped to {})",
                        drive.letter, drive.remote_path
                    ),
                );
                self.request(
                    "Disconnect drive",
                    &plan,
                    PendingAction::UnmapDrive {
                        letter: drive.letter,
                    },
                );
            }
            _ => {}
        }
    }

    fn submit_map_drive(&mut self) {
        let st = &mut self.drives;
        let mut letter = st.fields[0].value.trim().to_uppercase();
        if letter.len() == 1 {
            letter.push(':');
        }
        let remote = st.fields[1].value.trim().to_string();
        let persistent = st.persistent;
        if !StrictInput::is_valid_drive_letter(&letter) {
            let msg = "Drive letter must be a single letter D-Z, e.g. Z: (A-C are not allowed)."
                .to_string();
            self.show_message("Map network drive", msg, true);
            return;
        }
        if !StrictInput::is_valid_unc_path(&remote) {
            let msg = r"Remote path must be a UNC path such as \\server\share.".to_string();
            self.show_message("Map network drive", msg, true);
            return;
        }
        let mut plan = OperationPlan::new(format!("Map {letter} to {remote}"));
        plan.requires_admin = false;
        plan.warning = "The connection uses the current Windows logon credentials. Windows may prompt for credentials when connecting.".to_string();
        plan.add_change("Drive", format!("Map {letter} -> {remote}"));
        plan.add_change(
            "Persistence",
            if persistent {
                "Reconnect at sign-in (persistent)".to_string()
            } else {
                "Session only (not persistent)".to_string()
            },
        );
        st.mapping = false;
        self.request(
            "Map network drive",
            &plan,
            PendingAction::MapDrive {
                letter,
                remote,
                persistent,
            },
        );
    }

    fn naming_key(&mut self, key: KeyEvent) {
        if self.naming.editing {
            if self.naming.new_name.handle_key(key) {
                return;
            }
            if key.code == KeyCode::Enter {
                self.naming.editing = false;
                self.submit_rename();
            }
            return;
        }
        match key.code {
            KeyCode::Char('e') => {
                self.naming.editing = true;
            }
            KeyCode::Char('a') => self.submit_rename(),
            _ => {}
        }
    }

    fn submit_rename(&mut self) {
        let name = self.naming.new_name.value.trim().to_string();
        let Some(info) = self.naming.info.clone() else {
            self.show_message(
                "Computer Naming",
                "System information is not loaded yet.",
                true,
            );
            return;
        };
        if name.eq_ignore_ascii_case(&info.computer_name) {
            self.show_message(
                "Computer Naming",
                "The new name is the same as the current name. No changes were made.",
                false,
            );
            return;
        }
        if !StrictInput::is_valid_computer_name(&name) {
            self.show_message(
                "Computer Naming",
                "Invalid computer name.\n\nUse 1-15 characters: letters, digits and hyphens only. The name must not be all digits and must not contain spaces or special characters.",
                true,
            );
            return;
        }
        let mut plan = OperationPlan::new(format!(
            "Rename computer '{}' to '{name}'",
            info.computer_name
        ));
        plan.requires_admin = true;
        plan.warning = "Renaming the computer requires a Windows restart before the new name takes effect. Workgroup/domain membership is not changed.".to_string();
        plan.add_change("Computer name", format!("Set computer name to '{name}'"));
        plan.add_change(
            "Restart",
            "A restart is required to finish the rename".to_string(),
        );
        self.request("Rename computer", &plan, PendingAction::Rename { name });
    }

    fn smb_key(&mut self, key: KeyEvent) {
        if self.smb.testing {
            if self.smb.test_target.handle_key(key) {
                return;
            }
            if key.code == KeyCode::Enter {
                let target = self.smb.test_target.value.trim().to_string();
                let write = self.smb.test_write;
                self.smb.testing = false;
                if target.is_empty() {
                    self.show_message(
                        "Share test",
                        "Enter a UNC path such as \\\\192.168.10.10\\Share.",
                        true,
                    );
                } else {
                    self.run_test_share(target, write);
                }
            }
            return;
        }
        if self.smb.creating {
            let st = &mut self.smb;
            match key.code {
                KeyCode::Up => {
                    st.field_idx = (st.field_idx + st.fields.len() - 1) % st.fields.len()
                }
                KeyCode::Down => st.field_idx = (st.field_idx + 1) % st.fields.len(),
                KeyCode::Enter => {
                    self.submit_create_share();
                }
                KeyCode::Left | KeyCode::Right if st.field_idx == 3 => {
                    let next = match (st.fields[3].value.trim(), key.code) {
                        ("Read", KeyCode::Right) | ("Full", KeyCode::Left) => "Change",
                        ("Change", KeyCode::Right) | ("Read", KeyCode::Left) => "Full",
                        _ => "Read",
                    };
                    st.fields[3].set(next);
                }
                _ => {
                    if let Some(field) = st.fields.get_mut(st.field_idx) {
                        field.handle_key(key);
                    }
                }
            }
            return;
        }
        match key.code {
            KeyCode::Up if !self.smb.shares.is_empty() => {
                self.smb.selected =
                    (self.smb.selected + self.smb.shares.len() - 1) % self.smb.shares.len();
            }
            KeyCode::Down if !self.smb.shares.is_empty() => {
                self.smb.selected = (self.smb.selected + 1) % self.smb.shares.len();
            }
            KeyCode::Char('r') => self.load_smb(),
            KeyCode::Char('e') => {
                let mut plan = OperationPlan::new("Enable File and Printer Sharing");
                plan.requires_admin = true;
                plan.warning = "SMB1 is never enabled. Only SMB2+ and the required firewall rules are configured.".to_string();
                plan.add_change(
                    "Services",
                    "Start the 'Server' (LanmanServer) service, startup type: Automatic",
                );
                plan.add_change("SMB", "Ensure SMB2 is enabled (SMB1 stays disabled)");
                plan.add_change(
                    "Firewall",
                    "Enable 'File and Printer Sharing' inbound rules",
                );
                self.request(
                    "Enable File and Printer Sharing",
                    &plan,
                    PendingAction::EnableSharing,
                );
            }
            KeyCode::Char('n') => {
                self.smb.creating = true;
                self.smb.field_idx = 0;
                self.smb.fields[0].set(r"C:\SchoolShare");
                self.smb.fields[1].set("");
                self.smb.fields[2].set("Shared by Nanaininai");
                self.smb.fields[3].set("Read");
                self.smb.fields[4].set("Authenticated Users");
            }
            KeyCode::Char('x') => {
                let Some(share) = self.smb.shares.get(self.smb.selected).cloned() else {
                    self.show_message("Shares", "No share selected.", false);
                    return;
                };
                let mut plan = OperationPlan::new(format!("Remove SMB share '{}'", share.name));
                plan.requires_admin = true;
                plan.warning =
                    "The share is removed. The folder and its files are not deleted.".to_string();
                plan.add_change(
                    "Share",
                    format!("Delete SMB share '{}' ({})", share.name, share.local_path),
                );
                self.request(
                    "Remove share",
                    &plan,
                    PendingAction::RemoveShare { name: share.name },
                );
            }
            KeyCode::Char('t') => {
                self.smb.testing = true;
                self.smb.test_write = false;
                if self.smb.test_target.value.is_empty() {
                    self.smb.test_target.set(r"\\192.168.10.10\Share");
                }
            }
            KeyCode::Char('w') if self.smb.testing => {}
            _ => {}
        }
    }

    fn submit_create_share(&mut self) {
        let st = &mut self.smb;
        let request = CreateShareRequest {
            local_path: st.fields[0].value.trim().to_string(),
            share_name: st.fields[1].value.trim().to_string(),
            description: st.fields[2].value.trim().to_string(),
            access_level: st.fields[3].value.trim().to_string(),
            allowed_identities: st.fields[4]
                .value
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
        };
        let mut problems = Vec::new();
        if !StrictInput::is_valid_local_path(&request.local_path) {
            problems.push(
                "Local path must be a valid absolute Windows path, e.g. C:\\SchoolShare."
                    .to_string(),
            );
        }
        if !StrictInput::is_valid_share_name(&request.share_name) {
            problems.push("Share name must be 1-80 characters: letters, digits, spaces and a few safe symbols.".to_string());
        }
        if request.allowed_identities.is_empty() {
            problems.push(
                "At least one allowed identity is required (default: Authenticated Users)."
                    .to_string(),
            );
        }
        let access = match request.access_level.as_str() {
            "Read" | "Change" | "Full" => request.access_level.clone(),
            other => {
                problems.push(format!(
                    "Access level '{other}' is not valid. Expected Read, Change or Full."
                ));
                String::new()
            }
        };
        if access == "Full"
            && request
                .allowed_identities
                .iter()
                .any(|i| i.eq_ignore_ascii_case("Everyone"))
        {
            problems.push(
                "Refusing to grant Everyone Full Control. Use Read/Change or a specific identity."
                    .to_string(),
            );
        }
        if !problems.is_empty() {
            self.show_message("Create share", problems.join("\n"), true);
            return;
        }
        let mut plan = OperationPlan::new(format!("Create SMB share '{}'", request.share_name));
        plan.requires_admin = true;
        plan.warning = "Share permissions are set on the share; folder NTFS permissions are not modified automatically. SMB1 is not changed.".to_string();
        plan.add_change(
            "Share",
            format!(
                "Create SMB share '{}' -> {}",
                request.share_name, request.local_path
            ),
        );
        plan.add_change(
            "Share permissions",
            format!(
                "Grant {access} share access to {}",
                request.allowed_identities.join(", ")
            ),
        );
        plan.add_change(
            "Access control",
            "Remove the default 'Everyone: Read' share grant".to_string(),
        );
        self.smb.creating = false;
        self.request(
            "Create share",
            &plan,
            PendingAction::CreateShare { request },
        );
    }

    fn logs_key(&mut self, key: KeyEvent) {
        let total = self.logs.entries.len();
        let page = 15usize;
        match key.code {
            KeyCode::Up => self.logs.scroll = self.logs.scroll.saturating_sub(1),
            KeyCode::Down => self.logs.scroll = (self.logs.scroll + 1).min(total.saturating_sub(1)),
            KeyCode::PageUp => self.logs.scroll = self.logs.scroll.saturating_sub(page),
            KeyCode::PageDown => {
                self.logs.scroll = (self.logs.scroll + page).min(total.saturating_sub(1))
            }
            KeyCode::Char('l') => {
                self.settings.cycle_log_level();
                self.load_logs();
                self.logs.scroll = 0;
            }
            KeyCode::Char('r') => self.load_logs(),
            _ => {}
        }
    }

    fn settings_key(&mut self, key: KeyEvent) {
        const ITEMS: usize = 3;
        match key.code {
            KeyCode::Up => self.settings_index = (self.settings_index + ITEMS - 1) % ITEMS,
            KeyCode::Down => self.settings_index = (self.settings_index + 1) % ITEMS,
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Right | KeyCode::Left => {
                match self.settings_index {
                    0 => self.settings.cycle_timeout(),
                    1 => self.settings.auto_load = !self.settings.auto_load,
                    2 => {
                        self.settings.cycle_log_level();
                        self.load_logs();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    // -------------------------------------------------------------- drawing

    pub fn draw(&self, frame: &mut Frame) {
        let area = frame.area();
        let [sidebar, main] = ratatui::layout::Layout::horizontal([
            ratatui::layout::Constraint::Length(26),
            ratatui::layout::Constraint::Min(0),
        ])
        .areas(area);

        self.draw_sidebar(frame, sidebar);

        let [header, body, footer] = ratatui::layout::Layout::vertical([
            ratatui::layout::Constraint::Length(3),
            ratatui::layout::Constraint::Min(0),
            ratatui::layout::Constraint::Length(2),
        ])
        .areas(main);

        let head = Paragraph::new(vec![
            Line::from(Span::styled(
                format!(" {} ", self.active.title()),
                theme::title(),
            )),
            Line::from(Span::styled(
                self.active.subtitle().to_string(),
                theme::dim(),
            )),
        ])
        .block(ratatui::widgets::Block::bordered().border_style(theme::border(self.focus_content)));
        frame.render_widget(head, header);

        let body_block =
            ratatui::widgets::Block::bordered().border_style(theme::border(self.focus_content));
        let inner = body_block.inner(body);
        frame.render_widget(body_block, body);
        render_screen(self.active, frame, inner, self);

        let hints_line = format!(
            " {}   Tab {}   ? help   F5 refresh   q quit",
            hints(self.active),
            if self.focus_content {
                "menu"
            } else {
                "content"
            }
        );
        let mut footer_lines = vec![Line::from(Span::styled(hints_line, theme::dim()))];
        if self.pending_tasks > 0 {
            footer_lines.push(Line::from(vec![Span::styled(
                format!(
                    " {} RUNNING {} background task(s)",
                    SPINNER[self.spinner % 4],
                    self.pending_tasks
                ),
                theme::running(),
            )]));
        } else {
            footer_lines.push(Line::from(Span::styled(
                format!(
                    " Mode: {}   Platform: {}   Focus: {}",
                    if self.ctx.is_elevated() {
                        "ADMIN"
                    } else {
                        "LIMITED (read-only)"
                    },
                    self.ctx.platform.name,
                    if self.focus_content {
                        "content"
                    } else {
                        "menu"
                    }
                ),
                theme::dim(),
            )));
        }
        frame.render_widget(Paragraph::new(footer_lines), footer);

        if let Some(modal) = &self.modal {
            render_modal(frame, area, modal);
        }
    }

    fn draw_sidebar(&self, frame: &mut Frame, area: Rect) {
        let mut lines: Vec<Line> = Vec::new();
        lines.push(Line::from(Span::styled(" Nanaininai", theme::title())));
        lines.push(Line::from(Span::styled(
            format!(" v{}", nanaininai_core::version::VERSION),
            theme::dim(),
        )));
        lines.push(Line::from(""));
        lines.push(Line::from(vec![Span::styled(
            if self.ctx.is_elevated() {
                " ADMIN MODE "
            } else {
                " LIMITED MODE "
            },
            theme::admin_badge(self.ctx.is_elevated()),
        )]));
        lines.push(Line::from(""));
        for (i, id) in ScreenId::ALL.iter().enumerate() {
            let marker = if i == self.menu_index { ">" } else { " " };
            let number = if i < 9 {
                format!("{}", i + 1)
            } else {
                " ".to_string()
            };
            let is_active = *id == self.active;
            let style = if i == self.menu_index {
                if self.focus_content {
                    theme::info()
                } else {
                    theme::selected()
                }
            } else if is_active {
                theme::title()
            } else {
                theme::base()
            };
            lines.push(Line::from(Span::styled(
                format!("{marker} {number} {:<16}", id.title()),
                style,
            )));
        }
        lines.push(Line::from(""));
        if let Some(health) = &self.dashboard.health {
            lines.push(Line::from(vec![
                Span::styled(" Health: ", theme::base()),
                Span::styled(
                    format!("{}/100", health.score),
                    theme::health_style(health.score),
                ),
            ]));
        }
        if self.ctx.is_elevated() {
            lines.push(Line::from(Span::styled(" [E] elevation", theme::dim())));
        } else {
            lines.push(Line::from(Span::styled(
                " [E] restart as Admin",
                theme::dim(),
            )));
        }
        let block = Block::bordered().border_style(theme::border(!self.focus_content));
        frame.render_widget(Paragraph::new(lines).block(block), area);
    }
}

/// Parses the pipe-free tab encoded adapter rows used by the `__adapters__` message.
fn parse_adapters(details: &str) -> Vec<nanaininai_core::models::AdapterInfo> {
    let mut out = Vec::new();
    for line in details.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 9 {
            continue;
        }
        out.push(nanaininai_core::models::AdapterInfo {
            id: String::new(),
            name: parts[0].to_string(),
            description: String::new(),
            status: parts[1].to_string(),
            mac: parts[2].to_string(),
            ipv4: if parts[3].is_empty() {
                None
            } else {
                Some(parts[3].to_string())
            },
            ipv6: None,
            prefix_length: parts[4].parse::<i32>().ok(),
            dhcp_enabled: parts[7] == "1",
            gateway: if parts[5].is_empty() {
                None
            } else {
                Some(parts[5].to_string())
            },
            dns_servers: if parts[6].is_empty() {
                Vec::new()
            } else {
                parts[6].split(',').map(|s| s.to_string()).collect()
            },
            network_category: None,
            is_primary: parts[8] == "1",
        });
    }
    out
}
