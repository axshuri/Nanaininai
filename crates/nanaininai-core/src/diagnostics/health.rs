use crate::models::{DiagnosticStatus, HealthItem, HealthReport};

/// A single check input to the health scorer.
#[derive(Debug, Clone)]
pub struct HealthCheck {
    pub name: String,
    pub status: DiagnosticStatus,
    pub deduction_when_failing: i32,
    pub fail_reason: String,
}

impl HealthCheck {
    pub fn new(
        name: impl Into<String>,
        status: DiagnosticStatus,
        deduction_when_failing: i32,
        fail_reason: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            status,
            deduction_when_failing,
            fail_reason: fail_reason.into(),
        }
    }
}

/// Computes the transparent LAN health score.
///
/// Every deduction is explicit and carried into the report so nothing is ever
/// hidden from the administrator. A warning deducts `deduction_when_failing`;
/// a hard failure deducts double; skipped checks deduct nothing and say
/// "not checked".
pub struct HealthScorer;

impl HealthScorer {
    pub fn compute(checks: &[HealthCheck]) -> HealthReport {
        let mut report = HealthReport::default();
        let mut score = HealthReport::MAX_SCORE;

        for check in checks {
            let mut item = HealthItem {
                name: check.name.clone(),
                status: check.status,
                deduction: 0,
                reason: check.fail_reason.clone(),
            };
            match check.status {
                DiagnosticStatus::Pass | DiagnosticStatus::Info => {
                    item.deduction = 0;
                    item.reason = check.fail_reason.clone();
                }
                DiagnosticStatus::Warn => {
                    item.deduction = check.deduction_when_failing;
                }
                DiagnosticStatus::Fail => {
                    item.deduction = check.deduction_when_failing.saturating_mul(2);
                }
                DiagnosticStatus::Skipped => {
                    item.deduction = 0;
                    item.reason = "not checked".to_string();
                }
            }
            score -= item.deduction;
            report.items.push(item);
        }

        report.score = score.clamp(0, HealthReport::MAX_SCORE);
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perfect_checks_score_100() {
        let report = HealthScorer::compute(&[
            HealthCheck::new("Adapter", DiagnosticStatus::Pass, 0, "ok"),
            HealthCheck::new("IPv4", DiagnosticStatus::Pass, 0, "ok"),
        ]);
        assert_eq!(report.score, 100);
        assert_eq!(report.deductions().count(), 0);
    }

    #[test]
    fn failure_costs_double() {
        let report = HealthScorer::compute(&[HealthCheck::new(
            "File Sharing",
            DiagnosticStatus::Fail,
            15,
            "smb down",
        )]);
        assert_eq!(report.score, 70);
    }

    #[test]
    fn score_never_below_zero() {
        let checks: Vec<HealthCheck> = (0..20)
            .map(|i| HealthCheck::new(format!("C{i}"), DiagnosticStatus::Fail, 15, "bad"))
            .collect();
        assert_eq!(HealthScorer::compute(&checks).score, 0);
    }
}
