//! `prepare`, `firewall`, `smb`, `shares`, `drive` and `menu` commands.

use std::io::Write;
use std::sync::Arc;

use nanaininai_core::abstractions::{OperationContext, RestartOutcome};
use nanaininai_core::models::OperationResult;
use nanaininai_services::AgentContext;

use crate::arguments::{DriveCmd, FirewallCmd, SharesCmd, SmbCmd};
use crate::commands::{print_result, ElevationMenu, Prompter};

// ------------------------------------------------------------------ prepare

pub fn prepare(
    ctx: &Arc<AgentContext>,
    dry_run: bool,
    prompter: &dyn Prompter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let _ = writeln!(out, "PREPARE THIS PC\n");
    let inspection = ctx.prepare.run(None);
    for c in &inspection.checks {
        let _ = writeln!(out, "{} {:<24} {}", c.symbol(), c.title, c.message);
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "STATUS: {}", inspection.status_label());

    if inspection.fixes.changes.is_empty() {
        return 0;
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "{}", inspection.fixes.render(dry_run));
    if dry_run {
        return 0;
    }

    if !ctx.is_elevated() {
        let _ = writeln!(out, "Administrator privileges are required to apply fixes.");
        let _ = writeln!(out, "Current mode: LIMITED");
        match prompter.choose_elevation(
            "[R] Restart as Administrator   [C] Continue in Read-Only Mode   [Q] Cancel: ",
        ) {
            ElevationMenu::Restart => {
                let started = ctx.platform.elevation.restart_as_admin("prepare");
                return if started == RestartOutcome::Started {
                    0
                } else {
                    1
                };
            }
            _ => return 0,
        }
    }

    if !prompter.confirm("Apply recommended fixes? [Y/N]: ") {
        let _ = writeln!(out, "Cancelled.");
        return 0;
    }

    let outcome = ctx.prepare.execute(false, true, None);
    for (fix_id, r) in &outcome.applied {
        let _ = writeln!(
            out,
            "{} {fix_id}: {}",
            if r.success { "[OK]" } else { "[FAIL]" },
            r.message
        );
        if let Some(details) = r.details.as_deref().filter(|d| !d.is_empty()) {
            let _ = writeln!(out, "{details}");
        }
    }
    if let Some(health) = &outcome.verification_health {
        let _ = writeln!(out, "\nVERIFY: LAN HEALTH {} / 100", health.score);
    }
    if let Some(verification) = &outcome.verification {
        for c in verification {
            let _ = writeln!(out, "{} {:<24} {}", c.symbol(), c.title, c.message);
        }
    }
    let _ = err;
    0
}

// ----------------------------------------------------------------- firewall

pub fn firewall(
    ctx: &Arc<AgentContext>,
    cmd: &FirewallCmd,
    dry_run: bool,
    prompter: &dyn Prompter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match cmd {
        FirewallCmd::Status => {
            let fw = ctx.platform.firewall.status();
            let _ = writeln!(out, "WINDOWS FIREWALL");
            let _ = writeln!(
                out,
                "Domain Profile   {}",
                if fw.domain_enabled { "ENABLED" } else { "DISABLED" }
            );
            let _ = writeln!(
                out,
                "Private Profile  {}",
                if fw.private_enabled { "ENABLED" } else { "DISABLED" }
            );
            let _ = writeln!(
                out,
                "Public Profile   {}",
                if fw.public_enabled { "ENABLED" } else { "DISABLED" }
            );
            if !fw.detail.is_empty() {
                let _ = writeln!(out, "Note: {}", fw.detail);
            }
            let _ = writeln!(out);
            let _ = writeln!(out, "Required Rules:");
            for (display, rule) in ctx.platform.firewall.required_rules() {
                let status = match &rule {
                    None => "NOT FOUND",
                    Some(r) if r.enabled => "ENABLED",
                    Some(_) => "DISABLED",
                };
                let _ = writeln!(out, "{:<34} {}", display, status);
                if let Some(r) = rule.as_ref().filter(|r| !r.enabled) {
                    let _ = writeln!(
                        out,
                        "    Fix: lanagent firewall enable \"{}\"{}",
                        r.name,
                        if dry_run { " --dry-run" } else { "" }
                    );
                }
            }
            0
        }
        FirewallCmd::Enable { rule } => {
            let rule_name = rule.join(" ");
            let confirmed = !dry_run && prompter.confirm("Enable this rule? [Y/N]: ");
            let op = OperationContext {
                dry_run,
                user_confirmed: confirmed,
                confirmed_by: None,
            };
            let r = ctx.platform.firewall.enable_rule(&rule_name, &op);
            print_result(&r, out);
            if r.success { 0 } else { 1 }
        }
        FirewallCmd::On | FirewallCmd::Off => {
            let turn_on = matches!(cmd, FirewallCmd::On);
            let prompt = if turn_on {
                "Turn ON the firewall for all profiles (Domain, Private, Public)? [Y/N]: "
            } else {
                "Turn OFF the firewall for ALL profiles? The Windows Firewall will be completely disabled! Continue? [Y/N]: "
            };
            let confirmed = !dry_run && prompter.confirm(prompt);
            let op = OperationContext {
                dry_run,
                user_confirmed: confirmed,
                confirmed_by: None,
            };
            let r = ctx.platform.firewall.set_all_profiles(turn_on, &op);
            print_result(&r, out);
            if r.success { 0 } else { 1 }
        }
    }
    .max({
        let _ = err;
        0
    })
}

// ---------------------------------------------------------------------- smb

pub fn smb(ctx: &Arc<AgentContext>, cmd: &SmbCmd, out: &mut dyn Write) -> i32 {
    match cmd {
        SmbCmd::Status => {
            let s = ctx.platform.smb.status();
            let _ = writeln!(out, "SMB STATUS");
            let onoff = |b: bool| if b { "ENABLED" } else { "DISABLED" };
            let _ = writeln!(out, "SMB Client        {}", onoff(s.client_running));
            let _ = writeln!(out, "SMB Server        {}", onoff(s.server_running));
            let _ = writeln!(
                out,
                "File Sharing      {}",
                match s.file_sharing_enabled {
                    Some(true) => "ENABLED",
                    Some(false) => "DISABLED",
                    None => "UNKNOWN",
                }
            );
            let _ = writeln!(
                out,
                "Network Discovery {}",
                if s.network_discovery_enabled == Some(true) {
                    "ENABLED"
                } else {
                    "DISABLED"
                }
            );
            let _ = writeln!(
                out,
                "SMB1 (obsolete)   {}",
                if s.smb1_supported {
                    "ENABLED - consider disabling for security"
                } else {
                    "DISABLED (good)"
                }
            );
            if !s.detail.is_empty() {
                let _ = writeln!(out, "Note: {}", s.detail);
            }
            0
        }
    }
}

// ------------------------------------------------------------------- shares

pub fn shares(
    ctx: &Arc<AgentContext>,
    cmd: &SharesCmd,
    prompter: &dyn Prompter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match cmd {
        SharesCmd::List => match ctx.platform.shares.list_shares() {
            Ok(shares) => {
                if shares.is_empty() {
                    let _ = writeln!(out, "No user shares found.");
                    return 0;
                }
                for s in &shares {
                    let _ = writeln!(out, "SHARE: {}", s.name);
                    let _ = writeln!(out, "LOCAL PATH: {}", s.local_path);
                    let _ = writeln!(out, "SHARE PERMISSIONS:");
                    for p in &s.share_permissions {
                        let _ = writeln!(out, "  {:<30} {} ({})", p.identity, p.rights, p.ace_type);
                    }
                    let _ = writeln!(out, "NTFS:");
                    for p in &s.ntfs_permissions {
                        let _ = writeln!(out, "  {:<30} {} ({})", p.identity, p.rights, p.ace_type);
                    }
                    let _ = writeln!(out);
                }
                0
            }
            Err(e) => {
                let _ = writeln!(err, "[FAIL] {e}");
                1
            }
        },
        SharesCmd::Test { target, write } => {
            if *write {
                let _ = writeln!(
                    out,
                    "Note: write test creates and removes a small probe file on the share."
                );
            }
            let result = ctx.platform.shares.test_share(target, *write);
            let _ = writeln!(out, "{}", result.render());
            if result.success {
                0
            } else {
                1
            }
        }
    }
    .max({
        let _ = prompter;
        0
    })
}

// -------------------------------------------------------------------- drive

pub fn drive(ctx: &Arc<AgentContext>, cmd: &DriveCmd, out: &mut dyn Write) -> i32 {
    match cmd {
        DriveCmd::List => match ctx.platform.drives.list_mapped_drives() {
            Ok(drives) => {
                if drives.is_empty() {
                    let _ = writeln!(out, "No mapped network drives.");
                    return 0;
                }
                for d in &drives {
                    let _ = writeln!(
                        out,
                        "{:<4} -> {:<40} Persistent: {}",
                        d.letter,
                        d.remote_path,
                        if d.persistent { "YES" } else { "no" }
                    );
                }
                0
            }
            Err(e) => {
                let _ = writeln!(out, "[FAIL] {e}");
                1
            }
        },
    }
}

// --------------------------------------------------------------------- menu

/// Interactive administrator menu (the original limited-mode menu behaviour).
pub fn menu(
    ctx: &Arc<AgentContext>,
    prompter: &dyn Prompter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let _ = writeln!(out, "\nNanaininai - Administrator Menu");
    let _ = writeln!(out, "================================");
    if ctx.is_elevated() {
        let _ = writeln!(out, "Running in ADMIN mode.");
    } else {
        let _ = writeln!(out, "Running in LIMITED mode (not Administrator).");
        let _ = writeln!(
            out,
            "Diagnostics work, but configuration changes require elevation."
        );
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "Choose an action:");
    let _ = writeln!(out, "  [1] Diagnostics        (read-only)");
    let _ = writeln!(out, "  [2] Network show       (read-only)");
    let _ = writeln!(out, "  [3] Firewall status    (read-only)");
    let _ = writeln!(out, "  [4] SMB status         (read-only)");
    let _ = writeln!(out, "  [5] Check LAN          (read-only)");
    let _ = writeln!(
        out,
        "  [P] Prepare this PC    (dry-run preview; apply needs admin)"
    );
    let _ = writeln!(out, "  [R] Restart as Administrator");
    let _ = writeln!(out, "  [Q] Quit");

    loop {
        let Some(choice) = prompter.read_line("Choice: ") else {
            return 0;
        };
        let c = choice.trim().to_lowercase();
        match c.as_str() {
            "1" | "d" => {
                let _ = diagnose_via_menu(ctx, out);
            }
            "2" => {
                let _ = crate::commands::network::run(
                    ctx,
                    &crate::arguments::NetworkCmd::Show,
                    false,
                    prompter,
                    out,
                    err,
                );
            }
            "3" => {
                let _ = firewall(ctx, &FirewallCmd::Status, false, prompter, out, err);
            }
            "4" => {
                let _ = smb(ctx, &SmbCmd::Status, out);
            }
            "5" => {
                let _ = crate::commands::inspect::checklan(ctx, None, out);
            }
            "p" => {
                let _ = prepare(ctx, true, prompter, out, err);
            }
            "r" => {
                if ctx.is_elevated() {
                    let _ = writeln!(out, "Already running as Administrator.");
                } else {
                    let _ = writeln!(out, "Restarting as Administrator...");
                    match ctx.platform.elevation.restart_as_admin("") {
                        RestartOutcome::Started => return 0,
                        RestartOutcome::DeclinedByUser => {
                            let _ = writeln!(out, "Elevation was declined.");
                        }
                        RestartOutcome::Failed => {
                            let _ = writeln!(out, "Could not restart as Administrator.");
                        }
                    }
                }
            }
            "q" | "" => return 0,
            _ => {
                let _ = writeln!(out, "Unknown choice '{choice}'.");
            }
        }
    }
}

fn diagnose_via_menu(ctx: &Arc<AgentContext>, out: &mut dyn Write) -> i32 {
    crate::commands::inspect::diagnose(ctx, out)
}

#[allow(dead_code)]
fn _result(_: &OperationResult) {}
