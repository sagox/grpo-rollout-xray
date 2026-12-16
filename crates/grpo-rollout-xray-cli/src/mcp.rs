use std::io::{self, BufRead, Write};

use grpo_rollout_xray_core::json::{escape_json_str, parse_json, JsonValue};
use grpo_rollout_xray_core::{analyze_str, diff_rollouts, render_chart_svg};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Framing {
    Newline,
    ContentLength,
}

pub fn run_mcp_stdio() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = io::BufReader::new(stdin.lock());
    let mut writer = io::BufWriter::new(stdout.lock());

    while let Some((msg, framing)) = read_message(&mut reader)? {
        if msg.trim().is_empty() {
            continue;
        }
        if let Some(resp) = handle_rpc_message(&msg) {
            write_message(&mut writer, &resp, framing)?;
        }
    }
    Ok(())
}

fn read_message<R: BufRead>(reader: &mut R) -> Result<Option<(String, Framing)>, String> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = strip_header_prefix(trimmed, "Content-Length:") {
            let len: usize = rest
                .trim()
                .parse()
                .map_err(|_| "invalid Content-Length header".to_string())?;
            loop {
                let mut h = String::new();
                let hn = reader.read_line(&mut h).map_err(|e| e.to_string())?;
                if hn == 0 || h.trim().is_empty() {
                    break;
                }
            }
            let mut buf = vec![0u8; len];
            reader.read_exact(&mut buf).map_err(|e| e.to_string())?;
            let body = String::from_utf8(buf).map_err(|e| e.to_string())?;
            return Ok(Some((body, Framing::ContentLength)));
        }
        return Ok(Some((trimmed.to_string(), Framing::Newline)));
    }
}

fn strip_header_prefix<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    if line.len() >= prefix.len() && line[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&line[prefix.len()..])
    } else {
        None
    }
}

fn write_message<W: Write>(writer: &mut W, body: &str, framing: Framing) -> Result<(), String> {
    match framing {
        Framing::ContentLength => {
            write!(writer, "Content-Length: {}\r\n\r\n{}", body.len(), body)
                .map_err(|e| e.to_string())?;
        }
        Framing::Newline => {
            writeln!(writer, "{body}").map_err(|e| e.to_string())?;
        }
    }
    writer.flush().map_err(|e| e.to_string())
}

pub fn handle_rpc_message(raw: &str) -> Option<String> {
    let val = match parse_json(raw) {
        Ok(v) => v,
        Err(e) => {
            return Some(rpc_error("null", -32700, &format!("Parse error: {e}")));
        }
    };

    let id_str = match val.get("id") {
        Some(JsonValue::Number(n)) => format!("{}", *n as i64),
        Some(JsonValue::String(s)) => escape_json_str(s),
        _ => "null".to_string(),
    };
    let is_notification = val.get("id").is_none() || matches!(val.get("id"), Some(JsonValue::Null));

    let method = val.get_str("method").unwrap_or("");
    if is_notification && method.starts_with("notifications/") {
        return None;
    }

    match method {
        "initialize" => Some(format!(
            concat!(
                "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{",
                "\"protocolVersion\":\"2024-11-05\",",
                "\"capabilities\":{{\"tools\":{{}}}},",
                "\"serverInfo\":{{\"name\":\"grpo-rollout-xray\",\"version\":\"{}\"}}",
                "}}}}"
            ),
            id_str,
            env!("CARGO_PKG_VERSION")
        )),
        "ping" => Some(format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{}}}}",
            id_str
        )),
        "tools/list" => Some(format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"tools\":[{}]}}}}",
            id_str,
            tools_schema()
        )),
        "tools/call" => {
            let params = val.get("params");
            let tool_name = params.and_then(|p| p.get_str("name")).unwrap_or("");
            let args = params.and_then(|p| p.get("arguments"));
            Some(call_tool(&id_str, tool_name, args))
        }
        _ => {
            if is_notification {
                None
            } else {
                Some(rpc_error(&id_str, -32601, "Method not found"))
            }
        }
    }
}

fn tools_schema() -> &'static str {
    concat!(
        r#"{"name":"analyze_rollouts","description":"Offline deterministic forensics on GRPO/RLVR rollout JSONL/JSON dumps (verl, TRL, OpenRLHF). Computes effective batch utilization (std(reward)>0), dead-zero/dead-one splits, length-reward Pearson r, format-vs-accuracy decoupling, truncation collapse, and repetition loops.","inputSchema":{"type":"object","properties":{"rollouts":{"type":"string","description":"Raw JSONL or JSON rollout dump"}},"required":["rollouts"]}},"#,
        r#"{"name":"diff_rollouts","description":"Compare baseline and candidate GRPO rollout snapshots to detect drops in active gradient-bearing groups or spikes in truncation and degeneration.","inputSchema":{"type":"object","properties":{"before":{"type":"string","description":"Baseline rollout JSONL/JSON"},"after":{"type":"string","description":"Candidate rollout JSONL/JSON"},"max_regression_pp":{"type":"number","description":"Regression threshold in percentage points (default 10)"}},"required":["before","after"]}},"#,
        r#"{"name":"check_rollouts","description":"Evaluate GRPO rollout health against min-active-groups, max-truncation-pct, and max-degen-pct gates.","inputSchema":{"type":"object","properties":{"rollouts":{"type":"string","description":"Raw JSONL or JSON rollout dump"},"min_active_groups":{"type":"number","description":"Minimum active std>0 group percentage"},"max_truncation_pct":{"type":"number","description":"Maximum truncation percentage"},"max_degen_pct":{"type":"number","description":"Maximum collapsed group percentage"}},"required":["rollouts"]}},"#,
        r#"{"name":"render_rollout_chart","description":"Render a self-contained dark-theme SVG diagnostics chart for a GRPO rollout batch.","inputSchema":{"type":"object","properties":{"rollouts":{"type":"string","description":"Raw JSONL or JSON rollout dump"},"width":{"type":"integer","description":"SVG width in pixels (default 1100)"}},"required":["rollouts"]}}"#
    )
}

fn call_tool(id_str: &str, name: &str, args: Option<&JsonValue>) -> String {
    match name {
        "analyze_rollouts" => {
            let rollouts = args.and_then(|a| a.get_str("rollouts")).unwrap_or("");
            match analyze_str(rollouts) {
                Ok(rep) => tool_ok(id_str, &rep.to_json()),
                Err(e) => tool_err(id_str, &e),
            }
        }
        "diff_rollouts" => {
            let before = args.and_then(|a| a.get_str("before")).unwrap_or("");
            let after = args.and_then(|a| a.get_str("after")).unwrap_or("");
            let max_pp = args
                .and_then(|a| a.get_f64("max_regression_pp"))
                .unwrap_or(10.0);
            match diff_rollouts(before, after, max_pp) {
                Ok(diff) => tool_ok(id_str, &diff.to_json()),
                Err(e) => tool_err(id_str, &e),
            }
        }
        "check_rollouts" => {
            let rollouts = args.and_then(|a| a.get_str("rollouts")).unwrap_or("");
            let min_active = args.and_then(|a| a.get_f64("min_active_groups"));
            let max_trunc = args.and_then(|a| a.get_f64("max_truncation_pct"));
            let max_degen = args.and_then(|a| a.get_f64("max_degen_pct"));
            match analyze_str(rollouts) {
                Ok(rep) => {
                    let mut failures = Vec::new();
                    if let Some(m) = min_active {
                        if rep.effective_batch_pct < m {
                            failures.push(format!(
                                "effective_batch_pct {:.1}% < min {:.1}%",
                                rep.effective_batch_pct, m
                            ));
                        }
                    }
                    if let Some(mt) = max_trunc {
                        if rep.truncation_pct > mt {
                            failures.push(format!(
                                "truncation_pct {:.1}% > max {:.1}%",
                                rep.truncation_pct, mt
                            ));
                        }
                    }
                    if let Some(md) = max_degen {
                        if rep.degen_groups_pct > md {
                            failures.push(format!(
                                "degen_groups_pct {:.1}% > max {:.1}%",
                                rep.degen_groups_pct, md
                            ));
                        }
                    }
                    let pass = failures.is_empty();
                    let fail_json: Vec<String> =
                        failures.iter().map(|f| escape_json_str(f)).collect();
                    let body = format!(
                        "{{\"pass\":{},\"failures\":[{}],\"report\":{}}}",
                        pass,
                        fail_json.join(","),
                        rep.to_json()
                    );
                    tool_ok(id_str, &body)
                }
                Err(e) => tool_err(id_str, &e),
            }
        }
        "render_rollout_chart" => {
            let rollouts = args.and_then(|a| a.get_str("rollouts")).unwrap_or("");
            let width = args.and_then(|a| a.get_u64("width")).unwrap_or(1100) as u32;
            match analyze_str(rollouts) {
                Ok(rep) => tool_ok(id_str, &render_chart_svg(&rep, width)),
                Err(e) => tool_err(id_str, &e),
            }
        }
        _ => rpc_error(id_str, -32602, &format!("Unknown tool: {name}")),
    }
}

fn tool_ok(id_str: &str, text: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"content\":[{{\"type\":\"text\",\"text\":{}}}],\"isError\":false}}}}",
        id_str,
        escape_json_str(text)
    )
}

fn tool_err(id_str: &str, err: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"content\":[{{\"type\":\"text\",\"text\":{}}}],\"isError\":true}}}}",
        id_str,
        escape_json_str(err)
    )
}

fn rpc_error(id_str: &str, code: i32, msg: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"error\":{{\"code\":{},\"message\":{}}}}}",
        id_str,
        code,
        escape_json_str(msg)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_list_and_call_work() {
        let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
        let resp = handle_rpc_message(init).unwrap();
        assert!(resp.contains("\"grpo-rollout-xray\""));

        let list = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
        let list_resp = handle_rpc_message(list).unwrap();
        assert!(list_resp.contains("analyze_rollouts"));
        assert!(list_resp.contains("diff_rollouts"));
        assert!(list_resp.contains("check_rollouts"));
        assert!(list_resp.contains("render_rollout_chart"));

        let call = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"analyze_rollouts","arguments":{"rollouts":"{\"uid\":\"p1\",\"output\":\"ok\",\"reward\":1.0}\n{\"uid\":\"p1\",\"output\":\"no\",\"reward\":0.0}"}}}"#;
        let call_resp = handle_rpc_message(call).unwrap();
        assert!(call_resp.contains("\"isError\":false"));
        assert!(call_resp.contains("effective_batch_pct"));
    }

    #[test]
    fn mcp_framing_supports_newline_and_content_length() {
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
        let framed = format!("Content-Length: {}\r\n\r\n{}\n{}", body.len(), body, body);
        let mut cursor = io::Cursor::new(framed.as_bytes());
        let (msg1, f1) = read_message(&mut cursor).unwrap().unwrap();
        assert_eq!(f1, Framing::ContentLength);
        assert_eq!(msg1, body);
        let (msg2, f2) = read_message(&mut cursor).unwrap().unwrap();
        assert_eq!(f2, Framing::Newline);
        assert_eq!(msg2, body);

        let mut out = Vec::new();
        write_message(&mut out, body, Framing::ContentLength).unwrap();
        let written = String::from_utf8(out).unwrap();
        assert!(written.starts_with("Content-Length:"));
    }
}
