use std::sync::Weak;

use nanaininai_core::abstractions::OperationContext;
use nanaininai_core::models::{DiagnosticResult, DiagnosticStatus, OperationPlan, OperationResult};

use crate::diagnostic_engine::DiagnosticProgress;
use crate::AgentContext;

/// Result of the "PREPARE THIS PC" inspection stage (SCAN + DIAGNOSE + PLAN).
#[derive(Debug, Clone, Default)]
pub struct PrepareResult {
    pub checks: Vec<DiagnosticResult>,
    pub fixes: OperationPlan,
}

impl PrepareResult {
    pub fn ready(&self) -> bool {
        self.checks
            .iter()
            .all(|c| matches!(c.status, DiagnosticStatus::Pass | DiagnosticStatus::Info))
    }

    pub fn has_warnings(&self) -> bool {
        self.checks
            .iter()
            .any(|c| c.status == DiagnosticStatus::Warn)
    }

    pub fn has_failures(&self) -> bool {
        self.checks
            .iter()
            .any(|c| c.status == DiagnosticStatus::Fail)
    }

    pub fn status_label(&self) -> &'static str {
        if self.ready() {
            "READY"
        } else if self.has_warnings() {
            "READY WITH WARNINGS"
        } else {
            "NEEDS FIXES"
        }
    }
}

/// Result of executing the full Prepare-PC pipeline.
#[derive(Debug, Clone)]
pub struct PrepareOutcome {
    pub dry_run: bool,
    pub cancelled: bool,
    pub inspection: PrepareResult,
    pub applied: Vec<(String, OperationResult)>,
    /// Re-run of the diagnostics after applying (VERIFY stage); None on dry-run/cancel.
    pub verification: Option<Vec<DiagnosticResult>>,
    pub verification_health: Option<nanaininai_core::models::HealthReport>,
    pub report: String,
}

/// The "PREPARE THIS PC" workflow.
///
/// Pipeline: SCAN -> DIAGNOSE -> PLAN -> CONFIRM -> APPLY -> VERIFY -> REPORT.
pub struct PrepareWorkflow {
    ctx: Weak<AgentContext>,
}

/// Fix ids applied by Prepare-PC, in order. None of them ever disables a
/// firewall profile or enables SMB1.
pub const PREPARE_FIX_ORDER: [&str; 3] = [
    "firewall.enableRequiredRules",
    "smb.enableFileSharing",
    "network.setPrivate",
];

impl PrepareWorkflow {
    pub fn from_weak(ctx: Weak<AgentContext>) -> Self {
        Self { ctx }
    }

    fn ctx(&self) -> std::sync::Arc<AgentContext> {
        self.ctx
            .upgrade()
            .expect("AgentContext must outlive its services")
    }

    /// SCAN + DIAGNOSE + PLAN: runs the battery and aggregates one fix plan.
    pub fn run(&self, progress: Option<DiagnosticProgress<'_>>) -> PrepareResult {
        let ctx = self.ctx();
        let mut result = PrepareResult::default();

        let checks = ctx.diagnostics.run_all(progress);
        result.checks = checks.clone();

        // Aggregate fixable findings into one plan (each FixId once).
        let mut fixes = OperationPlan::new("Recommended fixes for this PC");
        let mut seen: Vec<String> = Vec::new();
        for check in checks.iter().filter(|c| c.fix_id.is_some()) {
            let fix_id = check.fix_id.clone().unwrap_or_default();
            if seen.contains(&fix_id) {
                continue;
            }
            seen.push(fix_id.clone());
            let plan = ctx.fixes.build_plan(&fix_id);
            for change in plan.changes {
                fixes.add_change(&change.category, change.description);
            }
        }

        // Computer name / workgroup advisory (never changed automatically).
        if let Ok(sys) = ctx.platform.system_info.system_info() {
            let upper = sys.computer_name.to_uppercase();
            if upper.starts_with("DESKTOP-") || upper.starts_with("WIN-") {
                fixes.add_change(
                    "Naming",
                    format!(
                        "Optional: rename computer '{}' to match the naming scheme (e.g. SCHOOL-PC-01) in the Naming section",
                        sys.computer_name
                    ),
                );
            }
            if !sys.is_domain_joined && sys.workgroup.eq_ignore_ascii_case("WORKGROUP") {
                fixes.add_change(
                    "Workgroup",
                    format!(
                        "Optional: join a named workgroup (currently '{}') - see Workgroup instructions; change requires confirmation and a restart",
                        sys.workgroup
                    ),
                );
            }
        }

        result.fixes = fixes;
        let target = ctx
            .platform
            .system_info
            .system_info()
            .map(|s| s.computer_name)
            .unwrap_or_default();
        ctx.log.info(
            "prepare.run",
            Some(&target),
            Some(&format!(
                "checks={} fixes={}",
                result.checks.len(),
                result.fixes.changes.len()
            )),
        );
        result
    }

    /// Executes the full pipeline with a dry-run or explicit confirmation.
    ///
    /// - `dry_run`: inspects, plans and reports; never changes the system.
    /// - `confirmed == false`: stops after the plan preview (cancelled).
    /// - `confirmed == true`: applies each planned fix, then re-runs diagnostics
    ///   to verify the resulting state and produces the final report.
    pub fn execute(
        &self,
        dry_run: bool,
        confirmed: bool,
        progress: Option<DiagnosticProgress<'_>>,
    ) -> PrepareOutcome {
        let ctx = self.ctx();
        let inspection = self.run(progress);
        let mut report = String::new();
        report.push_str("PREPARE THIS PC\n\n");
        for c in &inspection.checks {
            report.push_str(&format!("{} {:<24} {}\n", c.symbol(), c.title, c.message));
        }
        report.push_str(&format!("\nSTATUS: {}\n", inspection.status_label()));

        if !inspection.fixes.changes.is_empty() {
            report.push_str("\nPREVIEW\n");
            report.push_str(&inspection.fixes.render(dry_run));
            if dry_run {
                report.push_str("\nDRY RUN: no changes were made.\n");
                return PrepareOutcome {
                    dry_run: true,
                    cancelled: false,
                    inspection,
                    applied: Vec::new(),
                    verification: None,
                    verification_health: None,
                    report,
                };
            }
        }

        if !confirmed {
            report.push_str("\nCancelled: no changes were made.\n");
            return PrepareOutcome {
                dry_run: false,
                cancelled: true,
                inspection,
                applied: Vec::new(),
                verification: None,
                verification_health: None,
                report,
            };
        }

        // APPLY
        let op_ctx = OperationContext::confirmed();
        let mut applied: Vec<(String, OperationResult)> = Vec::new();
        for fix_id in PREPARE_FIX_ORDER {
            let plan = ctx.fixes.build_plan(fix_id);
            if plan.changes.is_empty() {
                continue;
            }
            let r = ctx.fixes.apply(fix_id, &op_ctx);
            report.push_str(&format!(
                "{} {fix_id}: {}\n",
                if r.success { "[OK]" } else { "[FAIL]" },
                r.message
            ));
            if let Some(details) = r.details.as_deref().filter(|d| !d.is_empty()) {
                report.push_str(&format!("    {details}\n"));
            }
            applied.push((fix_id.to_string(), r));
        }
        if applied.is_empty() && inspection.fixes.changes.is_empty() {
            report.push_str("\nNo fixes were required.\n");
        }

        // VERIFY
        let verification = ctx.diagnostics.run_all(None);
        let verification_health = ctx.diagnostics.compute_health(&verification);
        report.push_str(&format!(
            "\nVERIFY\nLAN HEALTH after changes: {} / {}\n",
            verification_health.score,
            nanaininai_core::models::HealthReport::MAX_SCORE
        ));
        for c in &verification {
            report.push_str(&format!("{} {:<24} {}\n", c.symbol(), c.title, c.message));
        }
        let all_ok = applied.iter().all(|(_, r)| r.success);
        report.push_str(&format!(
            "\nREPORT\nRESULT: {}\n",
            if all_ok {
                "SUCCESS"
            } else {
                "COMPLETED WITH FAILURES"
            }
        ));

        ctx.log.info(
            "prepare.execute",
            None,
            Some(&format!(
                "applied={} ok={} health={}",
                applied.len(),
                all_ok,
                verification_health.score
            )),
        );

        PrepareOutcome {
            dry_run: false,
            cancelled: false,
            inspection,
            applied,
            verification: Some(verification),
            verification_health: Some(verification_health),
            report,
        }
    }
}
