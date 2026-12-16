#!/usr/bin/env sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${ROOT}/target/release/grpo-rollout-xray"

if [ ! -x "$BIN" ]; then
  cargo build --manifest-path "${ROOT}/Cargo.toml" --release --bin grpo-rollout-xray >/dev/null
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

python3 - "$TMP_DIR" <<'PY'
import json, sys, os

out_dir = sys.argv[1]
for n in (1000, 10000, 50000):
    path = os.path.join(out_dir, f"rollouts_{n}.jsonl")
    with open(path, "w") as f:
        for i in range(n):
            gid = f"p_{i // 8}"
            reward = 1.1 if (i % 8 == 0 and (i // 8) % 2 == 0) else 0.1
            acc = 1.0 if reward > 1.0 else 0.0
            trunc = "length" if (i % 5 == 0) else "stop"
            rec = {
                "uid": gid,
                "step": 120,
                "input": "Compute remainder mod 13",
                "output": "<think>step 1 check 7^4 mod 13 = 9</think><answer>9</answer>",
                "reward": reward,
                "reward_extra_info": {"acc": acc, "format": 1.0},
                "finish_reason": trunc,
                "response_tokens": 120 + (i % 400),
            }
            f.write(json.dumps(rec) + "\n")
PY

python3 - "$BIN" "$TMP_DIR" <<'PY'
import statistics, subprocess, sys, time, os, json

bin_path, tmp_dir = sys.argv[1], sys.argv[2]

def bench_cmd(cmd, runs=5):
    times = []
    for _ in range(runs):
        t0 = time.perf_counter()
        subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
        times.append((time.perf_counter() - t0) * 1000.0)
    return statistics.median(times)

for n in (1000, 10000, 50000):
    path = os.path.join(tmp_dir, f"rollouts_{n}.jsonl")
    rust_ms = bench_cmd([bin_path, "analyze", path, "--format", "json"], runs=5 if n <= 10000 else 3)
    py_script = (
        "import json, math, sys; "
        "rows=[json.loads(l) for l in open(sys.argv[1])]; "
        "g={}; [g.setdefault(r['uid'],[]).append(r['reward']) for r in rows]; "
        "act=sum(1 for v in g.values() if max(v)!=min(v)); "
        "print(act)"
    )
    py_ms = bench_cmd(["python3", "-c", py_script, path], runs=5 if n <= 10000 else 3)
    rate = n / (rust_ms / 1000.0)
    print(f"n={n:5d} | grpo-rollout-xray: {rust_ms:7.2f} ms ({rate:,.0f} rollouts/s) | python3 stdlib baseline: {py_ms:7.2f} ms | speedup: {py_ms/rust_ms:.2f}x")
PY
