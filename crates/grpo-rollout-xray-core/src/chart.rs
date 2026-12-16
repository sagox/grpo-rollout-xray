use crate::model::{AnalysisReport, GroupStatus};

fn esc_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn render_chart_svg(report: &AnalysisReport, width: u32) -> String {
    let w = width.clamp(760, 1400) as f64;
    let h = 420.0;
    let mut svg = String::with_capacity(8192);

    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w:.0} {h:.0}\" width=\"{w:.0}\" height=\"{h:.0}\" role=\"img\" aria-label=\"GRPO Rollout X-Ray Diagnostics\">"
    ));
    svg.push_str("<rect width=\"100%\" height=\"100%\" rx=\"12\" fill=\"#0d1117\"/>");
    svg.push_str("<rect x=\"1\" y=\"1\" width=\"99.8%\" height=\"99.5%\" rx=\"12\" fill=\"none\" stroke=\"#30363d\" stroke-width=\"1\"/>");

    // Header
    svg.push_str("<text x=\"24\" y=\"34\" fill=\"#e6edf3\" font-family=\"ui-monospace,SFMono-Regular,Menlo,monospace\" font-size=\"16\" font-weight=\"700\">grpo-rollout-xray · Group Advantage &amp; Length-Reward Forensics</text>");
    svg.push_str(&format!(
        "<text x=\"24\" y=\"54\" fill=\"#8b949e\" font-family=\"ui-monospace,SFMono-Regular,Menlo,monospace\" font-size=\"12\">{} rollouts · {} groups · active std&gt;0: {:.1}% · mean reward: {:.3} · len-reward r: {:+.2} · truncated: {:.1}%</text>",
        report.total_rollouts,
        report.total_groups,
        report.effective_batch_pct,
        report.mean_reward,
        report.length_reward_pearson_r,
        report.truncation_pct
    ));

    // Section 1: Stacked Group Advantage Utilization bar
    let bar_x = 24.0;
    let bar_y = 74.0;
    let bar_w = w - 48.0;
    let bar_h = 26.0;
    svg.push_str(&format!(
        "<rect x=\"{bar_x}\" y=\"{bar_y}\" width=\"{bar_w:.1}\" height=\"{bar_h}\" rx=\"6\" fill=\"#161b22\" stroke=\"#30363d\"/>"
    ));

    let total_g = report.total_groups.max(1) as f64;
    let segments = [
        (report.active_groups, "#2ea043", "Active (std>0)"),
        (report.dead_zero_groups, "#f85149", "Dead-Zero"),
        (report.dead_one_groups, "#d29922", "Dead-One"),
        (
            report.dead_const_groups + report.singleton_groups,
            "#8957e5",
            "Const/Single",
        ),
    ];

    let mut cur_x = bar_x;
    for (count, color, _) in segments {
        if count == 0 {
            continue;
        }
        let seg_w = (count as f64 / total_g) * bar_w;
        svg.push_str(&format!(
            "<rect x=\"{cur_x:.1}\" y=\"{bar_y}\" width=\"{seg_w:.1}\" height=\"{bar_h}\" fill=\"{color}\"/>"
        ));
        cur_x += seg_w;
    }

    // Legend under bar
    let mut leg_x = 24.0;
    for (count, color, label) in segments {
        svg.push_str(&format!(
            "<rect x=\"{leg_x:.1}\" y=\"110\" width=\"10\" height=\"10\" rx=\"2\" fill=\"{color}\"/>"
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"119\" fill=\"#c9d1d9\" font-family=\"ui-monospace,SFMono-Regular,Menlo,monospace\" font-size=\"11\">{}: {}</text>",
            leg_x + 15.0,
            esc_xml(label),
            count
        ));
        leg_x += 155.0;
    }

    // Left panel: Length vs Reward Scatter Plot
    let sx = 24.0;
    let sy = 144.0;
    let sw = (w - 64.0) * 0.54;
    let sh = 248.0;
    svg.push_str(&format!(
        "<rect x=\"{sx:.1}\" y=\"{sy:.1}\" width=\"{sw:.1}\" height=\"{sh:.1}\" rx=\"8\" fill=\"#161b22\" stroke=\"#30363d\"/>"
    ));
    svg.push_str(&format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#e6edf3\" font-family=\"ui-monospace,SFMono-Regular,Menlo,monospace\" font-size=\"12\" font-weight=\"600\">Completion Tokens vs Reward (r = {:+.2})</text>",
        sx + 14.0,
        sy + 20.0,
        report.length_reward_pearson_r
    ));

    let px0 = sx + 42.0;
    let py0 = sy + 36.0;
    let pw = sw - 60.0;
    let ph = sh - 66.0;
    svg.push_str(&format!(
        "<line x1=\"{px0:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#30363d\" stroke-width=\"1\"/>",
        py0 + ph,
        px0 + pw,
        py0 + ph
    ));
    svg.push_str(&format!(
        "<line x1=\"{px0:.1}\" y1=\"{py0:.1}\" x2=\"{px0:.1}\" y2=\"{:.1}\" stroke=\"#30363d\" stroke-width=\"1\"/>",
        py0 + ph
    ));

    let max_tok = report
        .points
        .iter()
        .map(|p| p.tokens)
        .max()
        .unwrap_or(100)
        .max(10) as f64;
    let min_rew = report
        .points
        .iter()
        .map(|p| p.reward)
        .fold(0.0_f64, f64::min);
    let max_rew = report
        .points
        .iter()
        .map(|p| p.reward)
        .fold(1.0_f64, f64::max);
    let rew_span = (max_rew - min_rew).max(0.1);

    for p in &report.points {
        let nx = (p.tokens as f64 / max_tok).clamp(0.0, 1.0);
        let ny = ((p.reward - min_rew) / rew_span).clamp(0.0, 1.0);
        let cx = px0 + nx * pw;
        let cy = py0 + ph - ny * ph;
        let fill = if p.truncated {
            "#f85149"
        } else if p.group_active {
            "#58a6ff"
        } else {
            "#d29922"
        };
        svg.push_str(&format!(
            "<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"4\" fill=\"{fill}\" fill-opacity=\"0.82\"/>"
        ));
    }

    svg.push_str(&format!(
        "<text x=\"{px0:.1}\" y=\"{:.1}\" fill=\"#8b949e\" font-family=\"ui-monospace,SFMono-Regular,Menlo,monospace\" font-size=\"10\">0 tok</text>",
        py0 + ph + 16.0
    ));
    svg.push_str(&format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#8b949e\" font-family=\"ui-monospace,SFMono-Regular,Menlo,monospace\" font-size=\"10\" text-anchor=\"end\">{max_tok:.0} tok</text>",
        px0 + pw,
        py0 + ph + 16.0
    ));
    svg.push_str(&format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#8b949e\" font-family=\"ui-monospace,SFMono-Regular,Menlo,monospace\" font-size=\"10\" text-anchor=\"end\">{max_rew:.1}</text>",
        px0 - 6.0,
        py0 + 8.0
    ));
    svg.push_str(&format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#8b949e\" font-family=\"ui-monospace,SFMono-Regular,Menlo,monospace\" font-size=\"10\" text-anchor=\"end\">{min_rew:.1}</text>",
        px0 - 6.0,
        py0 + ph
    ));

    // Right panel: Top Groups Health Strip
    let gx = sx + sw + 16.0;
    let gw = w - gx - 24.0;
    svg.push_str(&format!(
        "<rect x=\"{gx:.1}\" y=\"{sy:.1}\" width=\"{gw:.1}\" height=\"{sh:.1}\" rx=\"8\" fill=\"#161b22\" stroke=\"#30363d\"/>"
    ));
    svg.push_str(&format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#e6edf3\" font-family=\"ui-monospace,SFMono-Regular,Menlo,monospace\" font-size=\"12\" font-weight=\"600\">Priority Groups (Dead / Skewed First)</text>",
        gx + 14.0,
        sy + 20.0
    ));

    for (i, g) in report.groups.iter().take(7).enumerate() {
        let ry = sy + 36.0 + (i as f64) * 28.0;
        let badge_col = match g.status {
            GroupStatus::Active => "#2ea043",
            GroupStatus::DeadZero => "#f85149",
            GroupStatus::DeadOne => "#d29922",
            GroupStatus::DeadConstant | GroupStatus::Singleton => "#8957e5",
        };
        let label = if g.group_id.len() > 16 {
            format!("{}…", &g.group_id[..15])
        } else {
            g.group_id.clone()
        };
        svg.push_str(&format!(
            "<rect x=\"{:.1}\" y=\"{ry:.1}\" width=\"8\" height=\"18\" rx=\"2\" fill=\"{badge_col}\"/>",
            gx + 14.0
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#e6edf3\" font-family=\"ui-monospace,SFMono-Regular,Menlo,monospace\" font-size=\"11\">{} (n={})</text>",
            gx + 28.0,
            ry + 13.0,
            esc_xml(&label),
            g.rollout_count
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#8b949e\" font-family=\"ui-monospace,SFMono-Regular,Menlo,monospace\" font-size=\"11\" text-anchor=\"end\">μ={:.2} σ={:.2} {}</text>",
            gx + gw - 14.0,
            ry + 13.0,
            g.mean_reward,
            g.std_reward,
            g.status.as_str()
        ));
    }

    svg.push_str("</svg>");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyzer::analyze_str;

    #[test]
    fn renders_valid_svg_chart() {
        let input = r#"{"uid":"p1","output":"ok","reward":1.0}
{"uid":"p1","output":"no","reward":0.0}"#;
        let rep = analyze_str(input).unwrap();
        let svg = render_chart_svg(&rep, 1100);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("grpo-rollout-xray"));
        assert!(svg.ends_with("</svg>"));
    }
}
