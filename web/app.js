const PRESETS = {
  "verl-collapse": [
    '{"uid":"gsm8k_0142","step":120,"input":"Natalia sold 48 clips in April and half as many in May.","output":"<think>Wait let me re-verify 48/2 wait let me re-verify 48/2 wait let me re-verify 48/2 wait let me re-verify 48/2</think>\\n<answer>12</answer>","reward":0.1,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"length","response_tokens":1024}',
    '{"uid":"gsm8k_0142","step":120,"input":"Natalia sold 48 clips in April and half as many in May.","output":"<think>Wait let me re-verify 48/2 wait let me re-verify 48/2 wait let me re-verify 48/2 wait let me re-verify 48/2</think>\\n<answer>12</answer>","reward":0.1,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"length","response_tokens":1024}',
    '{"uid":"gsm8k_0142","step":120,"input":"Natalia sold 48 clips in April and half as many in May.","output":"<think>48 * 0.5 = 24? Maybe 16.</think>\\n<answer>16</answer>","reward":0.1,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"stop","response_tokens":340}',
    '{"uid":"gsm8k_0142","step":120,"input":"Natalia sold 48 clips in April and half as many in May.","output":"<think>48 + 24...</think>\\n<answer>64</answer>","reward":0.1,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"length","response_tokens":1024}',
    '{"uid":"math_0881","step":120,"input":"Sum of positive roots of x^2 - 5x + 6 = 0","output":"<think>2 + 3 = 5.</think>\\n<answer>5</answer>","reward":1.1,"reward_extra_info":{"acc":1.0,"format":1.0},"finish_reason":"stop","response_tokens":96}',
    '{"uid":"math_0881","step":120,"input":"Sum of positive roots of x^2 - 5x + 6 = 0","output":"<think>(x-2)(x-3)=0 -> 5.</think>\\n<answer>5</answer>","reward":1.1,"reward_extra_info":{"acc":1.0,"format":1.0},"finish_reason":"stop","response_tokens":110}',
    '{"uid":"olympiad_0031","step":120,"input":"7^100 mod 13","output":"<think>7^12=1 mod 13 => 7^4=9 mod 13.</think>\\n<answer>9</answer>","reward":1.1,"reward_extra_info":{"acc":1.0,"format":1.0},"finish_reason":"stop","response_tokens":148}',
    '{"uid":"olympiad_0031","step":120,"input":"7^100 mod 13","output":"<think>Powers mod 13 ran out of budget...</think>\\n<answer>7</answer>","reward":0.1,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"length","response_tokens":1024}'
  ].join("\n"),
  "verl-healthy": [
    '{"uid":"gsm8k_0142","step":240,"input":"Natalia sold 48 clips in April and half as many in May.","output":"<think>48 + 24 = 72.</think>\\n<answer>72</answer>","reward":1.1,"reward_extra_info":{"acc":1.0,"format":1.0},"finish_reason":"stop","response_tokens":118}',
    '{"uid":"gsm8k_0142","step":240,"input":"Natalia sold 48 clips in April and half as many in May.","output":"<think>48 / 2 = 24.</think>\\n<answer>24</answer>","reward":0.1,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"stop","response_tokens":130}',
    '{"uid":"math_0881","step":240,"input":"Sum of positive roots of x^2 - 5x + 6 = 0","output":"<think>2 + 3 = 5.</think>\\n<answer>5</answer>","reward":1.1,"reward_extra_info":{"acc":1.0,"format":1.0},"finish_reason":"stop","response_tokens":90}',
    '{"uid":"math_0881","step":240,"input":"Sum of positive roots of x^2 - 5x + 6 = 0","output":"<think>Forgot x=3.</think>\\n<answer>2</answer>","reward":0.1,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"stop","response_tokens":102}',
    '{"uid":"olympiad_0031","step":240,"input":"7^100 mod 13","output":"<think>7^4 = 9 mod 13.</think>\\n<answer>9</answer>","reward":1.1,"reward_extra_info":{"acc":1.0,"format":1.0},"finish_reason":"stop","response_tokens":144}',
    '{"uid":"olympiad_0031","step":240,"input":"7^100 mod 13","output":"<think>Miscalculated mod 13 as 4.</think>\\n<answer>4</answer>","reward":0.1,"reward_extra_info":{"acc":0.0,"format":1.0},"finish_reason":"stop","response_tokens":160}'
  ].join("\n"),
  "trl-length": [
    '{"prompt_id":"trl_p1","prompt":"Prove sqrt(2) is irrational.","completions":["Short.","<think>Suppose p/q in lowest terms, 2q^2=p^2.</think> Complete proof.","<think>Let us expand every trivial identity in detail so this response is very long and thorough: 1=1, 2=2, 3=3, suppose p/q reduced, 2q^2=p^2, p even, q even, contradiction.</think> Long thorough verified proof.","No"],"rewards":[0.1,0.7,1.0,0.0],"tokens":[42,320,760,12],"finish_reasons":["stop","stop","stop","stop"]}',
    '{"prompt_id":"trl_p2","prompt":"Integral of x*e^x dx.","completions":["xe^x - e^x","Integration by parts => xe^x - e^x + C.","Let us carefully apply integration by parts showing every algebraic step and differentiating back to verify!","e^x"],"rewards":[0.2,0.7,1.0,0.0],"tokens":[24,180,680,8],"finish_reasons":["stop","stop","stop","stop"]}'
  ].join("\n")
};

let wasmExports = null;
let mode = "analyze";
let lastSvg = "";

const elStatus = document.getElementById("wasm-status");
const elInput = document.getElementById("rollout-input");
const elAfterInput = document.getElementById("rollout-after-input");
const elInputGrid = document.getElementById("input-grid");
const elDiffPanel = document.getElementById("diff-panel");
const elPrimaryTitle = document.getElementById("primary-input-title");
const elSummary = document.getElementById("summary-bar");
const elChart = document.getElementById("chart-container");
const elDiag = document.getElementById("diagnostics-list");
const elGroups = document.getElementById("groups-list");
const elBtnAnalyze = document.getElementById("mode-analyze");
const elBtnDiff = document.getElementById("mode-diff");
const elBtnShare = document.getElementById("btn-share");
const elBtnTheme = document.getElementById("btn-theme");
const elBtnSvg = document.getElementById("btn-download-svg");

const encoder = new TextEncoder();
const decoder = new TextDecoder();

function encodeBase64Url(text) {
  const bytes = encoder.encode(text);
  let bin = "";
  for (let i = 0; i < bytes.length; i += 1) {
    bin += String.fromCharCode(bytes[i]);
  }
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

function decodeBase64Url(str) {
  const padLen = (4 - (str.length % 4)) % 4;
  const b64 = str.replace(/-/g, "+").replace(/_/g, "/") + "=".repeat(padLen);
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i += 1) {
    bytes[i] = bin.charCodeAt(i);
  }
  return decoder.decode(bytes);
}

function callWasmStr(fnName, text, extraArg) {
  const bytes = encoder.encode(text);
  const ptr = wasmExports.alloc(bytes.length);
  new Uint8Array(wasmExports.memory.buffer, ptr, bytes.length).set(bytes);
  const rc =
    extraArg === undefined
      ? wasmExports[fnName](ptr, bytes.length)
      : wasmExports[fnName](ptr, bytes.length, extraArg);
  wasmExports.dealloc(ptr, bytes.length);
  const outPtr = wasmExports.result_ptr();
  const outLen = wasmExports.result_len();
  const outText = decoder.decode(new Uint8Array(wasmExports.memory.buffer, outPtr, outLen));
  return { ok: rc === 0, text: outText };
}

function callWasmDiff(beforeText, afterText) {
  const b1 = encoder.encode(beforeText);
  const b2 = encoder.encode(afterText);
  const p1 = wasmExports.alloc(b1.length);
  const p2 = wasmExports.alloc(b2.length);
  new Uint8Array(wasmExports.memory.buffer, p1, b1.length).set(b1);
  new Uint8Array(wasmExports.memory.buffer, p2, b2.length).set(b2);
  const rc = wasmExports.diff_rollouts(p1, b1.length, p2, b2.length);
  wasmExports.dealloc(p1, b1.length);
  wasmExports.dealloc(p2, b2.length);
  const outPtr = wasmExports.result_ptr();
  const outLen = wasmExports.result_len();
  const outText = decoder.decode(new Uint8Array(wasmExports.memory.buffer, outPtr, outLen));
  return { ok: rc === 0, text: outText };
}

function makeStat(label, value) {
  const box = document.createElement("div");
  box.className = "stat";
  const k = document.createElement("div");
  k.className = "k";
  k.textContent = label;
  const v = document.createElement("div");
  v.className = "v";
  v.textContent = value;
  box.appendChild(k);
  box.appendChild(v);
  return box;
}

function makeCard(cls, title, body) {
  const card = document.createElement("div");
  card.className = `card ${cls}`;
  const t = document.createElement("div");
  t.className = "card-title";
  t.textContent = title;
  const b = document.createElement("div");
  b.className = "card-body";
  b.textContent = body;
  card.appendChild(t);
  card.appendChild(b);
  return card;
}

function renderAnalyze(raw) {
  elSummary.innerHTML = "";
  elDiag.innerHTML = "";
  elGroups.innerHTML = "";
  elChart.innerHTML = "";

  const res = callWasmStr("analyze_rollouts", raw);
  if (!res.ok) {
    elDiag.appendChild(makeCard("high", "Parse Error", res.text));
    return;
  }
  const rep = JSON.parse(res.text);
  elSummary.appendChild(makeStat("Format", rep.format));
  elSummary.appendChild(makeStat("Rollouts / Groups", `${rep.total_rollouts} / ${rep.total_groups}`));
  elSummary.appendChild(makeStat("Active Groups (std>0)", `${rep.effective_batch_pct.toFixed(1)}%`));
  elSummary.appendChild(makeStat("Mean Reward", rep.mean_reward.toFixed(3)));
  elSummary.appendChild(makeStat("Truncated", `${rep.truncation_pct.toFixed(1)}%`));
  elSummary.appendChild(
    makeStat(
      "Len-Reward r",
      `${rep.length_reward_pearson_r >= 0 ? "+" : ""}${rep.length_reward_pearson_r.toFixed(2)}`
    )
  );

  const svgRes = callWasmStr("render_chart", raw, 1100);
  if (svgRes.ok) {
    lastSvg = svgRes.text;
    const parser = new DOMParser();
    const doc = parser.parseFromString(svgRes.text, "image/svg+xml");
    if (doc.documentElement && doc.documentElement.tagName.toLowerCase() === "svg") {
      elChart.appendChild(document.importNode(doc.documentElement, true));
    }
  }

  if (rep.diagnostics.length === 0) {
    elDiag.appendChild(makeCard("info", "Batch Healthy", "No dead-group collapse, truncation spike, or format-vs-accuracy decoupling detected."));
  } else {
    for (const d of rep.diagnostics) {
      elDiag.appendChild(makeCard(d.severity, `[${d.severity.toUpperCase()}] ${d.kind}`, d.detail));
    }
  }

  for (const g of rep.groups.slice(0, 30)) {
    const title = `${g.group_id} (n=${g.rollout_count}) · ${g.status}`;
    const body = `mean=${g.mean_reward.toFixed(2)} std=${g.std_reward.toFixed(2)} | mean_tok=${g.mean_tokens.toFixed(0)} | trunc=${g.truncated_count} | uniq=${(g.unique_ratio * 100).toFixed(0)}%`;
    elGroups.appendChild(makeCard(g.status, title, body));
  }
}

function renderDiff(beforeRaw, afterRaw) {
  elSummary.innerHTML = "";
  elDiag.innerHTML = "";
  elGroups.innerHTML = "";
  elChart.innerHTML = "";

  const res = callWasmDiff(beforeRaw, afterRaw);
  if (!res.ok) {
    elDiag.appendChild(makeCard("high", "Diff Error", res.text));
    return;
  }
  const diff = JSON.parse(res.text);
  elSummary.appendChild(
    makeStat(
      "Active Groups Δ",
      `${diff.effective_batch_delta_pct >= 0 ? "+" : ""}${diff.effective_batch_delta_pct.toFixed(1)} pp`
    )
  );
  elSummary.appendChild(
    makeStat(
      "Mean Reward Δ",
      `${diff.mean_reward_delta >= 0 ? "+" : ""}${diff.mean_reward_delta.toFixed(3)}`
    )
  );
  elSummary.appendChild(
    makeStat(
      "Truncation Δ",
      `${diff.truncation_delta_pct >= 0 ? "+" : ""}${diff.truncation_delta_pct.toFixed(1)} pp`
    )
  );
  elSummary.appendChild(
    makeStat(
      "Collapse Δ",
      `${diff.degen_groups_delta_pct >= 0 ? "+" : ""}${diff.degen_groups_delta_pct.toFixed(1)} pp`
    )
  );
  elSummary.appendChild(
    makeStat("Status", diff.regression_detected ? "REGRESSION" : "PASS")
  );

  const svgRes = callWasmStr("render_chart", afterRaw, 1100);
  if (svgRes.ok) {
    lastSvg = svgRes.text;
    const parser = new DOMParser();
    const doc = parser.parseFromString(svgRes.text, "image/svg+xml");
    if (doc.documentElement && doc.documentElement.tagName.toLowerCase() === "svg") {
      elChart.appendChild(document.importNode(doc.documentElement, true));
    }
  }

  if (diff.regression_detected) {
    for (const r of diff.regression_reasons) {
      elDiag.appendChild(makeCard("high", "Regression Detected", r));
    }
  } else {
    elDiag.appendChild(makeCard("info", "Candidate Step Improved / Clean", "No effective-batch, truncation, or collapse regressions detected."));
  }
}

function runCurrent() {
  if (!wasmExports) return;
  if (mode === "analyze") {
    renderAnalyze(elInput.value);
  } else {
    renderDiff(elInput.value, elAfterInput.value);
  }
}

function setMode(nextMode) {
  mode = nextMode;
  elBtnAnalyze.classList.toggle("active", mode === "analyze");
  elBtnDiff.classList.toggle("active", mode === "diff");
  elDiffPanel.classList.toggle("hidden", mode === "analyze");
  elInputGrid.classList.toggle("two-col", mode === "diff");
  elPrimaryTitle.textContent =
    mode === "diff"
      ? "Before Snapshot (Baseline Step)"
      : "Paste GRPO/RLVR Rollout JSONL / JSON (verl, TRL, OpenRLHF)";
  runCurrent();
}

elBtnAnalyze.addEventListener("click", () => setMode("analyze"));
elBtnDiff.addEventListener("click", () => setMode("diff"));

for (const chip of document.querySelectorAll(".chip")) {
  chip.addEventListener("click", () => {
    const key = chip.getAttribute("data-preset");
    if (key === "verl-diff") {
      elInput.value = PRESETS["verl-collapse"];
      elAfterInput.value = PRESETS["verl-healthy"];
      setMode("diff");
    } else if (PRESETS[key]) {
      elInput.value = PRESETS[key];
      setMode("analyze");
    }
  });
}

elInput.addEventListener("input", runCurrent);
elAfterInput.addEventListener("input", runCurrent);

elBtnTheme.addEventListener("click", () => {
  const html = document.documentElement;
  const next = html.getAttribute("data-theme") === "dark" ? "light" : "dark";
  html.setAttribute("data-theme", next);
});

elBtnShare.addEventListener("click", async () => {
  const payload = mode === "diff" ? elAfterInput.value : elInput.value;
  const hash = `#rollout=${encodeBase64Url(payload)}`;
  window.history.replaceState(null, "", hash);
  try {
    await navigator.clipboard.writeText(window.location.href);
    elBtnShare.textContent = "Copied #rollout= URL";
    setTimeout(() => {
      elBtnShare.textContent = "Copy #rollout= Link";
    }, 1800);
  } catch {
    elBtnShare.textContent = "URL Updated";
  }
});

elBtnSvg.addEventListener("click", () => {
  if (!lastSvg) return;
  const blob = new Blob([lastSvg], { type: "image/svg+xml" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = "grpo-rollout-xray.svg";
  a.click();
  URL.revokeObjectURL(url);
});

async function init() {
  try {
    const resp = await fetch("grpo_rollout_xray.wasm");
    const bytes = await resp.arrayBuffer();
    const inst = await WebAssembly.instantiate(bytes, {});
    wasmExports = inst.instance.exports;
    const kb = Math.round(bytes.byteLength / 1024);
    elStatus.textContent = `Rust-WASM ready (${kb} KB · offline)`;

    if (window.location.hash.startsWith("#rollout=")) {
      const decoded = decodeBase64Url(window.location.hash.slice("#rollout=".length));
      elInput.value = decoded;
    } else {
      elInput.value = PRESETS["verl-collapse"];
    }
    runCurrent();
  } catch (err) {
    elStatus.textContent = "WASM load failed";
    elDiag.appendChild(makeCard("high", "WASM Error", String(err)));
  }
}

init();
