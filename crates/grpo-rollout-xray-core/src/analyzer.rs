use std::collections::{BTreeMap, HashSet};

use crate::model::{
    AnalysisReport, Diagnostic, GroupStatus, GroupSummary, ParsedBatch, RolloutPoint,
    RolloutSample, Severity,
};
use crate::parser::parse_rollouts;

fn mean(vals: &[f64]) -> f64 {
    if vals.is_empty() {
        0.0
    } else {
        vals.iter().sum::<f64>() / vals.len() as f64
    }
}

fn std_dev(vals: &[f64], m: f64) -> f64 {
    if vals.len() <= 1 {
        return 0.0;
    }
    let var = vals.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / vals.len() as f64;
    var.sqrt()
}

fn pearson_r(xs: &[f64], ys: &[f64]) -> f64 {
    if xs.len() < 2 || xs.len() != ys.len() {
        return 0.0;
    }
    let mx = mean(xs);
    let my = mean(ys);
    let mut num = 0.0;
    let mut dx2 = 0.0;
    let mut dy2 = 0.0;
    for (x, y) in xs.iter().zip(ys.iter()) {
        let dx = x - mx;
        let dy = y - my;
        num += dx * dy;
        dx2 += dx * dx;
        dy2 += dy * dy;
    }
    let denom = (dx2 * dy2).sqrt();
    if denom <= 1e-12 {
        0.0
    } else {
        (num / denom).clamp(-1.0, 1.0)
    }
}

fn normalized_fingerprint(s: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for w in s.split_whitespace().take(36) {
        for b in w.bytes() {
            hash ^= b.to_ascii_lowercase() as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash ^= b' ' as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn analyze_str(input: &str) -> Result<AnalysisReport, String> {
    let batch = parse_rollouts(input)?;
    Ok(analyze_batch(&batch))
}

pub fn analyze_batch(batch: &ParsedBatch) -> AnalysisReport {
    let mut grouped: BTreeMap<String, Vec<&RolloutSample>> = BTreeMap::new();
    for s in &batch.samples {
        grouped.entry(s.group_id.clone()).or_default().push(s);
    }

    let mut groups: Vec<GroupSummary> = Vec::with_capacity(grouped.len());
    let mut active_groups = 0usize;
    let mut dead_zero_groups = 0usize;
    let mut dead_one_groups = 0usize;
    let mut dead_const_groups = 0usize;
    let mut singleton_groups = 0usize;
    let mut collapsed_groups = 0usize;

    let mut active_group_ids: HashSet<String> = HashSet::new();

    for (gid, items) in &grouped {
        let rewards: Vec<f64> = items.iter().map(|s| s.reward).collect();
        let lens: Vec<f64> = items.iter().map(|s| s.tokens as f64).collect();
        let mr = mean(&rewards);
        let sr = std_dev(&rewards, mr);
        let min_r = rewards.iter().copied().fold(f64::INFINITY, f64::min);
        let max_r = rewards.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mt = mean(&lens);
        let trunc = items.iter().filter(|s| s.truncated).count();
        let degen = items.iter().filter(|s| s.has_repetition_loop).count();

        let unique_fps: HashSet<u64> = items
            .iter()
            .map(|s| normalized_fingerprint(&s.completion))
            .collect();
        let unique_ratio = if items.is_empty() {
            1.0
        } else {
            unique_fps.len() as f64 / items.len() as f64
        };

        let status = if items.len() < 2 {
            singleton_groups += 1;
            GroupStatus::Singleton
        } else if sr <= 1e-6 {
            if mr <= 0.05 {
                dead_zero_groups += 1;
                GroupStatus::DeadZero
            } else if mr >= 0.95 {
                dead_one_groups += 1;
                GroupStatus::DeadOne
            } else {
                dead_const_groups += 1;
                GroupStatus::DeadConstant
            }
        } else {
            active_groups += 1;
            active_group_ids.insert(gid.clone());
            GroupStatus::Active
        };

        if (items.len() >= 2 && unique_ratio <= 0.5) || (degen * 2 >= items.len() && degen > 0) {
            collapsed_groups += 1;
        }

        let prompt_preview = items
            .iter()
            .find(|s| !s.prompt_preview.is_empty())
            .map(|s| s.prompt_preview.clone())
            .unwrap_or_default();

        let corr = pearson_r(&lens, &rewards);

        groups.push(GroupSummary {
            group_id: gid.clone(),
            prompt_preview,
            rollout_count: items.len(),
            mean_reward: mr,
            std_reward: sr,
            min_reward: min_r,
            max_reward: max_r,
            mean_tokens: mt,
            truncated_count: trunc,
            unique_ratio,
            degen_count: degen,
            status,
            length_reward_corr: corr,
        });
    }

    // Sort groups so dead/problematic groups surface first, then by rollout_count desc
    groups.sort_by(|a, b| {
        let rank = |s: GroupStatus| match s {
            GroupStatus::DeadZero => 0,
            GroupStatus::DeadOne => 1,
            GroupStatus::DeadConstant => 2,
            GroupStatus::Singleton => 3,
            GroupStatus::Active => 4,
        };
        rank(a.status)
            .cmp(&rank(b.status))
            .then_with(|| b.truncated_count.cmp(&a.truncated_count))
            .then_with(|| b.degen_count.cmp(&a.degen_count))
            .then_with(|| a.group_id.cmp(&b.group_id))
    });

    let total_rollouts = batch.samples.len();
    let total_groups = groups.len();
    let avg_group_size = if total_groups == 0 {
        0.0
    } else {
        total_rollouts as f64 / total_groups as f64
    };
    let effective_batch_pct = if total_groups == 0 {
        0.0
    } else {
        (active_groups as f64 / total_groups as f64) * 100.0
    };

    let all_rewards: Vec<f64> = batch.samples.iter().map(|s| s.reward).collect();
    let all_tokens_f: Vec<f64> = batch.samples.iter().map(|s| s.tokens as f64).collect();
    let mut sorted_tokens: Vec<usize> = batch.samples.iter().map(|s| s.tokens).collect();
    sorted_tokens.sort_unstable();
    let p95_tokens = if sorted_tokens.is_empty() {
        0
    } else {
        let idx = ((sorted_tokens.len() as f64) * 0.95).ceil() as usize;
        sorted_tokens[idx.saturating_sub(1).min(sorted_tokens.len() - 1)]
    };

    let mean_reward = mean(&all_rewards);
    let reward_std = std_dev(&all_rewards, mean_reward);
    let mean_tokens = mean(&all_tokens_f);

    let acc_vals: Vec<f64> = batch.samples.iter().filter_map(|s| s.acc_reward).collect();
    let fmt_vals: Vec<f64> = batch
        .samples
        .iter()
        .filter_map(|s| s.format_reward)
        .collect();
    let acc_reward_mean = if acc_vals.is_empty() {
        None
    } else {
        Some(mean(&acc_vals))
    };
    let format_reward_mean = if fmt_vals.is_empty() {
        None
    } else {
        Some(mean(&fmt_vals))
    };
    let format_acc_gap = match (format_reward_mean, acc_reward_mean) {
        (Some(f), Some(a)) => Some(f - a),
        _ => None,
    };

    let total_tokens_sum: usize = batch.samples.iter().map(|s| s.tokens).sum();
    let think_tokens_sum: usize = batch.samples.iter().map(|s| s.think_tokens).sum();
    let think_share_pct = if total_tokens_sum == 0 {
        0.0
    } else {
        (think_tokens_sum as f64 / total_tokens_sum as f64) * 100.0
    };

    let truncated_count = batch.samples.iter().filter(|s| s.truncated).count();
    let truncation_pct = if total_rollouts == 0 {
        0.0
    } else {
        (truncated_count as f64 / total_rollouts as f64) * 100.0
    };

    let degen_rollouts = batch
        .samples
        .iter()
        .filter(|s| s.has_repetition_loop)
        .count();
    let degen_pct = if total_rollouts == 0 {
        0.0
    } else {
        (degen_rollouts as f64 / total_rollouts as f64) * 100.0
    };
    let degen_groups_pct = if total_groups == 0 {
        0.0
    } else {
        (collapsed_groups as f64 / total_groups as f64) * 100.0
    };

    let length_reward_pearson_r = pearson_r(&all_tokens_f, &all_rewards);

    let mut diagnostics = Vec::new();
    let dead_total = dead_zero_groups + dead_one_groups + dead_const_groups;
    if total_groups > 0 && effective_batch_pct < 50.0 {
        diagnostics.push(Diagnostic {
            severity: Severity::High,
            kind: "dead_advantage_collapse".to_string(),
            group_id: None,
            detail: format!(
                "{dead_total}/{total_groups} groups have std(reward)==0 (zero GRPO policy gradient): {dead_zero_groups} all-zero, {dead_one_groups} all-one, {dead_const_groups} constant. Effective batch utilization is {effective_batch_pct:.1}%."
            ),
        });
    } else if dead_total > 0 {
        diagnostics.push(Diagnostic {
            severity: Severity::Info,
            kind: "dead_groups_present".to_string(),
            group_id: None,
            detail: format!(
                "{dead_total}/{total_groups} groups have zero reward variance ({dead_zero_groups} all-zero, {dead_one_groups} all-one, {dead_const_groups} constant)."
            ),
        });
    }

    if truncation_pct >= 20.0 {
        diagnostics.push(Diagnostic {
            severity: Severity::High,
            kind: "truncation_collapse".to_string(),
            group_id: None,
            detail: format!(
                "{truncated_count}/{total_rollouts} rollouts ({truncation_pct:.1}%) hit max_tokens/length truncation before emitting an answer."
            ),
        });
    }

    if let (Some(fmt_m), Some(acc_m), Some(gap)) =
        (format_reward_mean, acc_reward_mean, format_acc_gap)
    {
        if gap >= 0.50 && fmt_m >= 0.75 {
            diagnostics.push(Diagnostic {
                severity: Severity::High,
                kind: "format_accuracy_decoupling".to_string(),
                group_id: None,
                detail: format!(
                    "Format reward saturated at {fmt_m:.2} while accuracy reward remains {acc_m:.2} (gap {gap:+.2}) — policy may be farming formatting tags without solving tasks."
                ),
            });
        }
    }

    if length_reward_pearson_r >= 0.45 {
        diagnostics.push(Diagnostic {
            severity: Severity::Medium,
            kind: "positive_length_reward_bias".to_string(),
            group_id: None,
            detail: format!(
                "Strong positive length-reward correlation (Pearson r = {length_reward_pearson_r:+.2}) — inspect for verbosity reward hacking."
            ),
        });
    } else if length_reward_pearson_r <= -0.45 {
        diagnostics.push(Diagnostic {
            severity: Severity::Medium,
            kind: "long_rollout_failure_bias".to_string(),
            group_id: None,
            detail: format!(
                "Negative length-reward correlation (Pearson r = {length_reward_pearson_r:+.2}) — longer rollouts fail or truncate disproportionately."
            ),
        });
    }

    if degen_groups_pct >= 15.0 {
        diagnostics.push(Diagnostic {
            severity: Severity::High,
            kind: "intra_group_degeneration".to_string(),
            group_id: None,
            detail: format!(
                "{collapsed_groups}/{total_groups} groups ({degen_groups_pct:.1}%) show duplicate completion collapse or 5-gram repetition loops ({degen_rollouts} looping rollouts)."
            ),
        });
    }

    for g in groups.iter().take(5) {
        if g.status == GroupStatus::DeadZero && g.truncated_count > 0 {
            diagnostics.push(Diagnostic {
                severity: Severity::Medium,
                kind: "group_dead_zero_truncated".to_string(),
                group_id: Some(g.group_id.clone()),
                detail: format!(
                    "Group {} ({} rollouts) scored 0.0 across all samples with {}/{} truncated.",
                    g.group_id, g.rollout_count, g.truncated_count, g.rollout_count
                ),
            });
        }
    }

    let points: Vec<RolloutPoint> = batch
        .samples
        .iter()
        .take(500)
        .map(|s| RolloutPoint {
            group_id: s.group_id.clone(),
            tokens: s.tokens,
            reward: s.reward,
            truncated: s.truncated,
            group_active: active_group_ids.contains(&s.group_id),
        })
        .collect();

    AnalysisReport {
        format: batch.format,
        total_rollouts,
        total_groups,
        avg_group_size,
        active_groups,
        dead_zero_groups,
        dead_one_groups,
        dead_const_groups,
        singleton_groups,
        effective_batch_pct,
        mean_reward,
        reward_std,
        acc_reward_mean,
        format_reward_mean,
        format_acc_gap,
        mean_tokens,
        p95_tokens,
        think_share_pct,
        truncated_count,
        truncation_pct,
        length_reward_pearson_r,
        degen_rollouts,
        degen_pct,
        collapsed_groups,
        degen_groups_pct,
        diagnostics,
        groups,
        points,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_dead_zero_collapse_and_format_decoupling() {
        let input = r#"{"uid":"q1","output":"<think>loop loop loop loop loop loop loop loop loop loop</think>0","reward":0.1,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"length"}
{"uid":"q1","output":"<think>loop loop loop loop loop loop loop loop loop loop</think>0","reward":0.1,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"length"}
{"uid":"q2","output":"<think>ok</think>4","reward":1.1,"reward_extra_info":{"acc":1.0,"format":1.0},"finish_reason":"stop"}
{"uid":"q2","output":"<think>no</think>5","reward":0.1,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"stop"}"#;
        let rep = analyze_str(input).unwrap();
        assert_eq!(rep.total_groups, 2);
        assert_eq!(rep.active_groups, 1);
        assert_eq!(rep.dead_const_groups + rep.dead_zero_groups, 1);
        assert!((rep.effective_batch_pct - 50.0).abs() < 0.01);
        assert!((rep.format_reward_mean.unwrap() - 1.0).abs() < 0.01);
        assert!((rep.acc_reward_mean.unwrap() - 0.25).abs() < 0.01);
        assert!(rep
            .diagnostics
            .iter()
            .any(|d| d.kind == "format_accuracy_decoupling"));
    }
}
