# grpo-rollout-xray
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-sagox-grpo-rollout-xray-3b65c12e/badge.svg)](https://www.tensorblock.co/mcp/servers/github-sagox-grpo-rollout-xray-3b65c12e)


**559 KB 单文件、零 GPU、零外部依赖的 GRPO / RLVR 离线 Rollout 诊断工具（支持 `verl`、`TRL`、`OpenRLHF`、`OpenPipe/ART`）——毫秒级定位 `std(reward)==0` 死组梯度消失、长度刷分（Length-Hacking）、格式与准确率脱节及截断崩溃。**

[English](README.md) · [在线 Rust-WASM 沙盒](https://sagox.github.io/grpo-rollout-xray/) · [Agent Skill](skills/grpo-rollout-xray/SKILL.md) · [基准测试脚本](bench/run_bench.sh)

![grpo-rollout-xray Group Advantage & Length-Reward Forensics](docs/xray-preview.svg)

```bash
# 安装 Agent Skill（支持 Claude Code / Codex / Cursor / Antigravity）
npx skills add sagox/grpo-rollout-xray

# Homebrew 安装（macOS & Linux）
brew install sagox/tap/grpo-rollout-xray
```

在 GRPO / RLVR 后训练中，当同一个 Prompt 分组内的所有 `G` 条采样得分完全一致（全 `0.0` 或全 `1.0`）时，组内标准差 `std(reward) == 0`，**策略梯度贡献为 0**，却依然消耗 100% 的 vLLM/SGLang 推理 GPU 算力。`grpo-rollout-xray` 完全离线读取 `.jsonl` 日志，无需 GPU、无需 PyTorch/pandas、无需调用 LLM 裁判，数据零上传。

### 实测吞吐量（`./bench/run_bench.sh`）

| 负载规模（`verl` JSONL） | `grpo-rollout-xray` | 吞吐量 | Python `json` 基线 | GPU / API 费用 |
|---|---:|---:|---:|---:|
| `1,000` 条 rollout（125 组） | **14.48 ms** | **69,076 rollouts/s** | 49.98 ms（快 **3.45x**） | **$0.00** |
| `10,000` 条 rollout（1,250 组） | **116.23 ms** | **86,033 rollouts/s** | 138.87 ms（快 **1.19x**） | **$0.00** |
| `50,000` 条 rollout（6,250 组） | **574.66 ms** | **87,008 rollouts/s** | 578.77 ms（快 **1.01x**） | **$0.00** |
| 浏览器 WASM 沙盒（`connect-src 'self'`） | **< 5 ms** | 浏览器本地内存 | 零安装 | **$0.00** |

## 核心功能

1. **零梯度死组检测（`std(reward) == 0`）：** 自动区分全错死组（`dead_zero`）、全对饱和死组（`dead_one`）与恒定奖励死组（`dead_constant`），量化有效批次利用率（Effective Batch %）。
2. **长度刷分与截断崩塌诊断：** 计算长度-奖励 Pearson 相关系数 `r`、P95 Token、`max_tokens` 截断率与 `<think>` 占比。
3. **格式奖励 vs 准确率脱节告警：** 自动识别 `format_reward` 满分而 `acc_reward` 停滞的刷分平台期。
4. **组内坍缩与 5-gram 复读检测：** 识别组内重复采样坍缩与推理复读死循环。
5. **四位一体：** 单文件 CLI（`analyze` / `diff` / `check` / `chart`）+ 纯前端 Rust-WASM 沙盒（`#rollout=` 零上传分享）+ 离线 MCP Server（`grpo-rollout-xray mcp`）+ GitHub Marketplace CI Action。

## 局限性与非目标（Limitations & Non-Goals）

- 若日志未记录显式 `response_tokens` / `tokens` 字段，工具使用确定性的 `ceil(chars / 4)` 估算长度，不内置特定模型词表分词器。
- Pearson `r` 仅反映长度与奖励的线性相关性，不代表因果关系；调整长度惩罚前请结合具体样本复核。
- 仅面向导出的离线 JSON/JSONL 快照诊断，不直接挂载或修改在线 vLLM/SGLang 采样进程。

## 开源协议

MIT — 详见 [LICENSE](LICENSE)。
