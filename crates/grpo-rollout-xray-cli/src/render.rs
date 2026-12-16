use grpo_rollout_xray_core::{AnalysisReport, DiffReport};

pub fn render_analysis_text(rep: &AnalysisReport, share_url: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "GRPO Rollout X-Ray ({}) | {} rollouts across {} groups (avg {:.1}/group)\n",
        rep.format.as_str(),
        rep.total_rollouts,
        rep.total_groups,
        rep.avg_group_size
    ));
    out.push_str(&format!(
        "Effective Batch (std>0): {}/{} ({:.1}%) | Dead-Zero: {} | Dead-One: {} | Const: {}\n",
        rep.active_groups,
        rep.total_groups,
        rep.effective_batch_pct,
        rep.dead_zero_groups,
        rep.dead_one_groups,
        rep.dead_const_groups
    ));
    out.push_str(&format!(
        "Reward: mean={:.3} std={:.3} | Tokens: mean={:.0} p95={} (<think> {:.1}%) | Truncated: {}/{} ({:.1}%)\n",
        rep.mean_reward,
        rep.reward_std,
        rep.mean_tokens,
        rep.p95_tokens,
        rep.think_share_pct,
        rep.truncated_count,
        rep.total_rollouts,
        rep.truncation_pct
    ));
    out.push_str(&format!(
        "Length-Reward Pearson r: {:+.3} | Collapsed Groups: {}/{} ({:.1}%) | Loop Rollouts: {}\n",
        rep.length_reward_pearson_r,
        rep.collapsed_groups,
        rep.total_groups,
        rep.degen_groups_pct,
        rep.degen_rollouts
    ));
    if let (Some(fmt), Some(acc), Some(gap)) = (
        rep.format_reward_mean,
        rep.acc_reward_mean,
        rep.format_acc_gap,
    ) {
        out.push_str(&format!(
            "Sub-Rewards: format={fmt:.3} | accuracy={acc:.3} | format-acc gap={gap:+.3}\n"
        ));
    }

    if !rep.diagnostics.is_empty() {
        out.push_str("\nDiagnostics:\n");
        for d in &rep.diagnostics {
            out.push_str(&format!(
                "  [{}] {}: {}\n",
                d.severity.as_str().to_uppercase(),
                d.kind,
                d.detail
            ));
        }
    }

    if !rep.groups.is_empty() {
        out.push_str("\nPriority Groups (top 10):\n");
        for g in rep.groups.iter().take(10) {
            out.push_str(&format!(
                "  {:<18} n={:<3} status={:<12} mean={:.2} std={:.2} trunc={} uniq={:.0}%\n",
                g.group_id,
                g.rollout_count,
                g.status.as_str(),
                g.mean_reward,
                g.std_reward,
                g.truncated_count,
                g.unique_ratio * 100.0
            ));
        }
    }

    if let Some(url) = share_url {
        out.push_str(&format!("\nShare URL (zero-upload): {url}\n"));
    }
    out
}

pub fn render_analysis_markdown(rep: &AnalysisReport, share_url: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str("### GRPO Rollout X-Ray Report\n\n");
    out.push_str("| Metric | Value |\n|---|---|\n");
    out.push_str(&format!("| Format | `{}` |\n", rep.format.as_str()));
    out.push_str(&format!(
        "| Rollouts / Groups | {} rollouts / {} groups (avg {:.1}) |\n",
        rep.total_rollouts, rep.total_groups, rep.avg_group_size
    ));
    out.push_str(&format!(
        "| Effective Batch (`std(reward) > 0`) | **{}/{} ({:.1}%)** |\n",
        rep.active_groups, rep.total_groups, rep.effective_batch_pct
    ));
    out.push_str(&format!(
        "| Dead Groups (`std == 0`) | {} all-zero, {} all-one, {} constant |\n",
        rep.dead_zero_groups, rep.dead_one_groups, rep.dead_const_groups
    ));
    out.push_str(&format!(
        "| Reward (mean / std) | {:.3} / {:.3} |\n",
        rep.mean_reward, rep.reward_std
    ));
    if let (Some(fmt), Some(acc), Some(gap)) = (
        rep.format_reward_mean,
        rep.acc_reward_mean,
        rep.format_acc_gap,
    ) {
        out.push_str(&format!(
            "| Format vs Accuracy | format `{fmt:.3}`, accuracy `{acc:.3}` (gap `{gap:+.3}`) |\n"
        ));
    }
    out.push_str(&format!(
        "| Tokens (mean / p95 / `<think>`) | {:.0} / {} / {:.1}% |\n",
        rep.mean_tokens, rep.p95_tokens, rep.think_share_pct
    ));
    out.push_str(&format!(
        "| Truncation Rate | {}/{} ({:.1}%) |\n",
        rep.truncated_count, rep.total_rollouts, rep.truncation_pct
    ));
    out.push_str(&format!(
        "| Length-Reward Pearson `r` | `{:+.3}` |\n",
        rep.length_reward_pearson_r
    ));
    out.push_str(&format!(
        "| Collapsed / Loop Groups | {}/{} ({:.1}%) |\n",
        rep.collapsed_groups, rep.total_groups, rep.degen_groups_pct
    ));

    if !rep.diagnostics.is_empty() {
        out.push_str("\n#### Diagnostics\n");
        for d in &rep.diagnostics {
            out.push_str(&format!(
                "- **[{}]** `{}`: {}\n",
                d.severity.as_str().to_uppercase(),
                d.kind,
                d.detail
            ));
        }
    }

    if let Some(url) = share_url {
        out.push_str(&format!("\n[Open Zero-Upload Interactive X-Ray]({url})\n"));
    }
    out
}

pub fn render_diff_text(diff: &DiffReport, share_url: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "GRPO Rollout Diff | before: {} rollouts ({} groups) -> after: {} rollouts ({} groups)\n",
        diff.before_rollouts, diff.before_groups, diff.after_rollouts, diff.after_groups
    ));
    out.push_str(&format!(
        "Effective Batch (std>0): {:.1}% -> {:.1}% ({:+.1} pp)\n",
        diff.before_effective_batch_pct,
        diff.after_effective_batch_pct,
        diff.effective_batch_delta_pct
    ));
    out.push_str(&format!(
        "Mean Reward: {:.3} -> {:.3} ({:+.3})\n",
        diff.before_mean_reward, diff.after_mean_reward, diff.mean_reward_delta
    ));
    out.push_str(&format!(
        "Truncation Rate: {:.1}% -> {:.1}% ({:+.1} pp)\n",
        diff.before_truncation_pct, diff.after_truncation_pct, diff.truncation_delta_pct
    ));
    out.push_str(&format!(
        "Collapsed Groups: {:.1}% -> {:.1}% ({:+.1} pp)\n",
        diff.before_degen_groups_pct, diff.after_degen_groups_pct, diff.degen_groups_delta_pct
    ));
    out.push_str(&format!(
        "Length-Reward Pearson r: {:+.3} -> {:+.3}\n",
        diff.before_length_corr, diff.after_length_corr
    ));
    if diff.regression_detected {
        out.push_str("\nREGRESSION DETECTED:\n");
        for r in &diff.regression_reasons {
            out.push_str(&format!("  - {r}\n"));
        }
    } else {
        out.push_str("\nStatus: PASS (no regression detected)\n");
    }
    if let Some(url) = share_url {
        out.push_str(&format!("\nShare URL (after): {url}\n"));
    }
    out
}

pub fn render_diff_markdown(diff: &DiffReport, share_url: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str("### GRPO Rollout Diff\n\n");
    out.push_str("| Metric | Before | After | Delta |\n|---|---:|---:|---:|\n");
    out.push_str(&format!(
        "| Effective Batch (`std>0`) | {:.1}% | {:.1}% | {:+.1} pp |\n",
        diff.before_effective_batch_pct,
        diff.after_effective_batch_pct,
        diff.effective_batch_delta_pct
    ));
    out.push_str(&format!(
        "| Mean Reward | {:.3} | {:.3} | {:+.3} |\n",
        diff.before_mean_reward, diff.after_mean_reward, diff.mean_reward_delta
    ));
    out.push_str(&format!(
        "| Truncation Rate | {:.1}% | {:.1}% | {:+.1} pp |\n",
        diff.before_truncation_pct, diff.after_truncation_pct, diff.truncation_delta_pct
    ));
    out.push_str(&format!(
        "| Collapsed Groups | {:.1}% | {:.1}% | {:+.1} pp |\n",
        diff.before_degen_groups_pct, diff.after_degen_groups_pct, diff.degen_groups_delta_pct
    ));
    out.push_str(&format!(
        "| Length-Reward `r` | {:+.3} | {:+.3} | {:+.3} |\n",
        diff.before_length_corr,
        diff.after_length_corr,
        diff.after_length_corr - diff.before_length_corr
    ));

    if diff.regression_detected {
        out.push_str("\n**Regression Detected:**\n");
        for r in &diff.regression_reasons {
            out.push_str(&format!("- {r}\n"));
        }
    } else {
        out.push_str("\n**Status:** PASS\n");
    }
    if let Some(url) = share_url {
        out.push_str(&format!("\n[Open Candidate Snapshot]({url})\n"));
    }
    out
}
