use std::collections::{BTreeMap, HashMap};

use crate::json::{parse_json, JsonValue};
use crate::model::{ParsedBatch, RolloutFormat, RolloutSample};

pub fn estimate_tokens(text: &str) -> usize {
    let chars = text.trim().chars().count();
    if chars == 0 {
        0
    } else {
        chars.div_ceil(4)
    }
}

pub fn detect_repetition_loop(text: &str) -> bool {
    if text.len() >= 90 {
        let words: Vec<&str> = text
            .split_whitespace()
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
            .filter(|w| !w.is_empty())
            .collect();
        if words.len() >= 20 {
            let mut counts: HashMap<(&str, &str, &str, &str, &str), usize> =
                HashMap::with_capacity(words.len());
            for win in words.windows(5) {
                let key = (win[0], win[1], win[2], win[3], win[4]);
                let c = counts.entry(key).or_insert(0);
                *c += 1;
                if *c >= 3 {
                    return true;
                }
            }
        }
    }
    if text.as_bytes().contains(&b'\n') {
        let mut line_counts: HashMap<&str, usize> = HashMap::new();
        for line in text.lines() {
            let t = line.trim();
            if t.len() >= 18 {
                let c = line_counts.entry(t).or_insert(0);
                *c += 1;
                if *c >= 3 {
                    return true;
                }
            }
        }
    }
    false
}

fn estimate_think_tokens(completion: &str, total_tokens: usize) -> usize {
    let lower = completion.to_ascii_lowercase();
    if let Some(start) = lower.find("<think>") {
        let content_start = start + "<think>".len();
        let body = if let Some(end_rel) = lower[content_start..].find("</think>") {
            &completion[content_start..content_start + end_rel]
        } else {
            &completion[content_start..]
        };
        let est = estimate_tokens(body);
        if total_tokens > 0 {
            est.min(total_tokens)
        } else {
            est
        }
    } else {
        0
    }
}

fn fnv1a_hex(s: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("p_{hash:08x}")
}

fn preview_text(s: &str) -> String {
    let clean: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = clean.chars();
    let head: String = chars.by_ref().take(88).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn first_str<'a>(obj: &'a JsonValue, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = obj.get_str(k) {
            return Some(s);
        }
    }
    None
}

fn first_f64(obj: &JsonValue, keys: &[&str]) -> Option<f64> {
    for k in keys {
        if let Some(v) = obj.get_f64(k) {
            return Some(v);
        }
        if let Some(b) = obj.get_bool(k) {
            return Some(if b { 1.0 } else { 0.0 });
        }
    }
    None
}

fn first_sub_reward(obj: &JsonValue, keys: &[&str]) -> Option<f64> {
    if let Some(v) = first_f64(obj, keys) {
        return Some(v);
    }
    for container in ["reward_extra_info", "rewards", "metrics", "score_breakdown"] {
        if let Some(sub) = obj.get(container) {
            if let Some(v) = first_f64(sub, keys) {
                return Some(v);
            }
        }
    }
    None
}

fn is_truncated_reason(reason: Option<&str>, explicit_bool: Option<bool>) -> bool {
    if explicit_bool == Some(true) {
        return true;
    }
    match reason {
        Some(r) => {
            let lr = r.trim().to_ascii_lowercase();
            matches!(
                lr.as_str(),
                "length" | "max_tokens" | "max_length" | "truncated" | "abort_length"
            )
        }
        None => false,
    }
}

fn parse_flat_object(obj: &JsonValue, idx: usize) -> Result<RolloutSample, String> {
    let prompt_text = first_str(obj, &["prompt", "input", "question", "problem"]).unwrap_or("");
    let group_id = if let Some(id) = first_str(
        obj,
        &[
            "uid",
            "prompt_id",
            "group_id",
            "problem_id",
            "question_id",
            "id",
        ],
    ) {
        id.to_string()
    } else if let Some(n) = obj
        .get_u64("uid")
        .or_else(|| obj.get_u64("prompt_id"))
        .or_else(|| obj.get_u64("group_id"))
        .or_else(|| obj.get_u64("id"))
    {
        format!("g_{n}")
    } else if !prompt_text.is_empty() {
        fnv1a_hex(prompt_text)
    } else {
        format!("row_{idx}")
    };

    let completion = first_str(
        obj,
        &[
            "response",
            "completion",
            "output",
            "generated_text",
            "text",
            "answer",
            "solution",
        ],
    )
    .unwrap_or("")
    .to_string();

    let acc_reward = first_sub_reward(
        obj,
        &[
            "acc_reward",
            "accuracy_reward",
            "outcome_reward",
            "correctness",
            "acc",
            "accuracy",
            "correct",
        ],
    );
    let format_reward = first_sub_reward(
        obj,
        &["format_reward", "fmt_reward", "format", "tag_reward"],
    );

    let reward = first_f64(
        obj,
        &["reward", "score", "total_reward", "rm_score", "r", "value"],
    )
    .or_else(|| {
        if let (Some(a), Some(f)) = (acc_reward, format_reward) {
            Some(a + f)
        } else {
            acc_reward.or(format_reward)
        }
    })
    .ok_or_else(|| format!("rollout row {} missing numeric reward/score field", idx + 1))?;

    let explicit_tokens = obj
        .get_u64("response_tokens")
        .or_else(|| obj.get_u64("completion_tokens"))
        .or_else(|| obj.get_u64("output_tokens"))
        .or_else(|| obj.get_u64("tokens"))
        .or_else(|| obj.get_u64("num_tokens"))
        .or_else(|| obj.get_u64("length"))
        .map(|v| v as usize);

    let (tokens, tokens_estimated) = match explicit_tokens {
        Some(t) if t > 0 => (t, false),
        _ => (estimate_tokens(&completion), true),
    };

    let stop_reason =
        first_str(obj, &["finish_reason", "stop_reason", "end_reason"]).map(|s| s.to_string());
    let explicit_trunc = obj
        .get_bool("truncated")
        .or_else(|| obj.get_bool("clipped"));
    let truncated = is_truncated_reason(stop_reason.as_deref(), explicit_trunc);
    let step = obj.get_u64("step").or_else(|| obj.get_u64("global_step"));
    let think_tokens = estimate_think_tokens(&completion, tokens);
    let has_repetition_loop = detect_repetition_loop(&completion);

    Ok(RolloutSample {
        group_id,
        prompt_preview: preview_text(prompt_text),
        completion,
        reward,
        acc_reward,
        format_reward,
        tokens,
        tokens_estimated,
        think_tokens,
        truncated,
        stop_reason,
        step,
        has_repetition_loop,
    })
}

fn parse_grouped_object(obj: &JsonValue, idx: usize) -> Result<Option<Vec<RolloutSample>>, String> {
    let array_key = ["completions", "responses", "rollouts", "outputs"]
        .into_iter()
        .find(|k| obj.get(k).and_then(|v| v.as_array()).is_some());
    let Some(key) = array_key else {
        return Ok(None);
    };

    let items = obj.get(key).and_then(|v| v.as_array()).unwrap_or(&[]);
    if items.is_empty() {
        return Err(format!(
            "grouped rollout row {} has empty '{key}' array",
            idx + 1
        ));
    }

    let prompt_text = first_str(obj, &["prompt", "input", "question", "problem"]).unwrap_or("");
    let group_id =
        if let Some(id) = first_str(obj, &["uid", "prompt_id", "group_id", "problem_id", "id"]) {
            id.to_string()
        } else if !prompt_text.is_empty() {
            fnv1a_hex(prompt_text)
        } else {
            format!("group_{idx}")
        };
    let step = obj.get_u64("step").or_else(|| obj.get_u64("global_step"));
    let rewards_arr = obj.get("rewards").and_then(|v| v.as_array());
    let reasons_arr = obj
        .get("finish_reasons")
        .or_else(|| obj.get("stop_reasons"))
        .and_then(|v| v.as_array());
    let tokens_arr = obj.get("tokens").and_then(|v| v.as_array());

    let mut out = Vec::with_capacity(items.len());
    for (j, item) in items.iter().enumerate() {
        if item.as_object().is_some() {
            let mut merged_map: BTreeMap<String, JsonValue> =
                item.as_object().cloned().unwrap_or_default();
            merged_map
                .entry("group_id".to_string())
                .or_insert_with(|| JsonValue::String(group_id.clone()));
            if !prompt_text.is_empty() {
                merged_map
                    .entry("prompt".to_string())
                    .or_insert_with(|| JsonValue::String(prompt_text.to_string()));
            }
            if let Some(s) = step {
                merged_map
                    .entry("step".to_string())
                    .or_insert(JsonValue::Number(s as f64));
            }
            let sample = parse_flat_object(&JsonValue::Object(merged_map), idx * 100 + j)?;
            out.push(sample);
        } else {
            let completion = item.as_str().unwrap_or("").to_string();
            let reward = rewards_arr
                .and_then(|arr| arr.get(j))
                .and_then(|v| v.as_f64())
                .ok_or_else(|| {
                    format!(
                        "grouped rollout row {} item {} missing parallel reward",
                        idx + 1,
                        j + 1
                    )
                })?;
            let stop_reason = reasons_arr
                .and_then(|arr| arr.get(j))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let explicit_tokens = tokens_arr
                .and_then(|arr| arr.get(j))
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);
            let (tokens, tokens_estimated) = match explicit_tokens {
                Some(t) if t > 0 => (t, false),
                _ => (estimate_tokens(&completion), true),
            };
            let truncated = is_truncated_reason(stop_reason.as_deref(), None);
            let think_tokens = estimate_think_tokens(&completion, tokens);
            let has_repetition_loop = detect_repetition_loop(&completion);

            out.push(RolloutSample {
                group_id: group_id.clone(),
                prompt_preview: preview_text(prompt_text),
                completion,
                reward,
                acc_reward: None,
                format_reward: None,
                tokens,
                tokens_estimated,
                think_tokens,
                truncated,
                stop_reason,
                step,
                has_repetition_loop,
            });
        }
    }

    Ok(Some(out))
}

fn detect_format(objects: &[JsonValue], any_grouped: bool) -> RolloutFormat {
    if any_grouped {
        return RolloutFormat::TrlGrouped;
    }
    for obj in objects.iter().take(8) {
        if obj.get("uid").is_some()
            && (obj.get("reward_extra_info").is_some()
                || obj.get("input").is_some()
                || obj.get("output").is_some()
                || obj.get("gts").is_some())
        {
            return RolloutFormat::VerlJsonl;
        }
        if obj.get("rm_score").is_some() || obj.get("num_tokens").is_some() {
            return RolloutFormat::OpenRlhfJsonl;
        }
    }
    RolloutFormat::GenericJsonl
}

pub fn parse_rollouts(input: &str) -> Result<ParsedBatch, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("input is empty".to_string());
    }

    let mut objects: Vec<JsonValue> = Vec::new();
    if trimmed.starts_with('[') {
        let val = parse_json(trimmed).map_err(|e| format!("failed to parse JSON array: {e}"))?;
        let arr = val
            .as_array()
            .ok_or_else(|| "expected JSON array".to_string())?;
        for item in arr {
            if item.as_object().is_some() {
                objects.push(item.clone());
            }
        }
    } else {
        for (line_no, line) in trimmed.lines().enumerate() {
            let l = line.trim();
            if l.is_empty() {
                continue;
            }
            let val = parse_json(l)
                .map_err(|e| format!("JSONL parse error on line {}: {e}", line_no + 1))?;
            if val.as_object().is_none() {
                return Err(format!("line {} is not a JSON object", line_no + 1));
            }
            objects.push(val);
        }
    }

    if objects.is_empty() {
        return Err("no rollout objects found".to_string());
    }

    let mut samples = Vec::new();
    let mut any_grouped = false;
    for (idx, obj) in objects.iter().enumerate() {
        if let Some(grouped) = parse_grouped_object(obj, idx)? {
            any_grouped = true;
            samples.extend(grouped);
        } else {
            samples.push(parse_flat_object(obj, idx)?);
        }
    }

    if samples.is_empty() {
        return Err("parsed 0 rollout samples".to_string());
    }

    let format = detect_format(&objects, any_grouped);
    Ok(ParsedBatch { format, samples })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_verl_jsonl_and_groups_by_uid() {
        let input = r#"{"uid":"math_1","input":"2+2","output":"<think>2+2=4</think>4","reward":1.0,"reward_extra_info":{"acc":1.0,"format":1.0},"finish_reason":"stop"}
{"uid":"math_1","input":"2+2","output":"<think>maybe 5</think>5","reward":0.0,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"stop"}"#;
        let parsed = parse_rollouts(input).unwrap();
        assert_eq!(parsed.format, RolloutFormat::VerlJsonl);
        assert_eq!(parsed.samples.len(), 2);
        assert_eq!(parsed.samples[0].group_id, "math_1");
        assert_eq!(parsed.samples[1].acc_reward, Some(0.0));
        assert_eq!(parsed.samples[1].format_reward, Some(1.0));
    }

    #[test]
    fn parses_trl_grouped_format() {
        let input = r#"{"prompt_id":"g1","prompt":"Solve x+1=3","completions":["x=2","x=2","x=9","..."],"rewards":[1.0,1.0,0.0,0.0],"finish_reasons":["stop","stop","stop","length"]}"#;
        let parsed = parse_rollouts(input).unwrap();
        assert_eq!(parsed.format, RolloutFormat::TrlGrouped);
        assert_eq!(parsed.samples.len(), 4);
        assert!(!parsed.samples[0].truncated);
        assert!(parsed.samples[3].truncated);
    }

    #[test]
    fn detects_five_gram_degeneration_loop() {
        let loop_txt = "<think>wait let me check again wait let me check again wait let me check again wait let me check again</think>";
        assert!(detect_repetition_loop(loop_txt));
    }
}
