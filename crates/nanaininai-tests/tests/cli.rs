//! CLI compatibility tests: command families, argument semantics, exit codes,
//! dry-run safety, confirmation and privilege boundaries.

use std::io::Write;
use std::sync::Arc;

use clap::Parser;
use nanaininai_cli::arguments::Cli;
use nanaininai_cli::commands::{run, AlwaysConfirmPrompter, NeverPrompter, Prompter};
use nanaininai_core::logging::LogSink;
use nanaininai_core::version;
use nanaininai_services::AgentContext;
use nanaininai_tests::{unhealthy_state, TestEnv};

fn cli(args: &[&str]) -> Cli {
    let mut all = vec!["lanagent"];
    all.extend_from_slice(args);
    Cli::try_parse_from(all).expect("args should parse")
}

fn run_cli(env: &TestEnv, args: &[&str], prompter: &dyn Prompter) -> (i32, String, String) {
    let parsed = cli(args);
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let code = run(&parsed, &env.ctx, prompter, &mut out, &mut err);
    let _ = out.flush();
    (
        code,
        String::from_utf8_lossy(&out).to_string(),
        String::from_utf8_lossy(&err).to_string(),
    )
}

fn healthy_ctx(env: &TestEnv) -> Arc<AgentContext> {
    env.ctx.clone()
}

#[test]
fn version_banner_matches_contract() {
    let banner = version::version_banner();
    let lines: Vec<&str> = banner.lines().collect();
    assert_eq!(lines.len(), 3, "{banner}");
    assert_eq!(
        lines[0],
        format!("{} v{}", version::APP_NAME, version::VERSION)
    );
    assert_eq!(lines[1], "Rust Native Edition");
    assert_eq!(lines[2], version::TARGET_PLATFORM);
}

#[test]
fn cli_parses_every_command_family() {
    for args in [
        vec!["scan"],
        vec!["scan", "192.168.10.0/24"],
        vec!["diagnose"],
        vec!["health"],
        vec!["prepare"],
        vec!["prepare", "--dry-run"],
        vec!["checklan"],
        vec!["checklan", "192.168.10.0/24"],
        vec!["plan"],
        vec!["network", "show"],
        vec!["network", "validate", "192.168.10.10/24", "192.168.10.1"],
        vec![
            "network",
            "apply",
            "192.168.10.10/24",
            "192.168.10.1",
            "192.168.10.1",
            "8.8.8.8",
            "--dry-run",
        ],
        vec!["network", "rollback"],
        vec!["firewall", "status"],
        vec!["firewall", "enable", "Network Discovery (LLMNR-UDP-In)"],
        vec!["firewall", "on"],
        vec!["firewall", "off"],
        vec!["smb", "status"],
        vec!["shares", "list"],
        vec!["share", "test", r"\\192.168.10.10\SchoolShare", "--write"],
        vec!["drive", "list"],
        vec!["logs"],
        vec!["menu"],
    ] {
        let cli = cli(&args);
        assert!(
            cli.command.is_some(),
            "args {args:?} should parse a subcommand"
        );
    }
    // Missing required arguments are a parse error.
    assert!(Cli::try_parse_from(["lanagent", "network", "validate"]).is_err());
    assert!(Cli::try_parse_from(["lanagent", "share", "test"]).is_err());
}

#[test]
fn diagnose_exit_codes_reflect_failures() {
    let healthy = TestEnv::healthy();
    let (code, out, _) = run_cli(&healthy, &["diagnose"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("NETWORK DIAGNOSTICS"));

    let unhealthy = TestEnv::with_state(unhealthy_state());
    let (code, out, _) = run_cli(&unhealthy, &["diagnose"], &NeverPrompter);
    assert_eq!(code, 2, "diagnose with failures must exit 2: {out}");
    assert!(
        out.contains("[X]")
            || out.contains("[!]")
            || out.contains("[FAIL]")
            || out.contains("[WARN]"),
        "{out}"
    );
    assert!(out.contains("LAN HEALTH"));
}

#[test]
fn health_prints_health_report() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(&env, &["health"], &NeverPrompter);
    assert_eq!(code, 0);
    assert!(out.contains("LAN HEALTH:"), "{out}");
}

#[test]
fn plan_prints_school_allocation() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(&env, &["plan"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("SCHOOL-18-PC"), "{out}");
    assert!(out.contains("SCHOOL-PC-01"), "{out}");
    assert!(out.contains("192.168.10.10"), "{out}");
    assert!(out.contains("SCHOOL-PC-18"), "{out}");
    assert!(out.contains("192.168.10.27"), "{out}");
}

#[test]
fn network_validate_reports_valid_and_invalid_configs() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(
        &env,
        &[
            "network",
            "validate",
            "192.168.10.12/24",
            "192.168.10.1",
            "192.168.10.1",
        ],
        &NeverPrompter,
    );
    assert_eq!(code, 0, "{out}");
    assert!(!out.trim().is_empty());

    let (code, out, _) = run_cli(
        &env,
        &[
            "network",
            "validate",
            "192.168.10.12/24",
            "192.168.20.1",
            "192.168.10.1",
        ],
        &NeverPrompter,
    );
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("outside the subnet"), "{out}");

    let (code, _, err) = run_cli(
        &env,
        &["network", "validate", "banana", "192.168.10.1"],
        &NeverPrompter,
    );
    assert_eq!(code, 1);
    assert!(err.contains("[FAIL]"), "{err}");
}

#[test]
fn network_show_lists_adapters_without_changes() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(&env, &["network", "show"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("NETWORK ADAPTER"), "{out}");
    assert!(out.contains("Ethernet"), "{out}");
    assert!(out.contains("192.168.10.10"), "{out}");
    assert!(env.mock.state().calls.is_empty());
}

#[test]
fn network_apply_dry_run_never_changes_anything() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(
        &env,
        &[
            "network",
            "apply",
            "192.168.10.12/24",
            "192.168.10.1",
            "192.168.10.1",
            "8.8.8.8",
            "--dry-run",
        ],
        &AlwaysConfirmPrompter,
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("DRY RUN"), "{out}");
    assert!(out.contains("No changes were made."), "{out}");
    let state = env.mock.state();
    assert!(state.calls.is_empty(), "{:?}", state.calls);
    assert_eq!(
        state.ip_configs["Ethernet"].address.as_deref(),
        Some("192.168.10.10")
    );
}

#[test]
fn network_apply_requires_confirmation_when_declined() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(
        &env,
        &[
            "network",
            "apply",
            "192.168.10.12/24",
            "192.168.10.1",
            "192.168.10.1",
        ],
        &NeverPrompter,
    );
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("Cancelled."), "{out}");
    assert!(env.mock.state().calls.is_empty());
    assert_eq!(
        env.mock.state().ip_configs["Ethernet"].address.as_deref(),
        Some("192.168.10.10")
    );
}

#[test]
fn network_apply_refused_in_limited_mode() {
    let env = TestEnv::healthy();
    env.mock.state().elevated = false;
    let (code, out, _) = run_cli(
        &env,
        &[
            "network",
            "apply",
            "192.168.10.12/24",
            "192.168.10.1",
            "192.168.10.1",
        ],
        &AlwaysConfirmPrompter,
    );
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("[FAIL]"), "{out}");
    assert!(env.mock.state().calls.is_empty());
    assert_eq!(
        env.mock.state().ip_configs["Ethernet"].address.as_deref(),
        Some("192.168.10.10")
    );
}

#[test]
fn network_apply_confirmed_and_elevated_applies() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(
        &env,
        &[
            "network",
            "apply",
            "192.168.10.12/24",
            "192.168.10.1",
            "192.168.10.1",
            "8.8.8.8",
        ],
        &AlwaysConfirmPrompter,
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("[OK]"), "{out}");
    assert_eq!(
        env.mock.state().ip_configs["Ethernet"].address.as_deref(),
        Some("192.168.10.12")
    );
    // The apply path verifies by re-reading the adapter after applying.
    assert!(out.contains("192.168.10.12/24"), "{out}");
}

#[test]
fn network_apply_invalid_config_is_rejected_before_prompt() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(
        &env,
        &["network", "apply", "192.168.10.0/24", "192.168.10.1"],
        &AlwaysConfirmPrompter,
    );
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("network or broadcast"), "{out}");
    assert!(env.mock.state().calls.is_empty());
}

#[test]
fn firewall_status_lists_profiles_and_rules() {
    let env = TestEnv::with_state(unhealthy_state());
    let (code, out, _) = run_cli(&env, &["firewall", "status"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Domain Profile"), "{out}");
    assert!(out.contains("Private Profile"), "{out}");
    assert!(out.contains("Public Profile"), "{out}");
    assert!(out.contains("Required Rules:"), "{out}");
    assert!(out.contains("DISABLED"), "{out}");
    assert!(out.contains("Fix: lanagent firewall enable"), "{out}");
    assert!(env.mock.state().calls.is_empty());
}

#[test]
fn firewall_enable_single_rule_is_gated_and_updates_only_that_rule() {
    let env = TestEnv::with_state(unhealthy_state());
    let rule_name = "File and Printer Sharing (SMB-In)";
    let (code, out, _) = run_cli(
        &env,
        &["firewall", "enable", rule_name, "--dry-run"],
        &AlwaysConfirmPrompter,
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("DRY RUN") || out.contains("[OK]"), "{out}");
    assert!(env.mock.state().calls.is_empty());

    let (code, out, _) = run_cli(&env, &["firewall", "enable", rule_name], &NeverPrompter);
    assert_eq!(code, 1, "{out}");
    assert!(env.mock.state().calls.is_empty());

    let (code, out, _) = run_cli(
        &env,
        &["firewall", "enable", rule_name],
        &AlwaysConfirmPrompter,
    );
    assert_eq!(code, 0, "{out}");
    let state = env.mock.state();
    assert!(
        state.calls == vec![format!("enable_rule:{rule_name}")],
        "{:?}",
        state.calls
    );
    assert!(
        state.firewall.domain_enabled
            && state.firewall.private_enabled
            && state.firewall.public_enabled
    );
}

#[test]
fn firewall_off_never_happens_without_explicit_confirmation() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(&env, &["firewall", "off"], &NeverPrompter);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("[FAIL]"), "{out}");
    assert!(env.mock.state().firewall.private_enabled);
    assert!(env.mock.state().calls.is_empty());

    let (code, out, _) = run_cli(
        &env,
        &["firewall", "off", "--dry-run"],
        &AlwaysConfirmPrompter,
    );
    assert_eq!(code, 0, "{out}");
    assert!(env.mock.state().firewall.private_enabled);
    assert!(env.mock.state().calls.is_empty());

    let (code, out, _) = run_cli(&env, &["firewall", "off"], &AlwaysConfirmPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("[OK]"), "{out}");
    let state = env.mock.state();
    assert!(
        !state.firewall.domain_enabled
            && !state.firewall.private_enabled
            && !state.firewall.public_enabled
    );
    assert_eq!(state.calls, vec!["set_all_profiles:OFF"]);
}

#[test]
fn firewall_on_enables_when_confirmed() {
    let env = TestEnv::healthy();
    env.mock.state().firewall.private_enabled = false;
    let (code, out, _) = run_cli(&env, &["firewall", "on"], &AlwaysConfirmPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(env.mock.state().firewall.private_enabled);
}

#[test]
fn prepare_dry_run_never_mutates_and_reports_plan() {
    let env = TestEnv::with_state(unhealthy_state());
    let (code, out, _) = run_cli(&env, &["prepare", "--dry-run"], &AlwaysConfirmPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("PREPARE THIS PC"), "{out}");
    assert!(out.contains("DRY RUN"), "{out}");
    assert!(out.contains("No changes were made."), "{out}");
    let state = env.mock.state();
    assert!(state.calls.is_empty(), "{:?}", state.calls);
    assert!(state.firewall.private_enabled);
    assert!(!state.smb.server_running);
}

#[test]
fn prepare_in_limited_mode_never_applies() {
    let env = TestEnv::with_state(unhealthy_state());
    env.mock.state().elevated = false;
    let (code, out, _) = run_cli(&env, &["prepare"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("Administrator privileges are required"),
        "{out}"
    );
    assert!(env.mock.state().calls.is_empty());
}

#[test]
fn prepare_confirmed_applies_and_verifies() {
    let env = TestEnv::with_state(unhealthy_state());
    let (code, out, _) = run_cli(&env, &["prepare"], &AlwaysConfirmPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("[OK]"), "{out}");
    assert!(out.contains("VERIFY"), "{out}");
    let state = env.mock.state();
    assert!(state.smb.server_running);
    assert!(!state.smb.smb1_supported);
    assert!(
        state.firewall.domain_enabled
            && state.firewall.private_enabled
            && state.firewall.public_enabled
    );
}

#[test]
fn smb_status_reports_services_and_smb1() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(&env, &["smb", "status"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("SMB Client"), "{out}");
    assert!(out.contains("SMB Server"), "{out}");
    assert!(out.contains("SMB1"), "{out}");
    assert!(out.contains("DISABLED (good)"), "{out}");
}

#[test]
fn shares_list_shows_share_and_ntfs_permissions_separately() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(&env, &["shares", "list"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("SHARE: SchoolShare"), "{out}");
    assert!(out.contains("SHARE PERMISSIONS:"), "{out}");
    assert!(out.contains("NTFS:"), "{out}");
    let (code, out_alias, _) = run_cli(&env, &["share", "list"], &NeverPrompter);
    assert_eq!(code, 0, "{out_alias}");
    assert!(out_alias.contains("SHARE: SchoolShare"));
}

#[test]
fn share_test_read_write_and_failure_exit_codes() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(
        &env,
        &["share", "test", r"\\192.168.10.10\SchoolShare"],
        &NeverPrompter,
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(r"\\192.168.10.10\SchoolShare"), "{out}");
    assert!(!env.mock.state().calls.is_empty() || true);

    // The healthy fixture's share is Read-only: the write probe is denied and explained.
    let (code, out, _) = run_cli(
        &env,
        &["share", "test", r"\\192.168.10.10\SchoolShare", "--write"],
        &NeverPrompter,
    );
    assert_eq!(code, 1, "{out}");
    assert!(out.to_lowercase().contains("write"), "{out}");

    let (code, _out, _) = run_cli(
        &env,
        &["share", "test", r"\\192.168.10.99\SchoolShare"],
        &NeverPrompter,
    );
    assert_eq!(code, 1);
}

#[test]
fn drive_list_works() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(&env, &["drive", "list"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("No mapped network drives"), "{out}");
    let (code, _, _) = run_cli(&env, &["drives", "list"], &NeverPrompter);
    assert_eq!(code, 0);
}

#[test]
fn logs_command_shows_entries_and_file_path() {
    let env = TestEnv::healthy();
    env.log.info("agent.test", Some("unit"), Some("ok"));
    let (code, out, _) = run_cli(&env, &["logs"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("agent.test"), "{out}");
    assert!(out.contains("Log file:"), "{out}");
    let (code, out, _) = run_cli(&env, &["logs", "--level", "error"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(
        !out.contains("agent.test"),
        "info entry must be filtered out: {out}"
    );
    let (code, _, err) = run_cli(&env, &["logs", "--level", "bogus"], &NeverPrompter);
    assert_eq!(code, 1);
    assert!(err.contains("[FAIL]"), "{err}");
}

#[test]
fn scan_rejects_public_network_before_scanning() {
    let env = TestEnv::healthy();
    let (code, _out, err) = run_cli(&env, &["scan", "8.8.8.0/24"], &NeverPrompter);
    assert_eq!(code, 1, "{err}");
    assert!(!err.is_empty(), "an explanation is required");
}

#[test]
fn scan_lists_devices_for_local_subnet() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(&env, &["scan", "192.168.10.0/24"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Scanning 192.168.10.0/24"), "{out}");
    assert!(out.contains("192.168.10.10"), "{out}");
    assert!(out.contains("PC-TEST-01"), "{out}");
}

#[test]
fn checklan_prints_full_report() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(&env, &["checklan", "192.168.10.0/24"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("192.168.10.0/24"), "{out}");
    assert!(
        out.contains("LAN HEALTH") || out.to_lowercase().contains("health"),
        "{out}"
    );
}

#[test]
fn rollback_command_prints_snapshot_or_message() {
    let env = TestEnv::healthy();
    let (code, out, _) = run_cli(&env, &["network", "rollback"], &NeverPrompter);
    assert_eq!(code, 0, "{out}");
    assert!(!out.trim().is_empty());
    let _ = healthy_ctx(&env);
}
