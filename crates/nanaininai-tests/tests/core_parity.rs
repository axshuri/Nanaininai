//! Ported behavioural tests from the original C# suite
//! (`legacy/csharp/tests/Nanaininai.Tests/IpMathTests.cs`), plus coverage for
//! rules that the original implementation enforced implicitly.

use nanaininai_core::configuration::ProfileStore;
use nanaininai_core::diagnostics::health::{HealthCheck, HealthScorer};
use nanaininai_core::logging::{LogService, LogSink};
use nanaininai_core::models::{DiagnosticStatus, IpConfig, IpConfigMode, OperationPlan};
use nanaininai_core::network::{IpMath, IpPlanner, IpValidator, StrictInput};

fn ip(text: &str) -> u32 {
    IpMath::try_parse_ip(text).unwrap_or_else(|| panic!("expected valid ip: {text}"))
}

fn static_cfg(
    ip: &str,
    prefix: i32,
    gw: Option<&str>,
    dns1: Option<&str>,
    dns2: Option<&str>,
) -> IpConfig {
    IpConfig {
        mode: IpConfigMode::Static,
        address: Some(ip.to_string()),
        prefix_length: prefix,
        gateway: gw.map(str::to_string),
        preferred_dns: dns1.map(str::to_string),
        alternate_dns: dns2.map(str::to_string),
    }
}

// ------------------------------------------------------------------ IpMath

#[test]
fn valid_ips_parse() {
    for text in [
        "192.168.10.10",
        "0.0.0.0",
        "255.255.255.255",
        "10.0.0.1",
        "192.168.1.1 ",
    ] {
        assert!(IpMath::try_parse_ip(text).is_some(), "{text} should parse");
    }
}

#[test]
fn invalid_ips_rejected() {
    for text in [
        "256.1.1.1",
        "192.168.1",
        "192.168.1.1.1",
        "01.2.3.4",
        "a.b.c.d",
        "",
    ] {
        assert!(
            IpMath::try_parse_ip(text).is_none(),
            "{text} must be rejected"
        );
    }
}

#[test]
fn cidr_parses() {
    assert_eq!(IpMath::try_parse_cidr("/24"), Some(24));
    assert_eq!(IpMath::try_parse_cidr("/0"), Some(0));
    assert_eq!(IpMath::try_parse_cidr("/32"), Some(32));
    assert_eq!(IpMath::try_parse_cidr("/8"), Some(8));
}

#[test]
fn bad_cidr_rejected() {
    for text in ["/33", "/-1", "/abc", "24"] {
        assert!(
            IpMath::try_parse_cidr(text).is_none(),
            "{text} must be rejected"
        );
    }
}

#[test]
fn masks_convert_to_prefix() {
    assert_eq!(IpMath::try_parse_mask("255.255.255.0"), Some(24));
    assert_eq!(IpMath::try_parse_mask("255.0.0.0"), Some(8));
    assert_eq!(IpMath::try_parse_mask("255.255.0.0"), Some(16));
    assert_eq!(IpMath::try_parse_mask("255.255.255.252"), Some(30));
    assert_eq!(IpMath::try_parse_mask("0.0.0.0"), Some(0));
}

#[test]
fn non_contiguous_masks_rejected() {
    assert_eq!(IpMath::try_parse_mask("255.0.255.0"), None);
    assert_eq!(IpMath::try_parse_mask("255.255.0.255"), None);
}

#[test]
fn network_and_broadcast_are_computed() {
    let addr = ip("192.168.10.130");
    assert_eq!(
        IpMath::to_string(IpMath::network_of(addr, 25)),
        "192.168.10.128"
    );
    assert_eq!(
        IpMath::to_string(IpMath::broadcast_of(addr, 25)),
        "192.168.10.255"
    );
    assert_eq!(
        IpMath::to_string(IpMath::network_of(addr, 24)),
        "192.168.10.0"
    );
}

#[test]
fn host_range_is_computed() {
    let net = ip("192.168.10.0");
    assert_eq!(
        IpMath::to_string(IpMath::first_host(net, 24)),
        "192.168.10.1"
    );
    assert_eq!(
        IpMath::to_string(IpMath::last_host(net, 24)),
        "192.168.10.254"
    );
    assert_eq!(IpMath::usable_hosts(24), 254);
}

#[test]
fn slash31_and_32_have_no_excluded_addresses() {
    assert_eq!(IpMath::usable_hosts(31), 2);
    assert_eq!(IpMath::usable_hosts(32), 1);
}

#[test]
fn same_subnet_detection() {
    assert!(IpMath::in_same_subnet(
        ip("192.168.10.10"),
        ip("192.168.10.200"),
        24
    ));
    assert!(!IpMath::in_same_subnet(
        ip("192.168.10.10"),
        ip("192.168.11.10"),
        24
    ));
    assert!(!IpMath::in_same_subnet(
        ip("192.168.10.10"),
        ip("192.168.10.200"),
        25
    ));
    assert!(!IpMath::in_same_subnet(
        ip("192.168.10.10"),
        ip("192.168.10.200"),
        26
    ));
}

#[test]
fn reserved_addresses() {
    for addr in ["127.0.0.1", "169.254.5.5", "224.0.0.1", "255.255.255.255"] {
        assert!(IpMath::is_reserved(ip(addr)), "{addr} should be reserved");
    }
    for addr in ["192.168.10.10", "10.1.2.3"] {
        assert!(
            !IpMath::is_reserved(ip(addr)),
            "{addr} should not be reserved"
        );
    }
}

#[test]
fn private_range_detection() {
    assert!(IpMath::is_private_range(ip("192.168.10.10")));
    assert!(IpMath::is_private_range(ip("10.20.30.40")));
    assert!(IpMath::is_private_range(ip("172.16.1.1")));
    assert!(!IpMath::is_private_range(ip("172.32.1.1")));
    assert!(!IpMath::is_private_range(ip("8.8.8.8")));
}

// ------------------------------------------------------------- IpValidator

#[test]
fn valid_static_config_passes() {
    let cfg = static_cfg(
        "192.168.10.10",
        24,
        Some("192.168.10.1"),
        Some("192.168.10.1"),
        Some("8.8.8.8"),
    );
    let r = IpValidator::validate_static(&cfg, None);
    assert!(r.is_valid(), "{:?}", r.errors);
    assert!(r.errors.is_empty());
}

#[test]
fn gateway_outside_subnet_is_error() {
    let cfg = static_cfg(
        "192.168.10.10",
        24,
        Some("192.168.20.1"),
        Some("192.168.10.1"),
        None,
    );
    let r = IpValidator::validate_static(&cfg, None);
    assert!(
        r.errors.iter().any(|e| e.contains("outside the subnet")),
        "{:?}",
        r.errors
    );
}

#[test]
fn gateway_equal_to_self_is_error() {
    let cfg = static_cfg("192.168.10.10", 24, Some("192.168.10.10"), None, None);
    let r = IpValidator::validate_static(&cfg, None);
    assert!(
        r.errors
            .iter()
            .any(|e| e.contains("must not be the address of this PC")),
        "{:?}",
        r.errors
    );
}

#[test]
fn network_and_broadcast_addresses_rejected() {
    for addr in ["192.168.10.0", "192.168.10.255"] {
        let cfg = static_cfg(addr, 24, Some("192.168.10.1"), None, None);
        let r = IpValidator::validate_static(&cfg, None);
        assert!(!r.is_valid(), "{addr} must be rejected");
        assert!(
            r.errors.iter().any(|e| e.contains("network or broadcast")),
            "{addr}: {:?}",
            r.errors
        );
    }
}

#[test]
fn reserved_address_rejected() {
    let cfg = static_cfg("127.0.0.5", 8, None, None, None);
    let r = IpValidator::validate_static(&cfg, None);
    assert!(!r.is_valid());
    assert!(
        r.errors.iter().any(|e| e.contains("reserved")),
        "{:?}",
        r.errors
    );
}

#[test]
fn duplicate_ip_conflict_detected() {
    let cfg = static_cfg("192.168.10.10", 24, Some("192.168.10.1"), None, None);
    let known = vec!["192.168.10.10".to_string()];
    let r = IpValidator::validate_static(&cfg, Some(&known));
    assert!(!r.is_valid());
    assert!(
        r.errors.iter().any(|e| e.contains("conflict")),
        "{:?}",
        r.errors
    );
}

#[test]
fn duplicate_ip_not_triggered_by_other_host() {
    let cfg = static_cfg("192.168.10.10", 24, Some("192.168.10.1"), None, None);
    let known = vec!["192.168.10.11".to_string()];
    let r = IpValidator::validate_static(&cfg, Some(&known));
    assert!(r.is_valid(), "{:?}", r.errors);
}

#[test]
fn invalid_gateway_format_is_error() {
    let cfg = static_cfg("192.168.10.10", 24, Some("not-an-ip"), None, None);
    let r = IpValidator::validate_static(&cfg, None);
    assert!(
        r.errors.iter().any(|e| e.contains("Gateway")),
        "{:?}",
        r.errors
    );
}

#[test]
fn missing_gateway_and_dns_are_warnings_not_errors() {
    let cfg = static_cfg("192.168.10.10", 24, None, None, None);
    let r = IpValidator::validate_static(&cfg, None);
    assert!(r.is_valid());
    assert!(
        r.warnings.iter().any(|w| w.contains("gateway")),
        "{:?}",
        r.warnings
    );
    assert!(
        r.warnings.iter().any(|w| w.contains("DNS")),
        "{:?}",
        r.warnings
    );
}

#[test]
fn invalid_dns_is_error() {
    let cfg = static_cfg(
        "192.168.10.10",
        24,
        Some("192.168.10.1"),
        Some("300.1.1.1"),
        None,
    );
    let r = IpValidator::validate_static(&cfg, None);
    assert!(
        r.errors.iter().any(|e| e.contains("Preferred DNS")),
        "{:?}",
        r.errors
    );
}

#[test]
fn prefix_out_of_range_is_rejected() {
    let cfg = static_cfg("192.168.10.10", 33, None, None, None);
    let r = IpValidator::validate_static(&cfg, None);
    assert!(!r.is_valid());
}

// --------------------------------------------------------------- IpPlanner

fn plan_ips(plan: &nanaininai_core::network::AllocationPlan) -> Vec<String> {
    plan.entries
        .iter()
        .filter(|e| !e.is_gateway && !e.is_reserved)
        .map(|e| e.ip.clone())
        .collect()
}

#[test]
fn plans_18_pcs_without_duplicates() {
    let plan = IpPlanner::plan(
        "192.168.10.0/24",
        18,
        Some("192.168.10.1"),
        None,
        Some("192.168.10.10"),
        "SCHOOL-PC",
        2,
        1,
    );
    assert!(plan.is_valid(), "{:?}", plan.validation.errors);
    let ips = plan_ips(&plan);
    assert_eq!(ips.len(), 18);
    let unique: std::collections::HashSet<_> = ips.iter().collect();
    assert_eq!(unique.len(), ips.len());
    assert_eq!(ips[0], "192.168.10.10");
    assert_eq!(ips[17], "192.168.10.27");
    assert!(plan
        .entries
        .iter()
        .any(|e| e.name == "SCHOOL-PC-01" && e.ip == "192.168.10.10"));
    assert!(plan
        .entries
        .iter()
        .any(|e| e.name == "SCHOOL-PC-18" && e.ip == "192.168.10.27"));
}

#[test]
fn gateway_is_never_allocated() {
    let plan = IpPlanner::plan(
        "192.168.10.0/24",
        254,
        Some("192.168.10.1"),
        None,
        Some("192.168.10.1"),
        "PC",
        1,
        1,
    );
    let allocated = plan_ips(&plan);
    assert!(!allocated.iter().any(|ip| ip == "192.168.10.1"));
}

#[test]
fn extra_reservations_are_skipped() {
    let reserved = vec!["192.168.10.11".to_string()];
    let plan = IpPlanner::plan(
        "192.168.10.0/24",
        3,
        Some("192.168.10.1"),
        Some(&reserved),
        Some("192.168.10.10"),
        "PC",
        1,
        1,
    );
    let ips = plan_ips(&plan);
    assert!(!ips.iter().any(|ip| ip == "192.168.10.11"));
    assert_eq!(ips, vec!["192.168.10.10", "192.168.10.12", "192.168.10.13"]);
}

#[test]
fn network_and_broadcast_never_allocated() {
    let plan = IpPlanner::plan("192.168.10.0/24", 254, None, None, None, "PC", 1, 1);
    let allocated = plan_ips(&plan);
    assert!(!allocated.iter().any(|ip| ip == "192.168.10.0"));
    assert!(!allocated.iter().any(|ip| ip == "192.168.10.255"));
}

#[test]
fn too_small_subnet_is_reported() {
    let plan = IpPlanner::plan("192.168.10.0/30", 5, None, None, None, "PC", 1, 1);
    assert!(!plan.is_valid());
    assert!(
        plan.validation
            .errors
            .iter()
            .any(|e| e.contains("free addresses")),
        "{:?}",
        plan.validation.errors
    );
}

#[test]
fn start_ip_outside_range_is_reported() {
    let plan = IpPlanner::plan(
        "192.168.10.0/24",
        10,
        None,
        None,
        Some("192.168.11.10"),
        "PC",
        1,
        1,
    );
    assert!(!plan.is_valid());
}

#[test]
fn non_cidr_input_is_reported() {
    let plan = IpPlanner::plan("banana", 5, None, None, None, "PC", 1, 1);
    assert!(!plan.is_valid());
}

#[test]
fn gateway_outside_subnet_is_reported() {
    let plan = IpPlanner::plan(
        "192.168.10.0/24",
        5,
        Some("10.0.0.1"),
        None,
        None,
        "PC",
        1,
        1,
    );
    assert!(!plan.is_valid());
}

#[test]
fn smaller_subnet_planning_works() {
    let plan = IpPlanner::plan(
        "192.168.10.16/28",
        13,
        Some("192.168.10.17"),
        None,
        Some("192.168.10.18"),
        "PC",
        2,
        1,
    );
    assert!(plan.is_valid(), "{:?}", plan.validation.errors);
    let ips = plan_ips(&plan);
    assert_eq!(ips.len(), 13);
    assert_eq!(ips[0], "192.168.10.18");
    assert_eq!(ips[12], "192.168.10.30");
    assert!(!ips.iter().any(|ip| ip == "192.168.10.16"));
    assert!(!ips.iter().any(|ip| ip == "192.168.10.31"));
}

#[test]
fn school_profile_allocates_expected_range() {
    let profile = ProfileStore::default_school_profile();
    assert_eq!(profile.name, "SCHOOL-18-PC");
    let plan = IpPlanner::plan_profile(&profile);
    assert!(plan.is_valid(), "{:?}", plan.validation.errors);
    let ips = plan_ips(&plan);
    assert_eq!(ips.len(), 18);
    assert_eq!(ips.first().unwrap(), "192.168.10.10");
    assert_eq!(ips.last().unwrap(), "192.168.10.27");
    assert!(plan
        .entries
        .iter()
        .any(|e| e.is_gateway && e.ip == "192.168.10.1"));
    assert!(!ips
        .iter()
        .any(|ip| ip == "192.168.10.2" || ip == "192.168.10.3"));
    let report = plan.render_report();
    assert!(report.contains("SCHOOL-PC-18"));
}

// ------------------------------------------------------------ HealthScorer

#[test]
fn perfect_checks_score_100() {
    let report = HealthScorer::compute(&[
        HealthCheck::new("Adapter", DiagnosticStatus::Pass, 0, "ok"),
        HealthCheck::new("IPv4", DiagnosticStatus::Pass, 0, "ok"),
        HealthCheck::new("Firewall", DiagnosticStatus::Pass, 0, "ok"),
    ]);
    assert_eq!(report.score, 100);
    assert_eq!(report.deductions().count(), 0);
}

#[test]
fn warnings_deduct_the_specified_points() {
    let report = HealthScorer::compute(&[
        HealthCheck::new("Gateway", DiagnosticStatus::Warn, 5, "gateway silent"),
        HealthCheck::new("DNS", DiagnosticStatus::Warn, 1, "no dns"),
    ]);
    assert_eq!(report.score, 94);
    assert_eq!(report.deductions().count(), 2);
}

#[test]
fn failures_cost_double() {
    let report = HealthScorer::compute(&[HealthCheck::new(
        "File Sharing",
        DiagnosticStatus::Fail,
        15,
        "smb down",
    )]);
    assert_eq!(report.score, 70);
}

#[test]
fn score_never_goes_below_zero() {
    let checks: Vec<HealthCheck> = (0..20)
        .map(|i| HealthCheck::new(format!("C{i}"), DiagnosticStatus::Fail, 15, "bad"))
        .collect();
    let report = HealthScorer::compute(&checks);
    assert_eq!(report.score, 0);
}

#[test]
fn every_deduction_has_a_reason() {
    let report = HealthScorer::compute(&[
        HealthCheck::new("Firewall", DiagnosticStatus::Warn, 5, "ICMP Echo blocked"),
        HealthCheck::new(
            "DNS",
            DiagnosticStatus::Warn,
            1,
            "DNS configuration unavailable",
        ),
    ]);
    for d in report.deductions() {
        assert!(!d.reason.trim().is_empty());
    }
    let reasons: Vec<&str> = report.deductions().map(|d| d.reason.as_str()).collect();
    assert!(reasons.contains(&"ICMP Echo blocked"));
    assert!(reasons.contains(&"DNS configuration unavailable"));
}

#[test]
fn skipped_checks_deduct_nothing_and_say_not_checked() {
    let report = HealthScorer::compute(&[HealthCheck::new(
        "Peer",
        DiagnosticStatus::Skipped,
        2,
        "irrelevant",
    )]);
    assert_eq!(report.score, 100);
    assert_eq!(report.items[0].reason, "not checked");
}

// ------------------------------------------------------------ StrictInput

#[test]
fn share_name_validation() {
    assert!(StrictInput::is_valid_share_name("SchoolShare"));
    assert!(StrictInput::is_valid_share_name("School_Share-01.v2"));
    for bad in ["with space", "-lead", "", "bad;name", "bad$name"] {
        assert!(
            !StrictInput::is_valid_share_name(bad),
            "{bad:?} must be rejected"
        );
    }
}

#[test]
fn local_path_validation() {
    assert!(StrictInput::is_valid_local_path(r"D:\SchoolShare"));
    assert!(StrictInput::is_valid_local_path(r"C:\"));
    for bad in [
        r"\\server\share",
        r"D:\bad<name",
        r"D:\bad|name",
        "D:relative",
        "",
    ] {
        assert!(
            !StrictInput::is_valid_local_path(bad),
            "{bad:?} must be rejected"
        );
    }
}

#[test]
fn unc_path_validation() {
    assert!(StrictInput::is_valid_unc_path(
        r"\\192.168.10.10\SchoolShare"
    ));
    assert!(StrictInput::is_valid_unc_path(r"\\SERVER-01\share"));
    assert!(StrictInput::is_valid_unc_path(r"\\server\share\sub"));
    for bad in [r"\\server", r"\\se rver\share", "http://server/share", ""] {
        assert!(
            !StrictInput::is_valid_unc_path(bad),
            "{bad:?} must be rejected"
        );
    }
}

#[test]
fn computer_name_validation() {
    assert!(StrictInput::is_valid_computer_name("SCHOOL-PC-01"));
    assert!(StrictInput::is_valid_computer_name("PC1"));
    for bad in ["has space", "way-too-long-computer-name", "-bad", ""] {
        assert!(
            !StrictInput::is_valid_computer_name(bad),
            "{bad:?} must be rejected"
        );
    }
}

#[test]
fn identity_validation() {
    assert!(StrictInput::is_valid_identity("Authenticated Users"));
    for bad in ["bad&pipe", "bad;semi", "bad$var"] {
        assert!(
            !StrictInput::is_valid_identity(bad),
            "{bad:?} must be rejected"
        );
    }
}

#[test]
fn drive_letter_validation() {
    assert!(StrictInput::is_valid_drive_letter("Z:"));
    assert!(StrictInput::is_valid_drive_letter("D:"));
    assert!(StrictInput::is_valid_drive_letter("z:"));
    for bad in ["A:", "B:", "C:", "ZZ:", "1:", "Z"] {
        assert!(
            !StrictInput::is_valid_drive_letter(bad),
            "{bad:?} must be rejected"
        );
    }
}

// ------------------------------------------------------- Plan and logging

#[test]
fn dry_run_plan_renders_changes_without_applying() {
    let mut plan = OperationPlan::new("Configure IPv4 on 'Ethernet'");
    plan.add_change("Address", "Set IPv4 to 192.168.10.10/24");
    plan.add_change("Gateway", "Set Gateway to 192.168.10.1");
    let text = plan.render(true);
    assert!(text.contains("DRY RUN"));
    assert!(text.contains("No changes were made."));
    assert!(text.contains("192.168.10.10/24"));
    assert!(text.contains("Set Gateway to 192.168.10.1"));
}

#[test]
fn log_service_scrubs_credential_material() {
    let dir = nanaininai_tests::temp_dir("log-redact");
    let log = LogService::new(Some(&dir));
    log.error("share.create", Some("S"), Some("password=hunter2 failed"));
    log.info(
        "drive.map",
        Some(r"\\server\share"),
        Some("token=abcdef123456 used"),
    );
    let entries = log.entries(None);
    let err_entry = entries
        .iter()
        .find(|e| e.operation == "share.create")
        .unwrap();
    let message = err_entry.error_message.clone().unwrap_or_default();
    assert!(message.contains("REDACTED"), "{message}");
    assert!(!message.contains("hunter2"), "{message}");
    let drive_entry = entries.iter().find(|e| e.operation == "drive.map").unwrap();
    let result = drive_entry.result.clone().unwrap_or_default();
    assert!(!result.contains("abcdef123456"), "{result}");
}

#[test]
fn log_service_writes_structured_file() {
    let dir = nanaininai_tests::temp_dir("log-file");
    let log = LogService::new(Some(&dir));
    log.info("network.apply", Some("Ethernet"), Some("ok"));
    let path = log.log_file_path();
    assert!(
        std::path::Path::new(&path).exists(),
        "log file {path} should exist"
    );
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"op\":\"network.apply\""), "{text}");
    assert!(text.contains("\"level\":\"Info\""), "{text}");
    let json: serde_json::Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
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
fn profile_store_bundles_the_school_18_pc_example() {
    let p = ProfileStore::default_school_profile();
    assert_eq!(p.name, "SCHOOL-18-PC");
    assert_eq!(p.network_cidr, "192.168.10.0/24");
    assert_eq!(p.gateway, "192.168.10.1");
    assert_eq!(p.start_ip, "192.168.10.10");
    assert_eq!(p.pc_count, 18);
    assert_eq!(p.name_prefix, "SCHOOL-PC");
    assert_eq!(p.name_padding, 2);
    assert!(p.reserved_ips.contains(&"192.168.10.2".to_string()));
    assert!(p.reserved_ips.contains(&"192.168.10.3".to_string()));
}

#[test]
fn profile_store_roundtrip_uses_pascal_case_json() {
    let dir = nanaininai_tests::temp_dir("profiles");
    let path = dir.join("profiles.json");
    {
        let store = ProfileStore::open_at(&path);
        let mut p = ProfileStore::default_school_profile();
        p.name = "CUSTOM-LAB".into();
        p.pc_count = 4;
        store.upsert(p).unwrap();
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"Name\""), "{text}");
    assert!(text.contains("\"NetworkCidr\""), "{text}");
    assert!(text.contains("\"PcCount\""), "{text}");
    let reopened = ProfileStore::open_at(&path);
    let found = reopened.find("CUSTOM-LAB").expect("profile must persist");
    assert_eq!(found.pc_count, 4);
    assert!(reopened.find("SCHOOL-18-PC").is_some());
}
