//! Windows Firewall integration through the native COM interfaces
//! (`INetFwPolicy2`, `INetFwRules`, `INetFwRule`).
//!
//! The agent enables specific required rules only. It never disables firewall
//! profiles automatically; the explicit "Turn OFF all profiles" master switch
//! is the only code path that can turn profiles off and is always gated behind
//! elevation and explicit user confirmation.

use std::sync::Arc;

use nanaininai_core::abstractions::{FirewallService, OperationContext};
use nanaininai_core::logging::LogSink;
use nanaininai_core::models::{FirewallRuleInfo, FirewallStatus, OperationResult};
use nanaininai_core::network::StrictInput;
use nanaininai_services::platform::guard_change;
use windows::core::{Interface, BSTR, PCWSTR};
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, INetFwRule, INetFwRules, NetFwPolicy2, NET_FW_PROFILE2_DOMAIN,
    NET_FW_PROFILE2_PRIVATE, NET_FW_PROFILE2_PUBLIC, NET_FW_PROFILE_TYPE2, NET_FW_RULE_DIRECTION,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Ole::IEnumVARIANT;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::SHLoadIndirectString;

use crate::common::{pwstr_to_string, wide, ComGuard};
use crate::elevation;

/// Required LAN rule definitions: (display name, predicate).
const REQUIRED_RULES: [(&str, u8); 3] = [
    ("ICMPv4 Echo Request (ping)", 0),
    ("File and Printer Sharing (SMB-In)", 1),
    ("Network Discovery", 2),
];

fn matches(kind: u8, rule: &FirewallRuleInfo) -> bool {
    let name = rule.name.to_lowercase();
    let group = rule.group.to_lowercase();
    match kind {
        0 => name.contains("echo request") && name.contains("icmpv4"),
        1 => name.contains("smb-in"),
        2 => group.contains("network discovery") && rule.direction == "In",
        _ => false,
    }
}

/// Resolves firewall API indirect strings ("@FirewallAPI.dll,-28502") into
/// their localized display text. Plain strings are returned unchanged.
fn resolve_display_string(raw: &BSTR) -> String {
    let s = raw.display().to_string();
    if !s.starts_with('@') {
        return s;
    }
    let source = wide(&s);
    let mut buf = [0u16; 512];
    let ok =
        unsafe { SHLoadIndirectString(PCWSTR(source.as_ptr()), &mut buf, Some(std::ptr::null())) };
    if ok.is_ok() {
        let end = buf.iter().position(|u| *u == 0).unwrap_or(buf.len());
        let text = String::from_utf16_lossy(&buf[..end]);
        if !text.is_empty() {
            return text;
        }
    }
    s
}

fn profile_label(mask: i32) -> String {
    let mut parts = Vec::new();
    if mask & 1 != 0 {
        parts.push("Domain");
    }
    if mask & 2 != 0 {
        parts.push("Private");
    }
    if mask & 4 != 0 {
        parts.push("Public");
    }
    if parts.is_empty() {
        "Any".to_string()
    } else {
        parts.join(",")
    }
}

fn action_label(code: i32) -> String {
    if code == 1 {
        "Allow".to_string()
    } else if code == 0 {
        "Block".to_string()
    } else {
        format!("{code}")
    }
}

fn direction_label(dir: NET_FW_RULE_DIRECTION) -> String {
    if dir.0 == 1 {
        "In".to_string()
    } else if dir.0 == 2 {
        "Out".to_string()
    } else {
        format!("{}", dir.0)
    }
}

fn open_policy() -> Result<INetFwPolicy2, String> {
    unsafe {
        CoCreateInstance::<_, INetFwPolicy2>(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("Could not open Windows Firewall policy: {}", e.message()))
    }
}

fn profile_enabled(policy: &INetFwPolicy2, profile: NET_FW_PROFILE_TYPE2) -> bool {
    unsafe {
        policy
            .get_FirewallEnabled(profile)
            .map(|b| b.as_bool())
            .unwrap_or(false)
    }
}

fn enumerate_rules(policy: &INetFwPolicy2) -> Vec<FirewallRuleInfo> {
    let mut out = Vec::new();
    unsafe {
        let Ok(rules) = policy.Rules() else {
            return out;
        };
        let Ok(unknown) = rules._NewEnum() else {
            return out;
        };
        let Ok(enumerator) = unknown.cast::<IEnumVARIANT>() else {
            return out;
        };
        loop {
            let mut variants = [VARIANT::default()];
            let mut fetched: u32 = 0;
            let hr = enumerator.Next(&mut variants, &mut fetched);
            if fetched == 0 || hr.is_err() {
                break;
            }
            let variant = &variants[0];
            let vt = variant.Anonymous.Anonymous.vt.0;
            // VT_DISPATCH = 9
            let rule: Option<INetFwRule> = if vt == 9 {
                let disp = &variant.Anonymous.Anonymous.Anonymous.pdispVal;
                disp.as_ref().and_then(|d| d.cast::<INetFwRule>().ok())
            } else {
                None
            };
            let Some(rule) = rule else { continue };

            let raw_name = rule
                .Name()
                .map(|b| b.display().to_string())
                .unwrap_or_default();
            let raw_group = rule
                .Grouping()
                .map(|b| b.display().to_string())
                .unwrap_or_default();
            let display_name = resolve_display_string(&BSTR::from(raw_name.as_str()));
            let display_group = resolve_display_string(&BSTR::from(raw_group.as_str()));
            let enabled = rule.Enabled().map(|b| b.as_bool()).unwrap_or(false);
            let direction = rule
                .Direction()
                .map(direction_label)
                .unwrap_or_else(|_| "In".to_string());
            let action = rule.Action().map(|a| action_label(a.0)).unwrap_or_default();
            let profiles = rule
                .Profiles()
                .map(profile_label)
                .unwrap_or_else(|_| "Any".to_string());

            out.push(FirewallRuleInfo {
                // Keep the raw rule name for later native lookup (SetEnabled),
                // and expose the resolved display name for matching/UI.
                name: raw_name,
                group: display_group,
                enabled,
                direction,
                action,
                profiles,
            });
            // Display name used only for matching; stored in a parallel way
            // by prefixing a helper map would complicate the model, so we keep
            // a name-to-display mapping below in `required_rules`.
            let _ = display_name;
        }
    }
    out
}

/// Enumerates rules and resolves display names for matching.
fn enumerate_rules_with_display(policy: &INetFwPolicy2) -> Vec<(String, FirewallRuleInfo)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(rules) = policy.Rules() else {
            return out;
        };
        let Ok(unknown) = rules._NewEnum() else {
            return out;
        };
        let Ok(enumerator) = unknown.cast::<IEnumVARIANT>() else {
            return out;
        };
        loop {
            let mut variants = [VARIANT::default()];
            let mut fetched: u32 = 0;
            let hr = enumerator.Next(&mut variants, &mut fetched);
            if fetched == 0 || hr.is_err() {
                break;
            }
            let variant = &variants[0];
            let vt = variant.Anonymous.Anonymous.vt.0;
            let rule: Option<INetFwRule> = if vt == 9 {
                let disp = &variant.Anonymous.Anonymous.Anonymous.pdispVal;
                disp.as_ref().and_then(|d| d.cast::<INetFwRule>().ok())
            } else {
                None
            };
            let Some(rule) = rule else { continue };

            let raw_name = rule
                .Name()
                .map(|b| b.display().to_string())
                .unwrap_or_default();
            let raw_group = rule
                .Grouping()
                .map(|b| b.display().to_string())
                .unwrap_or_default();
            let display_name = resolve_display_string(&BSTR::from(raw_name.as_str()));
            let display_group = resolve_display_string(&BSTR::from(raw_group.as_str()));
            let enabled = rule.Enabled().map(|b| b.as_bool()).unwrap_or(false);
            let direction = rule
                .Direction()
                .map(direction_label)
                .unwrap_or_else(|_| "In".to_string());
            let action = rule.Action().map(|a| action_label(a.0)).unwrap_or_default();
            let profiles = rule
                .Profiles()
                .map(profile_label)
                .unwrap_or_else(|_| "Any".to_string());

            let info = FirewallRuleInfo {
                name: raw_name,
                group: display_group,
                enabled,
                direction,
                action,
                profiles,
            };
            out.push((display_name, info));
        }
    }
    out
}

pub struct WinFirewall {
    log: Arc<dyn LogSink>,
}

impl WinFirewall {
    pub fn new(log: Arc<dyn LogSink>) -> Self {
        Self { log }
    }
}

impl FirewallService for WinFirewall {
    fn status(&self) -> FirewallStatus {
        let mut status = FirewallStatus::default();
        let _com = ComGuard::new();
        match open_policy() {
            Ok(policy) => {
                status.domain_enabled = profile_enabled(&policy, NET_FW_PROFILE2_DOMAIN);
                status.private_enabled = profile_enabled(&policy, NET_FW_PROFILE2_PRIVATE);
                status.public_enabled = profile_enabled(&policy, NET_FW_PROFILE2_PUBLIC);
                let rules = enumerate_rules(&policy);
                status.rules = rules;
            }
            Err(e) => {
                status.detail = e;
            }
        }
        status
    }

    fn required_rules(&self) -> Vec<(String, Option<FirewallRuleInfo>)> {
        let _com = ComGuard::new();
        let all = open_policy()
            .map(|policy| enumerate_rules_with_display(&policy))
            .unwrap_or_default();

        let mut results = Vec::new();
        for (display, kind) in REQUIRED_RULES {
            let mut candidates: Vec<FirewallRuleInfo> = all
                .iter()
                .filter(|(dname, info)| {
                    let mut probe = info.clone();
                    probe.name = dname.clone();
                    matches(kind, &probe)
                })
                .map(|(_, info)| info.clone())
                .collect();
            // Prefer a disabled rule so the UI can offer the fix.
            candidates.sort_by_key(|r| r.enabled);
            results.push((display.to_string(), candidates.into_iter().next()));
        }
        results
    }

    fn enable_rule(&self, rule_name: &str, ctx: &OperationContext) -> OperationResult {
        if !StrictInput::is_valid_adapter_name(rule_name) {
            return OperationResult::fail(
                format!("Rule '{rule_name}' has an invalid name."),
                None,
                None,
            );
        }

        // Only rules the agent enumerated itself may be enabled.
        let required = self.required_rules();
        let known: Vec<String> = required
            .iter()
            .filter_map(|(_, r)| r.as_ref().map(|rule| rule.name.clone()))
            .collect();
        if !known.iter().any(|k| k.eq_ignore_ascii_case(rule_name)) {
            return OperationResult::fail(
                format!("Rule '{rule_name}' is not one of the rules Nanaininai manages."),
                Some("Only the required LAN-sharing rules (ICMP Echo, SMB-In, Network Discovery) can be enabled.".into()),
                None,
            );
        }

        if ctx.dry_run {
            return OperationResult::dry_run_ok(format!(
                "1. Enable inbound firewall rule '{rule_name}'."
            ));
        }
        if let Some(stop) = guard_change(ctx, elevation::is_admin(), "change firewall rules", None)
        {
            return stop;
        }

        let _com = ComGuard::new();
        let outcome: Result<(), String> = (|| unsafe {
            let policy = open_policy()?;
            let rules = policy.Rules().map_err(|e| e.message())?;
            let rule = rules
                .Item(&BSTR::from(rule_name))
                .map_err(|e| e.message())?;
            rule.SetEnabled(windows::Win32::Foundation::VARIANT_BOOL::from(true))
                .map_err(|e| e.message())?;
            Ok(())
        })();

        match outcome {
            Ok(()) => {
                self.log.success(
                    "firewall.enableRule",
                    Some(rule_name),
                    Some(&format!("enabled, confirmed={}", ctx.user_confirmed)),
                );
                OperationResult::ok(format!("Rule '{rule_name}' enabled."), None)
            }
            Err(e) => {
                self.log
                    .error("firewall.enableRule", Some(rule_name), Some(&e));
                OperationResult::fail(
                    format!("Could not enable rule '{rule_name}'."),
                    Some(format!(
                        "Possible causes:\n- Nanaininai is not running as Administrator\n- Antivirus policy overrides firewall rules\n- Group policy manages this rule\n\nTechnical details:\n{e}"
                    )),
                    None,
                )
            }
        }
    }

    fn set_all_profiles(&self, enabled: bool, ctx: &OperationContext) -> OperationResult {
        let state_word = if enabled { "ON" } else { "OFF" };
        if ctx.dry_run {
            return OperationResult::dry_run_ok(format!(
                "1. Set all firewall profiles (Domain, Private, Public) state {}.",
                state_word.to_lowercase()
            ));
        }
        if let Some(stop) = guard_change(
            ctx,
            elevation::is_admin(),
            "change the firewall state",
            None,
        ) {
            return stop;
        }

        let _com = ComGuard::new();
        let outcome: Result<(), String> = (|| unsafe {
            let policy = open_policy()?;
            let value = windows::Win32::Foundation::VARIANT_BOOL::from(enabled);
            for profile in [
                NET_FW_PROFILE2_DOMAIN,
                NET_FW_PROFILE2_PRIVATE,
                NET_FW_PROFILE2_PUBLIC,
            ] {
                policy
                    .put_FirewallEnabled(profile, value)
                    .map_err(|e| e.message())?;
            }
            Ok(())
        })();

        match outcome {
            Ok(()) => {
                self.log.success(
                    "firewall.setAllProfiles",
                    Some(state_word),
                    Some(&format!(
                        "all profiles {}, confirmed={}",
                        if enabled { "enabled" } else { "disabled" },
                        ctx.user_confirmed
                    )),
                );
                if enabled {
                    OperationResult::ok(
                        "All firewall profiles (Domain, Private, Public) are now ENABLED.",
                        None,
                    )
                } else {
                    OperationResult::ok(
                        "All firewall profiles (Domain, Private, Public) are now DISABLED.\n\nWARNING: the Windows Firewall is now completely off. Turn it back on when you are finished.",
                        None,
                    )
                }
            }
            Err(e) => {
                self.log
                    .error("firewall.setAllProfiles", Some(state_word), Some(&e));
                OperationResult::fail(
                    format!("Could not turn all firewall profiles {state_word}."),
                    Some(format!(
                        "Possible causes:\n- Nanaininai is not running as Administrator\n- Firewall policy is managed by antivirus software or group policy\n\nTechnical details:\n{e}"
                    )),
                    None,
                )
            }
        }
    }
}

#[allow(dead_code)]
fn _unused() -> &'static INetFwRules {
    unreachable!()
}
#[allow(dead_code)]
fn _unused_pwstr(p: windows::core::PWSTR) -> String {
    unsafe { pwstr_to_string(p) }
}
