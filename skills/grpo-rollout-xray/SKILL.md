---
name: grpo-rollout-xray
description: Zero-GPU offline forensics for GRPO/RLVR rollout JSONL dumps (verl, TRL, OpenRLHF): detect dead std(reward)==0 advantage groups, length-hacking, format-vs-accuracy decoupling, and degeneration collapse.
---
# grpo-rollout-xray Agent Skill

Use `grpo-rollout-xray` whenever debugging GRPO, RLOO, or RLVR post-training runs (`verl`, `TRL`, `OpenRLHF`, `OpenPipe/ART`, `rllm`) without needing GPUs or external LLM APIs.

## When to Invoke

- **Dead-group / zero-gradient triage:** Inspect why policy gradient signal vanished (`std(reward) == 0` all-zero or all-one prompt groups).
- **Length-hacking & truncation diagnosis:** Measure length-vs-reward Pearson `r`, truncation collapse rate, and `<think>` verbosity spikes.
- **Format-vs-accuracy decoupling:** Catch reward plateaus where `format_reward` hits `1.0` while `acc_reward` stays near `0.0`.
- **Checkpoint / hyperparameter diff:** Compare two rollout `.jsonl` dumps (`step_050.jsonl` vs `step_200.jsonl`) before committing training config changes.

## CLI Quick Reference

```bash
# Analyze stdin or a rollout file
cat rollouts.jsonl | grpo-rollout-xray
grpo-rollout-xray analyze step_100.jsonl --format json --share-url

# Compare two training steps / configs
grpo-rollout-xray diff step_050.jsonl step_200.jsonl --fail-on-regression 10

# Enforce CI / pipeline health gates
grpo-rollout-xray check step_200.jsonl --min-active-groups 40 --max-truncation-pct 25 --max-degen-pct 15

# Render offline SVG diagnostic chart
grpo-rollout-xray chart step_200.jsonl > rollout-xray.svg
```

## Offline MCP Server

Configure `grpo-rollout-xray mcp` (via `.mcp.json` or `docker run --rm -i ...`) to expose four deterministic MCP tools:
- `analyze_rollouts` — group advantage utilization, dead-zero/dead-one splits, length-reward correlation, format-vs-accuracy decoupling, and degeneration diagnostics.
- `diff_rollouts` — baseline vs candidate rollout delta report.
- `check_rollouts` — threshold-gated pass/fail evaluation.
- `render_rollout_chart` — standalone SVG diagnostic chart.
