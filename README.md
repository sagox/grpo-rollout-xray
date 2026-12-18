# grpo-rollout-xray
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-grpo-rollout-xray-3b65c12e/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-grpo-rollout-xray-3b65c12e)


**559 KB single-binary, zero-GPU, zero-dependency offline X-Ray for GRPO and RLVR rollout dumps (`verl`, `TRL`, `OpenRLHF`, `OpenPipe/ART`) — catch dead `std(reward)==0` advantage groups, length-hacking, format-vs-accuracy decoupling, and truncation collapse in milliseconds.**

[Live Rust-WASM Playground](https://sagox.github.io/grpo-rollout-xray/) · [简体中文](README.zh-CN.md) · [Agent Skill](skills/grpo-rollout-xray/SKILL.md) · [Benchmark Script](bench/run_bench.sh)

![grpo-rollout-xray Group Advantage & Length-Reward Forensics](docs/xray-preview.svg)

```bash
# Agent Skill (Claude Code, Codex, Cursor, Antigravity)
npx skills add sagox/grpo-rollout-xray

# Homebrew (macOS & Linux)
brew install sagox/tap/grpo-rollout-xray
```

In Group Relative Policy Optimization (GRPO) and RLVR post-training, whenever all `G` rollouts in a prompt group score identically (`all 0.0` or `all 1.0`), `std(reward) == 0` yields **zero policy gradient** while still burning 100% of your vLLM/SGLang rollout GPU-hours. `grpo-rollout-xray` audits `.jsonl` rollout dumps offline—no GPU, no pandas/PyTorch, no LLM judge, and zero trace uploads.

### Measured Throughput (`./bench/run_bench.sh`)

| Workload (`verl` JSONL) | `grpo-rollout-xray` | Throughput | Python `json` Baseline | GPU / API Cost |
|---|---:|---:|---:|---:|
| `1,000` rollouts (125 groups) | **14.48 ms** | **69,076 rollouts/s** | 49.98 ms (**3.45x** faster) | **$0.00** |
| `10,000` rollouts (1,250 groups) | **116.23 ms** | **86,033 rollouts/s** | 138.87 ms (**1.19x** faster) | **$0.00** |
| `50,000` rollouts (6,250 groups) | **574.66 ms** | **87,008 rollouts/s** | 578.77 ms (**1.01x** faster) | **$0.00** |
| Browser WASM Playground (`connect-src 'none'`) | **< 5 ms** | Client RAM | No install | **$0.00** |

*Note: Rust computes full group `std(reward)`, length-reward Pearson `r`, p95 tokens, `<think>` share, sub-reward decoupling, and 5-gram loop detection; the Python baseline only groups rewards without text diagnostics.*

```console
$ grpo-rollout-xray analyze fixtures/verl_dead_collapse.jsonl
GRPO Rollout X-Ray (verl-jsonl) | 16 rollouts across 4 groups (avg 4.0/group)
Effective Batch (std>0): 1/4 (25.0%) | Dead-Zero: 0 | Dead-One: 1 | Const: 2
Reward: mean=0.475 std=0.466 | Tokens: mean=466 p95=1024 (<think> 86.2%) | Truncated: 6/16 (37.5%)
Length-Reward Pearson r: -0.711 | Collapsed Groups: 1/4 (25.0%) | Loop Rollouts: 2
Sub-Rewards: format=1.000 | accuracy=0.375 | format-acc gap=+0.625

Diagnostics:
  [HIGH] dead_advantage_collapse: 3/4 groups have std(reward)==0 (zero GRPO policy gradient): 0 all-zero, 1 all-one, 2 constant. Effective batch utilization is 25.0%.
  [HIGH] truncation_collapse: 6/16 rollouts (37.5%) hit max_tokens/length truncation before emitting an answer.
  [HIGH] format_accuracy_decoupling: Format reward saturated at 1.00 while accuracy reward remains 0.38 (gap +0.62) — policy may be farming formatting tags without solving tasks.
  [MEDIUM] long_rollout_failure_bias: Negative length-reward correlation (Pearson r = -0.71) — longer rollouts fail or truncate disproportionately.
  [HIGH] intra_group_degeneration: 1/4 groups (25.0%) show duplicate completion collapse or 5-gram repetition loops (2 looping rollouts).
```

---

## Install

```bash
# 1. Agent Skill (Claude Code, Codex, Cursor, OpenCode, Antigravity)
npx skills add sagox/grpo-rollout-xray

# 2. Homebrew (macOS & Linux)
brew install sagox/tap/grpo-rollout-xray

# 3. Linux / macOS static release binary (verifies SHA-256)
curl -fsSL https://raw.githubusercontent.com/sagox/grpo-rollout-xray/main/install.sh | sh

# 4. Build from source (0 external crates — compiles offline with Cargo)
cargo install --git https://github.com/sagox/grpo-rollout-xray
```

---

## Four Surfaces, One Zero-Dependency Rust Core

### 1. Offline CLI (`analyze`, `diff`, `check`, `chart`)

Supports flat JSONL (`verl` `uid`/`input`/`output`/`reward_extra_info`, `OpenRLHF` `rm_score`), grouped JSONL (`TRL` `completions`/`rewards`/`finish_reasons`, `OpenPipe/ART`), JSON arrays, or a directory of per-step `.jsonl` files.

```bash
# Auto-read from stdin or file
cat rollouts.jsonl | grpo-rollout-xray
grpo-rollout-xray analyze fixtures/trl_grouped_length_hack.jsonl --format json --share-url

# Compare step 120 vs step 240 and exit 2 if effective batch regresses or collapse spikes
grpo-rollout-xray diff fixtures/verl_dead_collapse.jsonl fixtures/verl_healthy.jsonl --fail-on-regression 10

# Enforce post-training health gates in pipelines or CI (exits 2 on failure)
grpo-rollout-xray check fixtures/verl_healthy.jsonl --min-active-groups 60 --max-truncation-pct 20 --max-degen-pct 15

# Render self-contained dark-theme SVG forensics chart
grpo-rollout-xray chart fixtures/verl_dead_collapse.jsonl > rollout-xray.svg
```

### 2. Zero-Upload Rust-WASM Playground

Open [https://sagox.github.io/grpo-rollout-xray/](https://sagox.github.io/grpo-rollout-xray/) to inspect sensitive rollout dumps directly in browser RAM (`Content-Security-Policy: connect-src 'none'`). Share snapshots across your team via `#rollout=...` URL fragments that never touch a server.

### 3. Offline MCP Server (`grpo-rollout-xray mcp`) & Claude Plugin

Exposes 4 deterministic MCP tools (`analyze_rollouts`, `diff_rollouts`, `check_rollouts`, `render_rollout_chart`) over stdio (`Content-Length` and newline-delimited JSON-RPC 2.0):

```json
{
  "mcpServers": {
    "grpo-rollout-xray": {
      "command": "grpo-rollout-xray",
      "args": ["mcp"]
    }
  }
}
```

Or run containerized via the unprivileged `Dockerfile` (`USER nobody`):

```bash
docker build -t grpo-rollout-xray .
docker run --rm -i grpo-rollout-xray
```

### 4. GitHub Actions CI Gate (`action.yml`)

```yaml
- uses: sagox/grpo-rollout-xray@v0.1.0
  with:
    before-path: evals/step_120.jsonl
    after-path: evals/step_240.jsonl
    fail-on-regression: "10"
```

---

## Limitations & Non-Goals

- **Token estimation fallback:** When rollout logs omit explicit `response_tokens` / `completion_tokens` / `tokens`, `grpo-rollout-xray` estimates tokens deterministically via `ceil(chars / 4)` rather than shipping a model-specific BPE tokenizer.
- **Correlation vs. causality:** Length-reward Pearson `r` detects linear association between completion length and reward; always inspect the flagged samples before changing length penalties.
- **Offline log scope:** Analyzes exported rollout JSON/JSONL snapshots; does not hook directly into live vLLM/SGLang workers or compute PPO/GRPO gradients.

## License

MIT — see [LICENSE](LICENSE).
