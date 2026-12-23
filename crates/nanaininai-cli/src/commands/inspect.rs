//! Read-only CLI commands: scan, diagnose, health, checklan, plan, logs.

use std::io::Write;
use std::sync::Arc;

use nanaininai_core::models::{DiagnosticStatus, LogEventLevel};
use nanaininai_core::network::IpPlanner;
use nanaininai_services::AgentContext;

pub fn scan(
    ctx: &Arc<AgentContext>,
    cidr: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let resolved = match ctx.resolve_scan_cidr(cidr) {
        Ok(c) => c,
        Err(e) => {
            let _ = writeln!(err, "[FAIL] {e}");
            return 1;
        }
    };
    let _ = writeln!(
        out,
        "Scanning {resolved} (only the selected local subnet)..."
    );
    match ctx.scan_subnet(&resolved, 1000, None) {
        Ok(devices) => {
            let _ = writeln!(out);
            let _ = writeln!(out, "LAN DEVICES");
            let _ = writeln!(
                out,
                "IP               HOSTNAME            STATUS   LATENCY  SMB"
            );
            for d in &devices {
                let latency = match d.latency_ms {
                    Some(ms) => format!("{}ms", ms.round() as i64),
                    None => "-".to_string(),
                };
                let _ = writeln!(
                    out,
                    "{:<16} {:<19} {:<8} {:<8} {}",
                    d.ip,
                    d.hostname.as_deref().unwrap_or("-"),
                    if d.online { "ONLINE" } else { "OFFLINE" },
                    latency,
                    if d.smb_available { "yes" } else { "no" }
                );
            }
            let _ = writeln!(out, "\n{} device(s) found.", devices.len());
            0
        }
        Err(e) => {
            let _ = writeln!(err, "[FAIL] {e}");
            1
        }
    }
}

pub fn diagnose(ctx: &Arc<AgentContext>, out: &mut dyn Write) -> i32 {
    let _ = writeln!(out, "NETWORK DIAGNOSTICS\n");
    let results = ctx.diagnostics.run_all(None);
    for r in &results {
        let _ = writeln!(out, "{} {:<24} {}", r.symbol(), r.title, r.message);
        if !r.detail.is_empty() {
            let _ = writeln!(out, "    {}", r.detail);
        }
        if let Some(action) = r.recommended_action.as_deref() {
            let _ = writeln!(out, "    -> {action}");
        }
    }
    let health = ctx.diagnostics.compute_health(&results);
    let _ = writeln!(out);
    let _ = writeln!(out, "{}", health.render());
    if results.iter().any(|r| r.status == DiagnosticStatus::Fail) {
        2
    } else {
        0
    }
}

pub fn health(ctx: &Arc<AgentContext>, out: &mut dyn Write) -> i32 {
    let (_, health) = ctx.diagnostics.run_all_with_health(None);
    let _ = writeln!(out, "{}", health.render());
    0
}

pub fn checklan(ctx: &Arc<AgentContext>, cidr: Option<&str>, out: &mut dyn Write) -> i32 {
    let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let sink = lines.clone();
    let progress = move |s: &str| {
        if let Ok(mut v) = sink.lock() {
            v.push(s.to_string());
        }
    };
    let report = ctx.check_lan.check(cidr, Some(&progress));
    if let Ok(v) = lines.lock() {
        for line in v.iter() {
            let _ = writeln!(out, "{line}");
        }
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "{}", report.render());
    0
}

pub fn plan(
    ctx: &Arc<AgentContext>,
    profile_name: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let profile = match profile_name {
        Some(name) => ctx.profiles.find(name),
        None => ctx.profiles.list().into_iter().next(),
    };
    let Some(profile) = profile else {
        let _ = writeln!(err, "[FAIL] No profiles configured.");
        return 1;
    };
    let plan = IpPlanner::plan_profile(&profile);
    let _ = writeln!(out, "Profile: {}", profile.name);
    let _ = writeln!(out, "{}", plan.render_report());
    if plan.is_valid() {
        0
    } else {
        1
    }
}

pub fn logs(
    ctx: &Arc<AgentContext>,
    level: Option<&str>,
    limit: Option<usize>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let min_level = match level.map(|l| l.to_lowercase()).as_deref() {
        None | Some("all") | Some("info") => None,
        Some("warn") | Some("warning") => Some(LogEventLevel::Warn),
        Some("error") => Some(LogEventLevel::Error),
        Some(other) => {
            let _ = writeln!(
                err,
                "[FAIL] Unknown log level '{other}'. Expected info, warn, error or all."
            );
            return 1;
        }
    };
    let entries = ctx.log.entries(min_level);
    if entries.is_empty() {
        let _ = writeln!(out, "No log entries yet.");
    }
    let take = limit.unwrap_or(100);
    for e in entries
        .iter()
        .rev()
        .take(take)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let _ = writeln!(out, "{}", e.format());
    }
    let _ = writeln!(out, "\nLog file: {}", ctx.log.log_file_path());
    0
}
