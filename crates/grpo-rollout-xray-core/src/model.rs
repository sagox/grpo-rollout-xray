use crate::json::escape_json_str;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RolloutFormat {
    VerlJsonl,
    TrlGrouped,
    OpenRlhfJsonl,
    GenericJsonl,
}

impl RolloutFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            RolloutFormat::VerlJsonl => "verl-jsonl",
            RolloutFormat::TrlGrouped => "trl-grouped",
            RolloutFormat::OpenRlhfJsonl => "openrlhf-jsonl",
            RolloutFormat::GenericJsonl => "generic-jsonl",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RolloutSample {
    pub group_id: String,
    pub prompt_preview: String,
    pub completion: String,
    pub reward: f64,
    pub acc_reward: Option<f64>,
    pub format_reward: Option<f64>,
    pub tokens: usize,
    pub tokens_estimated: bool,
    pub think_tokens: usize,
    pub truncated: bool,
    pub stop_reason: Option<String>,
    pub step: Option<u64>,
    pub has_repetition_loop: bool,
}

#[derive(Debug, Clone)]
pub struct ParsedBatch {
    pub format: RolloutFormat,
    pub samples: Vec<RolloutSample>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupStatus {
    Active,
    DeadZero,
    DeadOne,
    DeadConstant,
    Singleton,
}

impl GroupStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            GroupStatus::Active => "active",
            GroupStatus::DeadZero => "dead_zero",
            GroupStatus::DeadOne => "dead_one",
            GroupStatus::DeadConstant => "dead_constant",
            GroupStatus::Singleton => "singleton",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GroupSummary {
    pub group_id: String,
    pub prompt_preview: String,
    pub rollout_count: usize,
    pub mean_reward: f64,
    pub std_reward: f64,
    pub min_reward: f64,
    pub max_reward: f64,
    pub mean_tokens: f64,
    pub truncated_count: usize,
    pub unique_ratio: f64,
    pub degen_count: usize,
    pub status: GroupStatus,
    pub length_reward_corr: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    High,
    Medium,
    Info,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::High => "high",
            Severity::Medium => "medium",
            Severity::Info => "info",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    pub kind: String,
    pub group_id: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct RolloutPoint {
    pub group_id: String,
    pub tokens: usize,
    pub reward: f64,
    pub truncated: bool,
    pub group_active: bool,
}

#[derive(Debug, Clone)]
pub struct AnalysisReport {
    pub format: RolloutFormat,
    pub total_rollouts: usize,
    pub total_groups: usize,
    pub avg_group_size: f64,
    pub active_groups: usize,
    pub dead_zero_groups: usize,
    pub dead_one_groups: usize,
    pub dead_const_groups: usize,
    pub singleton_groups: usize,
    pub effective_batch_pct: f64,
    pub mean_reward: f64,
    pub reward_std: f64,
    pub acc_reward_mean: Option<f64>,
    pub format_reward_mean: Option<f64>,
    pub format_acc_gap: Option<f64>,
    pub mean_tokens: f64,
    pub p95_tokens: usize,
    pub think_share_pct: f64,
    pub truncated_count: usize,
    pub truncation_pct: f64,
    pub length_reward_pearson_r: f64,
    pub degen_rollouts: usize,
    pub degen_pct: f64,
    pub collapsed_groups: usize,
    pub degen_groups_pct: f64,
    pub diagnostics: Vec<Diagnostic>,
    pub groups: Vec<GroupSummary>,
    pub points: Vec<RolloutPoint>,
}

impl AnalysisReport {
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push('{');
        out.push_str(&format!(
            "\"format\":{},",
            escape_json_str(self.format.as_str())
        ));
        out.push_str(&format!("\"total_rollouts\":{},", self.total_rollouts));
        out.push_str(&format!("\"total_groups\":{},", self.total_groups));
        out.push_str(&format!("\"avg_group_size\":{:.2},", self.avg_group_size));
        out.push_str(&format!("\"active_groups\":{},", self.active_groups));
        out.push_str(&format!("\"dead_zero_groups\":{},", self.dead_zero_groups));
        out.push_str(&format!("\"dead_one_groups\":{},", self.dead_one_groups));
        out.push_str(&format!(
            "\"dead_const_groups\":{},",
            self.dead_const_groups
        ));
        out.push_str(&format!("\"singleton_groups\":{},", self.singleton_groups));
        out.push_str(&format!(
            "\"effective_batch_pct\":{:.2},",
            self.effective_batch_pct
        ));
        out.push_str(&format!("\"mean_reward\":{:.4},", self.mean_reward));
        out.push_str(&format!("\"reward_std\":{:.4},", self.reward_std));
        match self.acc_reward_mean {
            Some(v) => out.push_str(&format!("\"acc_reward_mean\":{v:.4},")),
            None => out.push_str("\"acc_reward_mean\":null,"),
        }
        match self.format_reward_mean {
            Some(v) => out.push_str(&format!("\"format_reward_mean\":{v:.4},")),
            None => out.push_str("\"format_reward_mean\":null,"),
        }
        match self.format_acc_gap {
            Some(v) => out.push_str(&format!("\"format_acc_gap\":{v:.4},")),
            None => out.push_str("\"format_acc_gap\":null,"),
        }
        out.push_str(&format!("\"mean_tokens\":{:.1},", self.mean_tokens));
        out.push_str(&format!("\"p95_tokens\":{},", self.p95_tokens));
        out.push_str(&format!("\"think_share_pct\":{:.2},", self.think_share_pct));
        out.push_str(&format!("\"truncated_count\":{},", self.truncated_count));
        out.push_str(&format!("\"truncation_pct\":{:.2},", self.truncation_pct));
        out.push_str(&format!(
            "\"length_reward_pearson_r\":{:.4},",
            self.length_reward_pearson_r
        ));
        out.push_str(&format!("\"degen_rollouts\":{},", self.degen_rollouts));
        out.push_str(&format!("\"degen_pct\":{:.2},", self.degen_pct));
        out.push_str(&format!("\"collapsed_groups\":{},", self.collapsed_groups));
        out.push_str(&format!(
            "\"degen_groups_pct\":{:.2},",
            self.degen_groups_pct
        ));

        out.push_str("\"diagnostics\":[");
        for (i, d) in self.diagnostics.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let gid = match &d.group_id {
                Some(g) => escape_json_str(g),
                None => "null".to_string(),
            };
            out.push_str(&format!(
                "{{\"severity\":{},\"kind\":{},\"group_id\":{},\"detail\":{}}}",
                escape_json_str(d.severity.as_str()),
                escape_json_str(&d.kind),
                gid,
                escape_json_str(&d.detail)
            ));
        }
        out.push_str("],\"groups\":[");

        for (i, g) in self.groups.iter().take(200).enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"group_id\":{},\"prompt_preview\":{},\"rollout_count\":{},\"mean_reward\":{:.4},\"std_reward\":{:.4},\"min_reward\":{:.4},\"max_reward\":{:.4},\"mean_tokens\":{:.1},\"truncated_count\":{},\"unique_ratio\":{:.3},\"degen_count\":{},\"status\":{},\"length_reward_corr\":{:.4}}}",
                escape_json_str(&g.group_id),
                escape_json_str(&g.prompt_preview),
                g.rollout_count,
                g.mean_reward,
                g.std_reward,
                g.min_reward,
                g.max_reward,
                g.mean_tokens,
                g.truncated_count,
                g.unique_ratio,
                g.degen_count,
                escape_json_str(g.status.as_str()),
                g.length_reward_corr
            ));
        }
        out.push(']');
        out.push('}');
        out
    }
}

#[derive(Debug, Clone)]
pub struct DiffReport {
    pub before_rollouts: usize,
    pub after_rollouts: usize,
    pub before_groups: usize,
    pub after_groups: usize,
    pub before_effective_batch_pct: f64,
    pub after_effective_batch_pct: f64,
    pub effective_batch_delta_pct: f64,
    pub before_mean_reward: f64,
    pub after_mean_reward: f64,
    pub mean_reward_delta: f64,
    pub before_truncation_pct: f64,
    pub after_truncation_pct: f64,
    pub truncation_delta_pct: f64,
    pub before_degen_groups_pct: f64,
    pub after_degen_groups_pct: f64,
    pub degen_groups_delta_pct: f64,
    pub before_length_corr: f64,
    pub after_length_corr: f64,
    pub regression_detected: bool,
    pub regression_reasons: Vec<String>,
}

impl DiffReport {
    pub fn to_json(&self) -> String {
        let reasons: Vec<String> = self
            .regression_reasons
            .iter()
            .map(|r| escape_json_str(r))
            .collect();
        format!(
            concat!(
                "{{",
                "\"before_rollouts\":{},\"after_rollouts\":{},",
                "\"before_groups\":{},\"after_groups\":{},",
                "\"before_effective_batch_pct\":{:.2},\"after_effective_batch_pct\":{:.2},\"effective_batch_delta_pct\":{:.2},",
                "\"before_mean_reward\":{:.4},\"after_mean_reward\":{:.4},\"mean_reward_delta\":{:.4},",
                "\"before_truncation_pct\":{:.2},\"after_truncation_pct\":{:.2},\"truncation_delta_pct\":{:.2},",
                "\"before_degen_groups_pct\":{:.2},\"after_degen_groups_pct\":{:.2},\"degen_groups_delta_pct\":{:.2},",
                "\"before_length_corr\":{:.4},\"after_length_corr\":{:.4},",
                "\"regression_detected\":{},\"regression_reasons\":[{}]",
                "}}"
            ),
            self.before_rollouts,
            self.after_rollouts,
            self.before_groups,
            self.after_groups,
            self.before_effective_batch_pct,
            self.after_effective_batch_pct,
            self.effective_batch_delta_pct,
            self.before_mean_reward,
            self.after_mean_reward,
            self.mean_reward_delta,
            self.before_truncation_pct,
            self.after_truncation_pct,
            self.truncation_delta_pct,
            self.before_degen_groups_pct,
            self.after_degen_groups_pct,
            self.degen_groups_delta_pct,
            self.before_length_corr,
            self.after_length_corr,
            self.regression_detected,
            reasons.join(",")
        )
    }
}
