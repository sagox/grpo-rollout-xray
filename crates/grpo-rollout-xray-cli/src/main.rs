mod mcp;
mod render;

use std::fs;
use std::io::{self, IsTerminal, Read};
use std::path::Path;
use std::process;

use grpo_rollout_xray_core::json::escape_json_str;
use grpo_rollout_xray_core::{
    analyze_str, build_share_url, diff_rollouts, render_chart_svg, DEFAULT_PLAYGROUND_BASE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    Text,
    Json,
    Markdown,
}

fn print_help() {
    println!(
        "grpo-rollout-xray {} — Zero-GPU offline GRPO/RLVR rollout forensics\n\n\
         USAGE:\n  \
           grpo-rollout-xray [analyze] [FILE|-] [--format text|json|markdown] [--share-url] [--base-url URL]\n  \
           grpo-rollout-xray diff <BEFORE> <AFTER> [--format text|json|markdown] [--fail-on-regression PP] [--share-url]\n  \
           grpo-rollout-xray check [FILE|-] [--format text|json|markdown] [--min-active-groups PCT] [--max-truncation-pct PCT] [--max-degen-pct PCT] [--share-url]\n  \
           grpo-rollout-xray chart [FILE|-] [--width PX]\n  \
           grpo-rollout-xray mcp\n  \
           grpo-rollout-xray completion <bash|zsh|fish>\n\n\
         EXIT CODES:\n  \
           0  Success / checks passed\n  \
           1  Invalid arguments or parse error\n  \
           2  Gate check or regression threshold failed",
        env!("CARGO_PKG_VERSION")
    );
}

fn read_input(path: Option<&str>) -> Result<String, String> {
    match path {
        None | Some("-") => {
            if io::stdin().is_terminal() {
                return Err("no input file given and stdin is a TTY (pass a file path or pipe JSONL via stdin)".to_string());
            }
            let mut buf = String::new();
            io::stdin()
                .read_to_string(&mut buf)
                .map_err(|e| format!("failed to read stdin: {e}"))?;
            Ok(buf)
        }
        Some(p) => {
            let path_obj = Path::new(p);
            if path_obj.is_dir() {
                let mut entries: Vec<_> = fs::read_dir(path_obj)
                    .map_err(|e| format!("failed to read dir '{p}': {e}"))?
                    .filter_map(|res| res.ok())
                    .map(|e| e.path())
                    .filter(|path| {
                        path.is_file()
                            && matches!(
                                path.extension().and_then(|s| s.to_str()),
                                Some("jsonl" | "json")
                            )
                    })
                    .collect();
                entries.sort();
                if entries.is_empty() {
                    return Err(format!("directory '{p}' contains no .jsonl/.json files"));
                }
                let mut combined = String::new();
                for file in entries {
                    let content = fs::read_to_string(&file)
                        .map_err(|e| format!("failed to read '{}': {e}", file.display()))?;
                    combined.push_str(&content);
                    if !content.ends_with('\n') {
                        combined.push('\n');
                    }
                }
                Ok(combined)
            } else {
                fs::read_to_string(path_obj).map_err(|e| format!("failed to read '{p}': {e}"))
            }
        }
    }
}

fn parse_format(s: &str) -> Result<OutputFormat, String> {
    match s.to_ascii_lowercase().as_str() {
        "text" | "txt" => Ok(OutputFormat::Text),
        "json" => Ok(OutputFormat::Json),
        "md" | "markdown" => Ok(OutputFormat::Markdown),
        other => Err(format!(
            "unsupported format '{other}' (expected text|json|markdown)"
        )),
    }
}

fn inject_json_field(json_obj: &str, key: &str, val_json: &str) -> String {
    let trimmed = json_obj.trim();
    if let Some(stripped) = trimmed.strip_suffix('}') {
        format!("{stripped},\"{key}\":{val_json}}}")
    } else {
        trimmed.to_string()
    }
}

fn run_analyze(args: &[String]) -> Result<i32, String> {
    let mut file: Option<String> = None;
    let mut format = OutputFormat::Text;
    let mut share_url = false;
    let mut base_url = DEFAULT_PLAYGROUND_BASE.to_string();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" | "-f" => {
                i += 1;
                let v = args.get(i).ok_or("--format requires a value")?;
                format = parse_format(v)?;
            }
            "--share-url" => share_url = true,
            "--base-url" => {
                i += 1;
                base_url = args.get(i).ok_or("--base-url requires a value")?.clone();
            }
            "--help" | "-h" => {
                print_help();
                return Ok(0);
            }
            arg if arg.starts_with('-') && arg != "-" => {
                return Err(format!("unknown flag '{arg}'"));
            }
            arg => {
                if file.is_some() {
                    return Err(format!("unexpected positional argument '{arg}'"));
                }
                file = Some(arg.to_string());
            }
        }
        i += 1;
    }

    let raw = read_input(file.as_deref())?;
    let rep = analyze_str(&raw)?;
    let url = if share_url {
        Some(build_share_url(&base_url, &raw))
    } else {
        None
    };

    match format {
        OutputFormat::Text => print!("{}", render::render_analysis_text(&rep, url.as_deref())),
        OutputFormat::Markdown => {
            print!("{}", render::render_analysis_markdown(&rep, url.as_deref()))
        }
        OutputFormat::Json => {
            let mut j = rep.to_json();
            if let Some(u) = &url {
                j = inject_json_field(&j, "share_url", &escape_json_str(u));
            }
            println!("{j}");
        }
    }
    Ok(0)
}

fn run_diff(args: &[String]) -> Result<i32, String> {
    let mut pos = Vec::new();
    let mut format = OutputFormat::Text;
    let mut fail_pp = 10.0_f64;
    let mut share_url = false;
    let mut base_url = DEFAULT_PLAYGROUND_BASE.to_string();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" | "-f" => {
                i += 1;
                let v = args.get(i).ok_or("--format requires a value")?;
                format = parse_format(v)?;
            }
            "--fail-on-regression" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or("--fail-on-regression requires a number")?;
                fail_pp = v
                    .parse::<f64>()
                    .map_err(|_| format!("invalid threshold '{v}'"))?;
            }
            "--share-url" => share_url = true,
            "--base-url" => {
                i += 1;
                base_url = args.get(i).ok_or("--base-url requires a value")?.clone();
            }
            arg if arg.starts_with('-') => return Err(format!("unknown flag '{arg}'")),
            arg => pos.push(arg.to_string()),
        }
        i += 1;
    }

    if pos.len() != 2 {
        return Err("diff requires exactly two paths: <BEFORE> <AFTER>".to_string());
    }
    let before_raw = read_input(Some(&pos[0]))?;
    let after_raw = read_input(Some(&pos[1]))?;
    let diff = diff_rollouts(&before_raw, &after_raw, fail_pp)?;
    let url = if share_url {
        Some(build_share_url(&base_url, &after_raw))
    } else {
        None
    };

    match format {
        OutputFormat::Text => print!("{}", render::render_diff_text(&diff, url.as_deref())),
        OutputFormat::Markdown => print!("{}", render::render_diff_markdown(&diff, url.as_deref())),
        OutputFormat::Json => {
            let mut j = diff.to_json();
            if let Some(u) = &url {
                j = inject_json_field(&j, "share_url", &escape_json_str(u));
            }
            println!("{j}");
        }
    }

    if diff.regression_detected {
        Ok(2)
    } else {
        Ok(0)
    }
}

fn run_check(args: &[String]) -> Result<i32, String> {
    let mut file: Option<String> = None;
    let mut format = OutputFormat::Text;
    let mut min_active: Option<f64> = None;
    let mut max_trunc: Option<f64> = None;
    let mut max_degen: Option<f64> = None;
    let mut share_url = false;
    let mut base_url = DEFAULT_PLAYGROUND_BASE.to_string();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" | "-f" => {
                i += 1;
                let v = args.get(i).ok_or("--format requires a value")?;
                format = parse_format(v)?;
            }
            "--min-active-groups" => {
                i += 1;
                let v = args.get(i).ok_or("--min-active-groups requires a value")?;
                min_active = Some(v.parse().map_err(|_| format!("invalid percentage '{v}'"))?);
            }
            "--max-truncation-pct" => {
                i += 1;
                let v = args.get(i).ok_or("--max-truncation-pct requires a value")?;
                max_trunc = Some(v.parse().map_err(|_| format!("invalid percentage '{v}'"))?);
            }
            "--max-degen-pct" => {
                i += 1;
                let v = args.get(i).ok_or("--max-degen-pct requires a value")?;
                max_degen = Some(v.parse().map_err(|_| format!("invalid percentage '{v}'"))?);
            }
            "--share-url" => share_url = true,
            "--base-url" => {
                i += 1;
                base_url = args.get(i).ok_or("--base-url requires a value")?.clone();
            }
            arg if arg.starts_with('-') && arg != "-" => {
                return Err(format!("unknown flag '{arg}'"))
            }
            arg => {
                if file.is_some() {
                    return Err(format!("unexpected positional argument '{arg}'"));
                }
                file = Some(arg.to_string());
            }
        }
        i += 1;
    }

    let raw = read_input(file.as_deref())?;
    let rep = analyze_str(&raw)?;
    let url = if share_url {
        Some(build_share_url(&base_url, &raw))
    } else {
        None
    };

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

    let passed = failures.is_empty();
    match format {
        OutputFormat::Text => {
            print!("{}", render::render_analysis_text(&rep, url.as_deref()));
            if passed {
                println!("Gate Status: PASS");
            } else {
                println!("Gate Status: FAIL");
                for f in &failures {
                    println!("  - {f}");
                }
            }
        }
        OutputFormat::Markdown => {
            print!("{}", render::render_analysis_markdown(&rep, url.as_deref()));
            if passed {
                println!("\n**Gate Status:** PASS");
            } else {
                println!("\n**Gate Status:** FAIL");
                for f in &failures {
                    println!("- {f}");
                }
            }
        }
        OutputFormat::Json => {
            let mut j = rep.to_json();
            j = inject_json_field(&j, "gate_passed", if passed { "true" } else { "false" });
            let fail_arr: Vec<String> = failures.iter().map(|f| escape_json_str(f)).collect();
            j = inject_json_field(&j, "gate_failures", &format!("[{}]", fail_arr.join(",")));
            if let Some(u) = &url {
                j = inject_json_field(&j, "share_url", &escape_json_str(u));
            }
            println!("{j}");
        }
    }

    if passed {
        Ok(0)
    } else {
        Ok(2)
    }
}

fn run_chart(args: &[String]) -> Result<i32, String> {
    let mut file: Option<String> = None;
    let mut width = 1100_u32;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--width" => {
                i += 1;
                let v = args.get(i).ok_or("--width requires a value")?;
                width = v.parse().map_err(|_| format!("invalid width '{v}'"))?;
            }
            arg if arg.starts_with('-') && arg != "-" => {
                return Err(format!("unknown flag '{arg}'"))
            }
            arg => {
                if file.is_some() {
                    return Err(format!("unexpected positional argument '{arg}'"));
                }
                file = Some(arg.to_string());
            }
        }
        i += 1;
    }

    let raw = read_input(file.as_deref())?;
    let rep = analyze_str(&raw)?;
    println!("{}", render_chart_svg(&rep, width));
    Ok(0)
}

fn run_completion(args: &[String]) -> Result<i32, String> {
    let shell = args.first().map(|s| s.as_str()).unwrap_or("");
    match shell {
        "bash" => println!(
            "complete -W \"analyze diff check chart mcp completion\" grpo-rollout-xray"
        ),
        "zsh" => println!(
            "#compdef grpo-rollout-xray\n_arguments '1:command:(analyze diff check chart mcp completion)'"
        ),
        "fish" => println!(
            "complete -c grpo-rollout-xray -f -a \"analyze diff check chart mcp completion\""
        ),
        _ => return Err("usage: grpo-rollout-xray completion <bash|zsh|fish>".to_string()),
    }
    Ok(0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = match args.first().map(|s| s.as_str()) {
        None => run_analyze(&[]),
        Some("--version") | Some("-V") => {
            println!("grpo-rollout-xray {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        Some("--help") | Some("-h") | Some("help") => {
            print_help();
            Ok(0)
        }
        Some("analyze") => run_analyze(&args[1..]),
        Some("diff") => run_diff(&args[1..]),
        Some("check") => run_check(&args[1..]),
        Some("chart") => run_chart(&args[1..]),
        Some("mcp") => mcp::run_mcp_stdio().map(|()| 0),
        Some("completion") => run_completion(&args[1..]),
        Some(_) => run_analyze(&args),
    };

    match res {
        Ok(code) => process::exit(code),
        Err(e) => {
            eprintln!("error: {e}");
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inject_json_field_preserves_valid_json() {
        let base = r#"{"effective_batch_pct":50.00}"#;
        let out = inject_json_field(base, "share_url", "\"https://example.com/#rollout=abc\"");
        let parsed = grpo_rollout_xray_core::json::parse_json(&out).unwrap();
        assert_eq!(
            parsed.get_str("share_url"),
            Some("https://example.com/#rollout=abc")
        );
    }
}
