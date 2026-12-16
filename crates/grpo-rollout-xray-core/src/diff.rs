use crate::analyzer::analyze_str;
use crate::model::DiffReport;

pub fn diff_rollouts(
    before_input: &str,
    after_input: &str,
    max_active_drop_pct: f64,
) -> Result<DiffReport, String> {
    let before = analyze_str(before_input)?;
    let after = analyze_str(after_input)?;

    let effective_batch_delta_pct = after.effective_batch_pct - before.effective_batch_pct;
    let mean_reward_delta = after.mean_reward - before.mean_reward;
    let truncation_delta_pct = after.truncation_pct - before.truncation_pct;
    let degen_groups_delta_pct = after.degen_groups_pct - before.degen_groups_pct;

    let mut regression_reasons = Vec::new();
    if effective_batch_delta_pct < -max_active_drop_pct.abs() {
        regression_reasons.push(format!(
            "Effective gradient-bearing groups dropped by {:.1} pp ({:.1}% -> {:.1}%)",
            effective_batch_delta_pct.abs(),
            before.effective_batch_pct,
            after.effective_batch_pct
        ));
    }
    if truncation_delta_pct > max_active_drop_pct.abs() {
        regression_reasons.push(format!(
            "Length truncation increased by +{:.1} pp ({:.1}% -> {:.1}%)",
            truncation_delta_pct, before.truncation_pct, after.truncation_pct
        ));
    }
    if degen_groups_delta_pct > max_active_drop_pct.abs() {
        regression_reasons.push(format!(
            "Collapsed/degenerate groups increased by +{:.1} pp ({:.1}% -> {:.1}%)",
            degen_groups_delta_pct, before.degen_groups_pct, after.degen_groups_pct
        ));
    }

    Ok(DiffReport {
        before_rollouts: before.total_rollouts,
        after_rollouts: after.total_rollouts,
        before_groups: before.total_groups,
        after_groups: after.total_groups,
        before_effective_batch_pct: before.effective_batch_pct,
        after_effective_batch_pct: after.effective_batch_pct,
        effective_batch_delta_pct,
        before_mean_reward: before.mean_reward,
        after_mean_reward: after.mean_reward,
        mean_reward_delta,
        before_truncation_pct: before.truncation_pct,
        after_truncation_pct: after.truncation_pct,
        truncation_delta_pct,
        before_degen_groups_pct: before.degen_groups_pct,
        after_degen_groups_pct: after.degen_groups_pct,
        degen_groups_delta_pct,
        before_length_corr: before.length_reward_pearson_r,
        after_length_corr: after.length_reward_pearson_r,
        regression_detected: !regression_reasons.is_empty(),
        regression_reasons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_effective_batch_regression() {
        let healthy = r#"{"uid":"a","output":"ok","reward":1.0}
{"uid":"a","output":"bad","reward":0.0}
{"uid":"b","output":"ok2","reward":1.0}
{"uid":"b","output":"bad2","reward":0.0}"#;
        let collapsed = r#"{"uid":"a","output":"bad","reward":0.0}
{"uid":"a","output":"bad","reward":0.0}
{"uid":"b","output":"bad2","reward":0.0}
{"uid":"b","output":"bad2","reward":0.0}"#;
        let diff = diff_rollouts(healthy, collapsed, 10.0).unwrap();
        assert!(diff.regression_detected);
        assert!((diff.effective_batch_delta_pct - (-100.0)).abs() < 0.01);
    }
}
