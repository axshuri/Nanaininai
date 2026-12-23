//! Service-layer tests against the mock platform: diagnostics, dry-run safety,
//! privilege boundaries, fixes, Prepare-PC, Check LAN, scan limits, share and
//! firewall safety rules.

use nanaininai_core::abstractions::OperationContext;
use nanaininai_core::models::{CreateShareRequest, DiagnosticStatus, IpConfig, IpConfigMode};
use nanaininai_core::network::IpValidator;
use nanaininai_services::mock::MockState;
use nanaininai_services::sanitize_scan_cidr;
use nanaininai_tests::{unhealthy_state, TestEnv};

fn static_cfg(ip: &str) -> IpConfig {
    IpConfig {
        mode: IpConfigMode::Static,
        address: Some(ip.to_string()),
        prefix_length: 24,
        gateway: Some("192.168.10.1".into()),
        preferred_dns: Some("192.168.10.1".into()),
        alternate_dns: Some("8.8.8.8".into()),
    }
}

// -------------------------------------------------------------- diagnostics

#[test]
fn healthy_machine_passes_diagnostics_with_high_health() {
    let env = TestEnv::healthy();
    let (results, health) = env.ctx.diagnostics.run_all_with_health(None);
    assert!(!results.is_empty());
    let fails: Vec<_> = results
        .iter()
        .filter(|r| r.status == DiagnosticStatus::Fail)
        .map(|r| format!("{}: {}", r.title, r.message))
        .collect();
    assert!(fails.is_empty(), "unexpected failures: {fails:?}");
    assert!(
        health.score >= 90,
        "health was {}: {}",
        health.score,
        health.render()
    );
    for r in &results {
        assert!(!r.id.is_empty());
        assert!(!r.title.is_empty());
        assert!(!r.message.is_empty());
    }
}

#[test]
fn unhealthy_machine_reports_failures_and_fixes() {
    let env = TestEnv::with_state(unhealthy_state());
    let results = env.ctx.diagnostics.run_all(None);
    let health = env.ctx.diagnostics.compute_health(&results);
    assert!(health.score < 100, "health should drop");
    let with_fix: Vec<_> = results.iter().filter(|r| r.fix_id.is_some()).collect();
    assert!(!with_fix.is_empty(), "expected fixable diagnostics");
    assert!(results.iter().any(|r| r.status != DiagnosticStatus::Pass));
    // Every deduction has a visible explanation.
    for item in health.deductions() {
        assert!(
            !item.reason.trim().is_empty(),
            "deduction without reason: {}",
            item.name
        );
    }
}

// -------------------------------------------------------------- network cfg

#[test]
fn network_dry_run_never_mutates_state() {
    let env = TestEnv::healthy();
    let target = static_cfg("192.168.10.12");
    let plan = env
        .ctx
        .platform
        .network_config
        .build_apply_plan("Ethernet", &target)
        .unwrap();
    assert!(!plan.changes.is_empty());
    let result = env.ctx.platform.network_config.apply_ip_config(
        "Ethernet",
        &target,
        &OperationContext::dry_run(),
    );
    assert!(result.success, "{}", result.message);
    assert!(result.dry_run);
    let state = env.mock.state();
    assert!(
        state.calls.is_empty(),
        "dry run recorded calls: {:?}",
        state.calls
    );
    assert_eq!(
        state.ip_configs["Ethernet"].address.as_deref(),
        Some("192.168.10.10")
    );
}

#[test]
fn network_apply_requires_explicit_confirmation() {
    let env = TestEnv::healthy();
    let target = static_cfg("192.168.10.12");
    let result = env.ctx.platform.network_config.apply_ip_config(
        "Ethernet",
        &target,
        &OperationContext::default(),
    );
    assert!(!result.success, "unconfirmed apply must fail");
    let state = env.mock.state();
    assert!(state.calls.is_empty());
    assert_eq!(
        state.ip_configs["Ethernet"].address.as_deref(),
        Some("192.168.10.10")
    );
}

#[test]
fn network_apply_requires_administrator_privileges() {
    let env = TestEnv::healthy();
    env.mock.state().elevated = false;
    let target = static_cfg("192.168.10.12");
    let result = env.ctx.platform.network_config.apply_ip_config(
        "Ethernet",
        &target,
        &OperationContext::confirmed(),
    );
    assert!(!result.success, "limited-mode apply must fail");
    assert!(!env.ctx.is_elevated());
    let state = env.mock.state();
    assert!(state.calls.is_empty());
    assert_eq!(
        state.ip_configs["Ethernet"].address.as_deref(),
        Some("192.168.10.10")
    );
}

#[test]
fn network_apply_confirmed_and_elevated_updates_state_with_rollback() {
    let env = TestEnv::healthy();
    let before = env
        .ctx
        .platform
        .network_config
        .capture_rollback("Ethernet")
        .unwrap()
        .expect("rollback snapshot");
    assert_eq!(before.previous.address.as_deref(), Some("192.168.10.10"));
    let target = static_cfg("192.168.10.12");
    let result = env.ctx.platform.network_config.apply_ip_config(
        "Ethernet",
        &target,
        &OperationContext::confirmed(),
    );
    assert!(result.success, "{}", result.message);
    {
        let state = env.mock.state();
        assert_eq!(
            state.ip_configs["Ethernet"].address.as_deref(),
            Some("192.168.10.12")
        );
        assert!(state
            .calls
            .iter()
            .any(|c| c.starts_with("apply_ip_config:Ethernet")));
    }
    let after = env
        .ctx
        .platform
        .network_config
        .capture_rollback("Ethernet")
        .unwrap()
        .unwrap();
    assert_eq!(after.previous.address.as_deref(), Some("192.168.10.12"));
}

#[test]
fn network_invalid_configuration_is_rejected_without_side_effects() {
    let env = TestEnv::healthy();
    let bad = IpConfig {
        mode: IpConfigMode::Static,
        address: Some("192.168.10.0".into()),
        prefix_length: 24,
        gateway: Some("192.168.20.1".into()),
        preferred_dns: None,
        alternate_dns: None,
    };
    let confirm = env.ctx.platform.network_config.apply_ip_config(
        "Ethernet",
        &bad,
        &OperationContext::confirmed(),
    );
    assert!(!confirm.success);
    let state = env.mock.state();
    assert!(state.calls.is_empty());
    assert_eq!(
        state.ip_configs["Ethernet"].address.as_deref(),
        Some("192.168.10.10")
    );
    let validation = IpValidator::validate_static(&bad, None);
    assert!(validation.errors.len() >= 2, "{:?}", validation.errors);
}

#[test]
fn dhcp_apply_is_also_gated_and_dry_runnable() {
    let env = TestEnv::healthy();
    env.mock.state().elevated = false;
    let dhcp = IpConfig {
        mode: IpConfigMode::Dhcp,
        address: None,
        prefix_length: 0,
        gateway: None,
        preferred_dns: None,
        alternate_dns: None,
    };
    let limited = env.ctx.platform.network_config.apply_ip_config(
        "Ethernet",
        &dhcp,
        &OperationContext::confirmed(),
    );
    assert!(!limited.success);
    env.mock.state().elevated = true;
    let dry = env.ctx.platform.network_config.apply_ip_config(
        "Ethernet",
        &dhcp,
        &OperationContext::dry_run(),
    );
    assert!(dry.success && dry.dry_run);
    assert!(env.mock.state().calls.is_empty());
    let ok = env.ctx.platform.network_config.apply_ip_config(
        "Ethernet",
        &dhcp,
        &OperationContext::confirmed(),
    );
    assert!(ok.success, "{}", ok.message);
    assert!(env.mock.state().system_info.adapters[0].dhcp_enabled);
}

// ------------------------------------------------------------- fixes/firewall

#[test]
fn fix_plan_is_built_and_dry_run_never_mutates() {
    let env = TestEnv::with_state(unhealthy_state());
    let plan = env.ctx.fixes.build_plan("firewall.enableRequiredRules");
    assert!(!plan.changes.is_empty());
    let before_calls = env.mock.state().calls.clone();
    let result = env
        .ctx
        .fixes
        .apply("firewall.enableRequiredRules", &OperationContext::dry_run());
    assert!(result.success && result.dry_run);
    assert_eq!(env.mock.state().calls, before_calls);
    let smb_rule = env
        .mock
        .state()
        .required_rules
        .iter()
        .find(|(d, _)| d.contains("SMB-In"))
        .and_then(|(_, r)| r.clone())
        .unwrap();
    assert!(!smb_rule.enabled, "dry run must not enable the rule");
}

#[test]
fn fix_apply_requires_confirmation_and_elevation() {
    let env = TestEnv::with_state(unhealthy_state());
    let unconfirmed = env
        .ctx
        .fixes
        .apply("firewall.enableRequiredRules", &OperationContext::default());
    assert!(!unconfirmed.success);
    env.mock.state().elevated = false;
    let limited = env.ctx.fixes.apply(
        "firewall.enableRequiredRules",
        &OperationContext::confirmed(),
    );
    assert!(!limited.success);
    assert!(env.mock.state().calls.is_empty());
}

#[test]
fn fix_apply_enables_only_required_disabled_rules_and_keeps_profiles() {
    let env = TestEnv::with_state(unhealthy_state());
    let result = env.ctx.fixes.apply(
        "firewall.enableRequiredRules",
        &OperationContext::confirmed(),
    );
    assert!(result.success, "{}", result.message);
    let state = env.mock.state();
    assert!(
        state.firewall.domain_enabled
            && state.firewall.private_enabled
            && state.firewall.public_enabled
    );
    let smb_rule = state
        .required_rules
        .iter()
        .find(|(d, _)| d.contains("SMB-In"))
        .and_then(|(_, r)| r.clone())
        .unwrap();
    assert!(smb_rule.enabled);
    assert!(state.calls.iter().all(|c| c.starts_with("enable_rule:")));
    assert!(!state.calls.iter().any(|c| c.contains("set_all_profiles")));
}

#[test]
fn enable_rule_rejects_unknown_rules() {
    let env = TestEnv::healthy();
    let result = env
        .ctx
        .platform
        .firewall
        .enable_rule("Not A Managed Rule", &OperationContext::confirmed());
    assert!(!result.success);
    assert!(env.mock.state().calls.is_empty());
    assert!(env.mock.state().firewall.private_enabled);
}

#[test]
fn firewall_master_switch_requires_explicit_confirmation() {
    let env = TestEnv::healthy();
    let unconfirmed = env
        .ctx
        .platform
        .firewall
        .set_all_profiles(false, &OperationContext::default());
    assert!(!unconfirmed.success);
    {
        let state = env.mock.state();
        assert!(state.firewall.private_enabled);
        assert!(state.calls.is_empty());
    }

    let dry = env
        .ctx
        .platform
        .firewall
        .set_all_profiles(false, &OperationContext::dry_run());
    assert!(dry.success && dry.dry_run);
    assert!(env.mock.state().firewall.public_enabled);

    let ok = env
        .ctx
        .platform
        .firewall
        .set_all_profiles(false, &OperationContext::confirmed());
    assert!(ok.success);
    let state = env.mock.state();
    assert!(
        !state.firewall.domain_enabled
            && !state.firewall.private_enabled
            && !state.firewall.public_enabled
    );
}

#[test]
fn firewall_master_switch_requires_admin() {
    let env = TestEnv::healthy();
    env.mock.state().elevated = false;
    let result = env
        .ctx
        .platform
        .firewall
        .set_all_profiles(false, &OperationContext::confirmed());
    assert!(!result.success);
    assert!(env.mock.state().firewall.private_enabled);
}

// ------------------------------------------------------------------ prepare

#[test]
fn prepare_dry_run_never_changes_the_system() {
    let env = TestEnv::with_state(unhealthy_state());
    let before = env.mock.state().calls.clone();
    let outcome = env.ctx.prepare.execute(true, false, None);
    assert!(outcome.dry_run);
    assert!(!outcome.cancelled);
    assert!(!outcome.inspection.fixes.changes.is_empty());
    let state = env.mock.state();
    assert_eq!(state.calls, before);
    assert!(state.firewall.private_enabled);
    assert!(!state.smb.server_running);
    let smb_rule = state
        .required_rules
        .iter()
        .find(|(d, _)| d.contains("SMB-In"))
        .and_then(|(_, r)| r.clone())
        .unwrap();
    assert!(!smb_rule.enabled);
    assert!(outcome.report.contains("DRY RUN") || outcome.report.contains("No changes"));
}

#[test]
fn prepare_confirmed_applies_fixes_verifies_and_never_disables_firewall() {
    let env = TestEnv::with_state(unhealthy_state());
    let outcome = env.ctx.prepare.execute(false, true, None);
    assert!(!outcome.applied.is_empty(), "expected fixes to be applied");
    for (fix_id, r) in &outcome.applied {
        assert!(r.success, "fix {fix_id} failed: {}", r.message);
    }
    let state = env.mock.state();
    assert!(
        state.smb.server_running,
        "Server service should be started by the fix"
    );
    assert!(!state.smb.smb1_supported, "SMB1 must never be enabled");
    assert!(
        state.firewall.domain_enabled
            && state.firewall.private_enabled
            && state.firewall.public_enabled,
        "Prepare-PC must never disable firewall profiles"
    );
    assert!(!state
        .calls
        .iter()
        .any(|c| c.starts_with("set_all_profiles:OFF")));
    assert!(
        outcome.verification.is_some(),
        "verification diagnostics expected"
    );
    assert!(outcome.verification_health.is_some());
    assert!(outcome.report.contains("PREPARE"));
}

#[test]
fn prepare_cancelled_or_unconfirmed_does_not_apply() {
    let env = TestEnv::with_state(unhealthy_state());
    let before = env.mock.state().calls.clone();
    let outcome = env.ctx.prepare.execute(false, false, None);
    assert!(outcome.cancelled || outcome.applied.is_empty());
    assert_eq!(env.mock.state().calls, before);
}

// ----------------------------------------------------------------- sharing

fn share_request(name: &str, access: &str, identities: &[&str]) -> CreateShareRequest {
    CreateShareRequest {
        local_path: r"D:\SchoolShare".to_string(),
        share_name: name.to_string(),
        description: "test".to_string(),
        access_level: access.to_string(),
        allowed_identities: identities.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn create_share_refuses_everyone_full_control() {
    let env = TestEnv::healthy();
    let before = env.mock.state().shares.len();
    let req = share_request("EveryoneFull", "Full", &["Everyone"]);
    let result = env
        .ctx
        .platform
        .shares
        .create_share(&req, &OperationContext::confirmed());
    assert!(!result.success);
    assert!(
        result.message.to_lowercase().contains("everyone"),
        "{}",
        result.message
    );
    let state = env.mock.state();
    assert_eq!(state.shares.len(), before);
    assert!(state.calls.is_empty());
}

#[test]
fn create_share_dry_run_does_not_mutate() {
    let env = TestEnv::healthy();
    let before = env.mock.state().shares.len();
    let req = share_request("NewShare", "Read", &["Authenticated Users"]);
    let result = env
        .ctx
        .platform
        .shares
        .create_share(&req, &OperationContext::dry_run());
    assert!(result.success && result.dry_run, "{}", result.message);
    let state = env.mock.state();
    assert_eq!(state.shares.len(), before);
    assert!(state.calls.is_empty());
}

#[test]
fn create_share_requires_admin_and_confirmation_then_creates() {
    let env = TestEnv::healthy();
    let req = share_request("NewShare", "Change", &["Authenticated Users"]);
    let unconfirmed = env
        .ctx
        .platform
        .shares
        .create_share(&req, &OperationContext::default());
    assert!(!unconfirmed.success);
    env.mock.state().elevated = false;
    let limited = env
        .ctx
        .platform
        .shares
        .create_share(&req, &OperationContext::confirmed());
    assert!(!limited.success);
    assert!(!env.mock.state().shares.iter().any(|s| s.name == "NewShare"));
    env.mock.state().elevated = true;
    let ok = env
        .ctx
        .platform
        .shares
        .create_share(&req, &OperationContext::confirmed());
    assert!(ok.success, "{}", ok.message);
    {
        let state = env.mock.state();
        let share = state
            .shares
            .iter()
            .find(|s| s.name == "NewShare")
            .expect("share created");
        assert!(share
            .share_permissions
            .iter()
            .all(|p| !p.identity.eq_ignore_ascii_case("Everyone")));
    }
    let listed = env.ctx.platform.shares.list_shares().unwrap();
    let info = listed.iter().find(|s| s.name == "NewShare").unwrap();
    assert!(info
        .share_permissions
        .iter()
        .all(|p| !p.identity.eq_ignore_ascii_case("Everyone")));
    let school = listed.iter().find(|s| s.name == "SchoolShare").unwrap();
    assert!(
        !school.ntfs_permissions.is_empty(),
        "NTFS permissions are reported separately"
    );
}

#[test]
fn remove_share_needs_confirmation_and_admin() {
    let env = TestEnv::healthy();
    assert!(env
        .mock
        .state()
        .shares
        .iter()
        .any(|s| s.name == "SchoolShare"));
    let unconfirmed = env
        .ctx
        .platform
        .shares
        .remove_share("SchoolShare", &OperationContext::default());
    assert!(!unconfirmed.success);
    assert!(env
        .mock
        .state()
        .shares
        .iter()
        .any(|s| s.name == "SchoolShare"));
    let ok = env
        .ctx
        .platform
        .shares
        .remove_share("SchoolShare", &OperationContext::confirmed());
    assert!(ok.success, "{}", ok.message);
    assert!(!env
        .mock
        .state()
        .shares
        .iter()
        .any(|s| s.name == "SchoolShare"));
}

#[test]
fn enable_file_sharing_never_enables_smb1() {
    let env = TestEnv::with_state(unhealthy_state());
    let dry = env
        .ctx
        .platform
        .smb
        .enable_file_sharing(&OperationContext::dry_run());
    assert!(dry.success && dry.dry_run);
    assert!(!env.mock.state().smb.server_running);
    let ok = env
        .ctx
        .platform
        .smb
        .enable_file_sharing(&OperationContext::confirmed());
    assert!(ok.success, "{}", ok.message);
    let state = env.mock.state();
    assert!(state.smb.server_running);
    assert!(!state.smb.smb1_supported, "SMB1 must stay disabled");
}

#[test]
fn share_test_read_and_write_and_unreachable_host() {
    let env = TestEnv::healthy();
    let read = env
        .ctx
        .platform
        .shares
        .test_share(r"\\192.168.10.10\SchoolShare", false);
    assert!(read.success, "{}", read.render());
    // The healthy fixture's share is Read-only, so the write probe must be denied.
    let write = env
        .ctx
        .platform
        .shares
        .test_share(r"\\192.168.10.10\SchoolShare", true);
    assert!(!write.success, "{}", write.render());
    assert!(
        write.render().to_lowercase().contains("write"),
        "{}",
        write.render()
    );
    let unreachable = env
        .ctx
        .platform
        .shares
        .test_share(r"\\192.168.10.99\SchoolShare", false);
    assert!(!unreachable.success);
    assert!(unreachable.render().to_lowercase().contains("445"));
}

// ------------------------------------------------------------ naming/drives

#[test]
fn rename_computer_validates_confirms_and_keeps_workgroup() {
    let env = TestEnv::healthy();
    let before_wg = env.mock.state().system_info.workgroup.clone();
    let invalid = env
        .ctx
        .platform
        .network_config
        .rename_computer("-bad name", &OperationContext::confirmed());
    assert!(!invalid.success);
    let unconfirmed = env
        .ctx
        .platform
        .network_config
        .rename_computer("PC-TEST-02", &OperationContext::default());
    assert!(!unconfirmed.success);
    let ok = env
        .ctx
        .platform
        .network_config
        .rename_computer("PC-TEST-02", &OperationContext::confirmed());
    assert!(ok.success, "{}", ok.message);
    let state = env.mock.state();
    assert_eq!(state.system_info.computer_name, "PC-TEST-02");
    assert_eq!(state.system_info.workgroup, before_wg);
}

#[test]
fn map_drive_validation_dry_run_and_unmap() {
    let env = TestEnv::healthy();
    let dry = env.ctx.platform.drives.map_drive(
        "Z:",
        r"\\192.168.10.10\SchoolShare",
        true,
        None,
        &OperationContext::dry_run(),
    );
    assert!(dry.success && dry.dry_run, "{}", dry.message);
    assert!(env.mock.state().drives.is_empty());
    let invalid = env.ctx.platform.drives.map_drive(
        "A:",
        "not-a-unc",
        false,
        None,
        &OperationContext::confirmed(),
    );
    assert!(!invalid.success);
    let ok = env.ctx.platform.drives.map_drive(
        "Z:",
        r"\\192.168.10.10\SchoolShare",
        true,
        None,
        &OperationContext::confirmed(),
    );
    assert!(ok.success, "{}", ok.message);
    let drives = env.ctx.platform.drives.list_mapped_drives().unwrap();
    assert!(drives.iter().any(|d| d.letter == "Z:" && d.persistent));
    let unmap = env
        .ctx
        .platform
        .drives
        .unmap_drive("Z:", &OperationContext::confirmed());
    assert!(unmap.success, "{}", unmap.message);
    assert!(env
        .ctx
        .platform
        .drives
        .list_mapped_drives()
        .unwrap()
        .is_empty());
}

// ------------------------------------------------------- discovery/checklan

#[test]
fn scan_rejects_public_or_remote_subnets() {
    for cidr in [
        "8.8.8.0/24",
        "172.32.0.0/16",
        "203.0.113.0/24",
        "192.169.1.0/24",
        "not-a-cidr",
    ] {
        assert!(sanitize_scan_cidr(cidr).is_err(), "{cidr} must be rejected");
    }
    let env = TestEnv::healthy();
    assert!(env.ctx.scan_subnet("8.8.8.0/24", 100, None).is_err());
    assert!(env.mock.state().calls.is_empty());
}

#[test]
fn scan_clamps_oversized_private_networks_to_slash22() {
    assert_eq!(
        sanitize_scan_cidr("192.168.10.0/24").unwrap(),
        "192.168.10.0/24"
    );
    let clamped = sanitize_scan_cidr("10.0.0.0/8").unwrap();
    assert!(clamped.ends_with("/22"), "{clamped}");
    let clamped = sanitize_scan_cidr("192.168.0.0/16").unwrap();
    assert!(clamped.ends_with("/22"), "{clamped}");
    let clamped = sanitize_scan_cidr("172.16.0.0/12").unwrap();
    assert!(clamped.ends_with("/22"), "{clamped}");
}

#[test]
fn discovery_returns_only_devices_inside_the_scanned_subnet() {
    let env = TestEnv::healthy();
    let devices = env.ctx.scan_subnet("192.168.10.0/24", 100, None).unwrap();
    assert!(!devices.is_empty());
    assert!(devices.iter().any(|d| d.ip == "192.168.10.10"));
    assert!(devices.iter().all(|d| d.ip.starts_with("192.168.10.")));
    let other = env.ctx.scan_subnet("192.168.11.0/24", 100, None).unwrap();
    assert!(other.is_empty());
}

#[test]
fn checklan_builds_report_with_health_and_tcp_only_devices() {
    let env = TestEnv::healthy();
    // Add a device that answers TCP (SMB) but not ICMP.
    {
        let mut state = env.mock.state();
        state.devices.push(nanaininai_core::models::LanDevice {
            ip: "192.168.10.30".into(),
            hostname: Some("PRINTER-01".into()),
            mac: Some("AA-BB-CC-DD-EE-30".into()),
            online: true,
            latency_ms: None,
            smb_available: true,
            notes: String::new(),
            tcp_only: true,
        });
    }
    let report = env.ctx.check_lan.check(Some("192.168.10.0/24"), None);
    assert!(!report.devices.is_empty());
    assert!(report.health.is_some(), "health should be computed");
    let rendered = report.render();
    assert!(rendered.contains("192.168.10.10"), "{rendered}");
    let tcp_only = report
        .devices
        .iter()
        .find(|d| d.ip == "192.168.10.30")
        .expect("tcp-only device in report");
    assert!(
        tcp_only.online && tcp_only.tcp_only,
        "TCP-only device must not be classified offline"
    );
    assert!(report.online_count() >= 2);
}

#[test]
fn checklan_uses_same_subnet_safety_limit() {
    let env = TestEnv::healthy();
    let report = env.ctx.check_lan.check(Some("8.8.8.0/24"), None);
    // Public subnets are refused; no devices are scanned.
    assert!(
        report.devices.is_empty(),
        "public subnet must not be scanned"
    );
}

// ---------------------------------------------------------------- logging

#[test]
fn operations_are_logged_and_never_contain_credentials() {
    let env = TestEnv::healthy();
    let _ = env.ctx.platform.network_config.apply_ip_config(
        "Ethernet",
        &static_cfg("192.168.10.13"),
        &OperationContext::confirmed(),
    );
    let entries = env.ctx.log.entries(None);
    assert!(!entries.is_empty(), "operations must be logged");
    let text = std::fs::read_to_string(env.ctx.log.log_file_path()).unwrap_or_default();
    for forbidden in ["password", "hunter2", "Passw0rd!"] {
        assert!(
            !text.to_lowercase().contains(forbidden),
            "log leaked {forbidden}: {text}"
        );
    }
    let json: serde_json::Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
    for key in [
        "ts",
        "level",
        "op",
        "target",
        "old",
        "new",
        "result",
        "error",
        "confirmed",
        "dryRun",
    ] {
        assert!(json.get(key).is_some(), "missing JSONL key {key}: {json}");
    }
}

#[test]
fn default_profile_store_contains_school_example() {
    let env = TestEnv::healthy();
    let profiles = env.ctx.profiles.list();
    assert!(profiles.iter().any(|p| p.name == "SCHOOL-18-PC"));
}

#[test]
fn mock_scan_respects_progress_callback() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    let env = TestEnv::healthy();
    let count = Arc::new(AtomicUsize::new(0));
    let c = count.clone();
    let progress = move |_d: &nanaininai_core::models::LanDevice| {
        c.fetch_add(1, Ordering::SeqCst);
    };
    let devices = env
        .ctx
        .scan_subnet("192.168.10.0/24", 100, Some(&progress))
        .unwrap();
    assert_eq!(count.load(Ordering::SeqCst), devices.len());
}

#[test]
fn static_fixture_sanity() {
    let state = MockState::healthy_lan();
    assert!(state.elevated);
    let cfg = static_cfg("192.168.10.12");
    assert!(IpValidator::validate_static(&cfg, None).is_valid());
}
