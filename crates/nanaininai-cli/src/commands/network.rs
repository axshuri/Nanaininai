//! `lanagent network ...` commands.

use std::io::Write;
use std::sync::Arc;

use nanaininai_core::abstractions::OperationContext;
use nanaininai_core::models::{IpConfig, IpConfigMode};
use nanaininai_core::network::IpValidator;
use nanaininai_services::platform::rollback_file_path;
use nanaininai_services::AgentContext;

use crate::arguments::NetworkCmd;
use crate::commands::{print_result, Prompter};

pub fn run(
    ctx: &Arc<AgentContext>,
    cmd: &NetworkCmd,
    dry_run: bool,
    prompter: &dyn Prompter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match cmd {
        NetworkCmd::Show => show(ctx, out),
        NetworkCmd::Validate {
            spec,
            gateway,
            dns,
            alt_dns,
        } => validate(
            ctx,
            spec,
            gateway.as_deref(),
            dns.as_deref(),
            alt_dns.as_deref(),
            out,
            err,
        ),
        NetworkCmd::Apply {
            spec,
            gateway,
            dns,
            alt_dns,
        } => apply(
            ctx,
            spec,
            gateway.as_deref(),
            dns.as_deref(),
            alt_dns.as_deref(),
            dry_run,
            prompter,
            out,
            err,
        ),
        NetworkCmd::Rollback => rollback(ctx, out, err),
    }
}

fn show(ctx: &Arc<AgentContext>, out: &mut dyn Write) -> i32 {
    match ctx.platform.network_config.adapters() {
        Ok(adapters) => {
            for a in &adapters {
                let _ = writeln!(out, "NETWORK ADAPTER");
                let _ = writeln!(out, "Name          : {}", a.name);
                let _ = writeln!(out, "Status        : {}", a.status);
                let _ = writeln!(out, "MAC           : {}", a.mac);
                let _ = writeln!(out, "IPv4          : {}", a.ipv4.as_deref().unwrap_or("-"));
                let _ = writeln!(
                    out,
                    "Prefix        : /{}",
                    a.prefix_length
                        .map(|p| p.to_string())
                        .unwrap_or_else(|| "-".into())
                );
                let _ = writeln!(out, "IPv6          : {}", a.ipv6.as_deref().unwrap_or("-"));
                let _ = writeln!(
                    out,
                    "DHCP          : {}",
                    if a.dhcp_enabled {
                        "Enabled"
                    } else {
                        "Disabled"
                    }
                );
                let _ = writeln!(
                    out,
                    "Gateway       : {}",
                    a.gateway.as_deref().unwrap_or("-")
                );
                let dns = if a.dns_servers.is_empty() {
                    "-".to_string()
                } else {
                    a.dns_servers.join(", ")
                };
                let _ = writeln!(out, "DNS           : {dns}");
                let _ = writeln!(
                    out,
                    "Profile       : {}",
                    a.network_category.as_deref().unwrap_or("-")
                );
                let _ = writeln!(out);
            }
            0
        }
        Err(e) => {
            let _ = writeln!(out, "[FAIL] {e}");
            1
        }
    }
}

fn build_config(
    spec: &str,
    gateway: Option<&str>,
    dns: Option<&str>,
    alt_dns: Option<&str>,
    err: &mut dyn Write,
) -> Option<IpConfig> {
    let (address, prefix) = match AgentContext::parse_static_spec(spec) {
        Ok(v) => v,
        Err(e) => {
            let _ = writeln!(err, "[FAIL] {e}");
            return None;
        }
    };
    Some(IpConfig {
        mode: IpConfigMode::Static,
        address: Some(address),
        prefix_length: prefix as i32,
        gateway: gateway.map(str::to_string),
        preferred_dns: dns.map(str::to_string),
        alternate_dns: alt_dns.map(str::to_string),
    })
}

fn validate(
    ctx: &Arc<AgentContext>,
    spec: &str,
    gateway: Option<&str>,
    dns: Option<&str>,
    alt_dns: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let Some(cfg) = build_config(spec, gateway, dns, alt_dns, err) else {
        return 1;
    };
    let adapters = ctx.platform.network_config.adapters().unwrap_or_default();
    let known: Vec<String> = adapters.iter().filter_map(|a| a.ipv4.clone()).collect();
    let validation = IpValidator::validate_static(&cfg, Some(&known));
    let _ = writeln!(out, "{}", validation.render());
    if validation.is_valid() {
        0
    } else {
        1
    }
}

#[allow(clippy::too_many_arguments)]
fn apply(
    ctx: &Arc<AgentContext>,
    spec: &str,
    gateway: Option<&str>,
    dns: Option<&str>,
    alt_dns: Option<&str>,
    dry_run: bool,
    prompter: &dyn Prompter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let Some(cfg) = build_config(spec, gateway, dns, alt_dns, err) else {
        return 1;
    };
    let adapters = ctx.platform.network_config.adapters().unwrap_or_default();
    let adapter = adapters
        .iter()
        .find(|a| a.is_primary)
        .or_else(|| adapters.iter().find(|a| a.ipv4.is_some()));
    let adapter_name = adapter
        .map(|a| a.name.clone())
        .unwrap_or_else(|| "Ethernet".into());
    let known: Vec<String> = adapters.iter().filter_map(|a| a.ipv4.clone()).collect();
    let validation = IpValidator::validate_static(&cfg, Some(&known));
    let _ = writeln!(out, "{}", validation.render());

    let plan = ctx
        .platform
        .network_config
        .build_apply_plan(&adapter_name, &cfg)
        .unwrap_or_default();
    let _ = writeln!(out);
    let _ = writeln!(out, "{}", plan.render(dry_run));

    if !validation.is_valid() {
        return 1;
    }
    if dry_run {
        return 0;
    }
    if !prompter.confirm("Apply changes? [Y/N]: ") {
        let _ = writeln!(out, "Cancelled.");
        return 1;
    }
    let result = ctx.platform.network_config.apply_ip_config(
        &adapter_name,
        &cfg,
        &OperationContext::confirmed(),
    );
    print_result(&result, out);
    if result.success {
        0
    } else {
        1
    }
}

fn rollback(ctx: &Arc<AgentContext>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    // Show the persisted last snapshot when available (written just before each apply).
    if let Ok(text) = std::fs::read_to_string(rollback_file_path()) {
        if let Ok(snapshot) =
            serde_json::from_str::<nanaininai_core::models::RollbackSnapshot>(&text)
        {
            let _ = writeln!(out, "LAST SAVED {}", snapshot.render());
            let _ = writeln!(out);
        }
    }
    let adapters = match ctx.platform.network_config.adapters() {
        Ok(a) => a,
        Err(e) => {
            let _ = writeln!(err, "[FAIL] {e}");
            return 1;
        }
    };
    let Some(adapter) = adapters
        .iter()
        .find(|a| a.is_primary)
        .or_else(|| adapters.iter().find(|a| a.ipv4.is_some()))
    else {
        let _ = writeln!(err, "[FAIL] No primary adapter.");
        return 1;
    };
    match ctx.platform.network_config.capture_rollback(&adapter.name) {
        Ok(Some(snapshot)) => {
            let _ = writeln!(out, "{}", snapshot.render());
        }
        Ok(None) => {
            let _ = writeln!(out, "No backup available yet.");
        }
        Err(e) => {
            let _ = writeln!(err, "[FAIL] {e}");
            return 1;
        }
    }
    0
}
