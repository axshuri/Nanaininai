use std::sync::Weak;

use nanaininai_core::abstractions::OperationContext;
use nanaininai_core::models::{OperationPlan, OperationResult};

use crate::AgentContext;

/// Turns diagnostic findings into concrete, previewable fixes.
///
/// Every fix follows the same preview -> confirm -> apply pipeline and never
/// disables a firewall profile or enables SMB1.
pub struct FixService {
    ctx: Weak<AgentContext>,
}

impl FixService {
    pub fn from_weak(ctx: Weak<AgentContext>) -> Self {
        Self { ctx }
    }

    fn ctx(&self) -> std::sync::Arc<AgentContext> {
        self.ctx
            .upgrade()
            .expect("AgentContext must outlive its services")
    }

    pub fn build_plan(&self, fix_id: &str) -> OperationPlan {
        let ctx = self.ctx();
        let mut plan = OperationPlan::new(fix_id);
        match fix_id {
            "firewall.enableRequiredRules" => {
                plan.title = "Enable required LAN firewall rules".to_string();
                let required = ctx.platform.firewall.required_rules();
                for (display, rule) in required {
                    let needs_enable = rule.as_ref().map(|r| !r.enabled).unwrap_or(true);
                    if needs_enable {
                        let name = rule
                            .as_ref()
                            .map(|r| r.name.clone())
                            .unwrap_or_else(|| display.clone());
                        plan.add_change("Firewall", format!("Enable rule: {name}"));
                    }
                }
            }
            "smb.enableFileSharing" => {
                plan.title = "Enable File and Printer Sharing".to_string();
                plan.add_change(
                    "Services",
                    "Start the 'Server' (LanmanServer) service, startup type: Automatic",
                );
                plan.add_change("SMB", "Enable SMB2 protocol (SMB1 stays disabled)");
                plan.add_change(
                    "Firewall",
                    "Enable 'File and Printer Sharing' inbound rules",
                );
            }
            "network.setPrivate" => {
                plan.title = "Change network profile to Private".to_string();
                plan.warning =
                    "Only change this on a trusted LAN. The current profile is Public.".to_string();
                plan.add_change(
                    "Profile",
                    "Set the active network connection profile to Private",
                );
            }
            _ => {
                plan.add_change("?", format!("Unknown fix '{fix_id}'"));
            }
        }
        plan
    }

    pub fn apply(&self, fix_id: &str, ctx_op: &OperationContext) -> OperationResult {
        let ctx = self.ctx();
        match fix_id {
            "firewall.enableRequiredRules" => {
                if ctx_op.dry_run {
                    return Self::dry_run_result(&self.build_plan(fix_id));
                }
                let required = ctx.platform.firewall.required_rules();
                let mut messages: Vec<String> = Vec::new();
                let mut all_ok = true;
                for (_, rule) in required {
                    if let Some(rule) = rule.filter(|r| !r.enabled) {
                        let r = ctx.platform.firewall.enable_rule(&rule.name, ctx_op);
                        all_ok &= r.success;
                        messages.push(r.message);
                    }
                }
                let details = Some(messages.join("\n"));
                if all_ok {
                    OperationResult::ok("Required firewall rules enabled.", details)
                } else {
                    OperationResult::fail("Some rules could not be enabled.", details, None)
                }
            }
            "smb.enableFileSharing" => {
                if ctx_op.dry_run {
                    return Self::dry_run_result(&self.build_plan(fix_id));
                }
                let smb_result = ctx.platform.smb.enable_file_sharing(ctx_op);
                if smb_result.success {
                    let fw = ctx
                        .platform
                        .firewall
                        .enable_rule("File and Printer Sharing (SMB-In)", ctx_op);
                    let details = format!(
                        "{}\n{}",
                        smb_result.details.clone().unwrap_or_default(),
                        fw.message
                    );
                    OperationResult::ok(smb_result.message, Some(details))
                } else {
                    smb_result
                }
            }
            "network.setPrivate" => {
                if ctx_op.dry_run {
                    return Self::dry_run_result(&self.build_plan(fix_id));
                }
                ctx.platform
                    .network_config
                    .set_network_category("Private", ctx_op)
            }
            _ => OperationResult::fail(format!("Unknown fix '{fix_id}'."), None, None),
        }
    }

    fn dry_run_result(plan: &OperationPlan) -> OperationResult {
        OperationResult::dry_run_ok(plan.render(true))
    }
}
