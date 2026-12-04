#!/usr/bin/env python3
"""Build the maintainer's activation page (share/activation/rustgis-activation-tool.html) from
the single source of truth, crates/engine/activation/vectors.json: the 64-word table, the
constants and the golden vectors all come from that one file, so the page's SHA-256 can never
drift from the client's (spec §2: the table is loaded from one source, one copy in the repo).

The page derives activation codes, so it is for the maintainer only: it is not shipped with
any installer and `share/activation/` is git-ignored — keep it out of packages and commits.

The page is fully offline: its SHA-256 is a small pure-JS implementation (FIPS 180-4, the
padding done as ceil((len+9)/64)*64 blocks — the trap the spec's appendix describes), and on
load it re-derives every golden vector and shows whether each word matches. Regenerate after
vectors.json changes: `python scripts/build-activation-tool.py`.
"""

import json
import math
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
SPEC = ROOT / "crates" / "engine" / "activation" / "vectors.json"
OUT = ROOT / "share" / "activation" / "rustgis-activation-tool.html"


def fips_constants() -> str:
    """The SHA-256 K and H words, derived here (first 64 primes' cube roots' fractional
    parts, first 8 primes' square roots'), so nothing is hand-copied. Embedded as JS."""
    primes = []
    candidate = 2
    while len(primes) < 64:
        if all(candidate % p for p in primes if p * p <= candidate):
            primes.append(candidate)
        candidate += 1
        if candidate % 2 == 0:
            candidate += 1

    def frac32(x: float) -> int:
        f = math.modf(x)[0]
        return int(f * 4294967296) % 4294967296

    k = [f"0x{frac32(primes[i] ** (1.0 / 3.0)):08x}" for i in range(64)]
    h = [f"0x{frac32(primes[i] ** 0.5):08x}" for i in range(8)]
    return ", ".join(k), ", ".join(h)


def main() -> None:
    k, h = fips_constants()
    vectors = json.loads(SPEC.read_text(encoding="utf-8"))
    words = vectors["words"]
    assert len(words) == vectors["word_count"] == 64, "the word table must be 64 words"
    # The domain the Rust code hashes: a real newline 0x0A, 22 bytes (spec §1).
    assert vectors["domain"] == "\nrustgis-activation-v1" and len(vectors["domain"]) == 22

    html = TEMPLATE
    for name, value in [
        ("__WORDS__", json.dumps(words, ensure_ascii=False)),
        ("__KEY__", json.dumps(vectors["key"], ensure_ascii=False)),
        ("__APP_ID__", json.dumps(vectors["app_id"], ensure_ascii=False)),
        ("__SEP__", json.dumps(vectors["separator"], ensure_ascii=False)),
        ("__VECTORS__", json.dumps(vectors["vectors"], ensure_ascii=False)),
        ("__CROSS__", json.dumps(vectors["cross_product_isolation"], ensure_ascii=False)),
        ("__K__", k),
        ("__H__", h),
    ]:
        html = html.replace(name, value)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(html, encoding="utf-8", newline="\n")
    print(f"wrote {OUT.relative_to(ROOT)} ({OUT.stat().st_size} bytes, {len(vectors['vectors'])} golden vectors embedded)")


TEMPLATE = r"""<!DOCTYPE html>
<html lang="zh">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>RustGIS 激活码生成器</title>
<style>
:root { --base: #0B1B1D; --card: #102428; --gold: #E3A93C; --good: #4FBF8B; --bad: #E2585E; --dim: #8AA0A3; }
* { box-sizing: border-box; }
body { margin: 0; background: var(--base); color: #DCE5E4; font: 15px/1.6 "Segoe UI", "Microsoft YaHei", sans-serif; }
main { max-width: 760px; margin: 0 auto; padding: 48px 24px 64px; }
h1 { color: var(--gold); font-size: 26px; margin: 0 0 4px; }
.sub { color: var(--dim); margin: 0 0 24px; }
.card { background: var(--card); border: 1px solid rgba(227, 169, 60, 0.35); border-radius: 10px; padding: 24px; margin-bottom: 20px; }
.card h2 { font-size: 17px; margin: 0 0 12px; color: var(--gold); }
label { display: block; color: var(--dim); font-size: 13px; margin: 14px 0 4px; }
input { width: 100%; background: #0D1E21; border: 1px solid rgba(227, 169, 60, 0.25); border-radius: 6px; color: #DCE5E4;
        font: 15px/1.4 "Consolas", "Courier New", monospace; padding: 10px 12px; }
.out { font: 26px/1.4 "Consolas", "Courier New", monospace; color: var(--gold); letter-spacing: 1px; min-height: 40px; margin: 12px 0; }
.row { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
button { background: var(--gold); color: #0B1B1D; border: 0; border-radius: 6px; font: 600 14px/1 inherit; padding: 10px 18px; cursor: pointer; }
button.plain { background: transparent; color: var(--dim); border: 1px solid rgba(227, 169, 60, 0.35); }
.err { color: var(--bad); font-size: 13px; min-height: 18px; margin-top: 6px; }
.ok { color: var(--good); font-size: 13px; }
table { border-collapse: collapse; width: 100%; font: 13px/1.5 "Consolas", "Courier New", monospace; }
th, td { text-align: left; padding: 5px 8px; border-bottom: 1px solid rgba(138, 160, 163, 0.15); vertical-align: top; }
th { color: var(--dim); font-weight: 600; }
td.ok { color: var(--good); white-space: nowrap; }
td.bad { color: var(--bad); white-space: nowrap; }
.badge { display: inline-block; padding: 2px 10px; border-radius: 10px; font-size: 13px; }
.badge.ok { background: rgba(79, 191, 139, 0.15); color: var(--good); }
.badge.bad { background: rgba(226, 88, 94, 0.15); color: var(--bad); }
.notes { color: var(--dim); font-size: 13px; }
.notes li { margin: 6px 0; }
</style>
</head>
<body>
<main>
  <h1>RustGIS 激活码生成器</h1>
  <p class="sub">纯静态离线页面，不联网。算法与客户端逐字节一致：同一机器码在 RustGIS 与其他产品中生成不同激活码。</p>

  <div class="card">
    <h2>自检</h2>
    <div class="row">
      <span id="selftest-badge" class="badge">…</span>
      <span id="selftest-text" class="ok"></span>
    </div>
    <table id="selftest-table" style="margin-top: 12px">
      <thead><tr><th>向量</th><th>机器码</th><th>激活码</th><th>结果</th></tr></thead>
      <tbody></tbody>
    </table>
  </div>

  <div class="card">
    <h2>机器码 → 激活码</h2>
    <label>机器码（4 个词语，用短横线分隔）</label>
    <input id="machine-code" placeholder="如 森林-坐标-沙漠-平原">
    <div class="row">
      <button onclick="generate()">生成</button>
      <button class="plain" onclick="copyResult()">复制激活码</button>
    </div>
    <div class="out" id="result"></div>
    <div class="err" id="error"></div>
  </div>

  <div class="card">
    <h2>机器标识 → 机器码 / 激活码</h2>
    <label>机器标识（UUID / machine-id / MachineGuid 原值；自动去空白并转小写）</label>
    <input id="machine-id" placeholder="如 3C6F-xxxx-xxxx-xxxx 或 /etc/machine-id 的内容">
    <div class="row"><button onclick="generateFromId()">生成</button></div>
    <label>机器码</label>
    <div class="out" id="id-machine-code" style="font-size: 20px"></div>
    <label>激活码</label>
    <div class="out" id="id-activation-code" style="font-size: 20px"></div>
  </div>

  <div class="card notes">
    <h2>说明</h2>
    <ul>
      <li>词表 64 · 固定 4 词；APP_ID = rustgis；SHA-256 · 离线派生。</li>
      <li>KEY 随分发物一起发布，门禁定位是「正版提示 + 防误用」，不是抗逆向机制。若要提高强度，改用 Ed25519 许可证签名（私钥只在维护者手里）。</li>
      <li>获取激活码：把本机机器码发至 license@fangyu.dev，回传四个词即可激活；试用期不延长。</li>
    </ul>
  </div>
</main>
<script>
"use strict";
// --- The single source of truth (crates/engine/activation/vectors.json), embedded by the generator.
const WORDS = __WORDS__;
const KEY = __KEY__;
const APP_ID = __APP_ID__;
const SEP = __SEP__;
// The domain tag the client hashes: a newline (0x0A) followed by the product tag — 22 bytes.
const DOMAIN = "\nrustgis-activation-v1";

// --- SHA-256 (FIPS 180-4), pure JS, padding as ceil((len + 9) / 64) blocks.
const K = [__K__];
function sha256(bytes) {
  const h = [__H__];
  const total = Math.ceil((bytes.length + 9) / 64) * 64;
  const data = new Uint8Array(total);
  data.set(bytes);
  data[bytes.length] = 0x80;
  const bits = bytes.length * 8;
  for (let i = 0; i < 8; i++) data[total - 8 + i] = (bits / Math.pow(2, 8 * (7 - i))) & 0xff;
  const w = new Array(64).fill(0);
  const rotr = (x, n) => (x >>> n) | (x << (32 - n));
  for (let off = 0; off < total; off += 64) {
    for (let t = 0; t < 16; t++) {
      w[t] = (data[off + 4 * t] << 24) | (data[off + 4 * t + 1] << 16) | (data[off + 4 * t + 2] << 8) | data[off + 4 * t + 3];
    }
    for (let t = 16; t < 64; t++) {
      const s0 = rotr(w[t - 15], 7) ^ rotr(w[t - 15], 18) ^ (w[t - 15] >>> 3);
      const s1 = rotr(w[t - 2], 17) ^ rotr(w[t - 2], 19) ^ (w[t - 2] >>> 10);
      w[t] = (w[t - 16] + s0 + w[t - 7] + s1) | 0;
    }
    let [a, b, c, d, e, f, g, hh] = h;
    for (let t = 0; t < 64; t++) {
      const S1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
      const ch = (e & f) ^ (~e & g);
      const temp = (hh + S1 + ch + K[t] + w[t]) | 0;
      const S0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const temp2 = (S0 + maj) | 0;
      hh = g; g = f; f = e; e = (d + temp) | 0; d = c; c = b; b = a; a = (temp + temp2) | 0;
    }
    h[0] = (h[0] + a) | 0; h[1] = (h[1] + b) | 0; h[2] = (h[2] + c) | 0; h[3] = (h[3] + d) | 0;
    h[4] = (h[4] + e) | 0; h[5] = (h[5] + f) | 0; h[6] = (h[6] + g) | 0; h[7] = (h[7] + hh) | 0;
  }
  const out = new Uint8Array(32);
  for (let i = 0; i < 8; i++) {
    out[i * 4] = (h[i] >>> 24) & 0xff; out[i * 4 + 1] = (h[i] >>> 16) & 0xff;
    out[i * 4 + 2] = (h[i] >>> 8) & 0xff; out[i * 4 + 3] = h[i] & 0xff;
  }
  return out;
}

// --- The client's algorithm, byte for byte (spec §4).
const u8 = (s) => new TextEncoder().encode(s);
function machineIndices(id) {
  const d = sha256(new Uint8Array([...u8(id.trim().toLowerCase()), ...u8(DOMAIN)]));
  return [d[0] & 63, d[1] & 63, d[2] & 63, d[3] & 63];
}
function activationIndices(midx, appId = APP_ID) {
  const pre = [...u8(KEY), ...u8(appId)];
  const d = sha256(new Uint8Array([...pre, ...midx]));
  return [d[0] & 63, d[1] & 63, d[2] & 63, d[3] & 63];
}
const render = (idx) => idx.map((i) => WORDS[i]).join(SEP);
// The machine code is the table's own indices (the first hash), not the activation code.
const machineCodeOf = (id) => render(machineIndices(id));

function indicesOfCode(code) {
  const tokens = code.trim().split(SEP).filter((t) => t.length > 0);
  if (tokens.length !== 4) throw new Error("需要 4 个词语，当前 " + tokens.length + " 个");
  return tokens.map((t) => {
    const i = WORDS.indexOf(t);
    if (i < 0) throw new Error("「" + t + "」不在词表中");
    return i;
  });
}

// --- Self-test: the embedded golden vectors must hold, word for word.
function selfTest() {
  const tbody = document.querySelector("#selftest-table tbody");
  const vectors = __VECTORS__;
  let pass = 0;
  for (const v of vectors) {
    const mc = machineCodeOf(v.machine_id);
    const ac = render(activationIndices(machineIndices(v.machine_id)));
    const ok = mc === v.machine_code && ac === v.activation_code;
    if (ok) pass++;
    const tr = document.createElement("tr");
    tr.innerHTML = "<td></td><td></td><td></td><td></td>";
    tr.children[0].textContent = v.name || v.machine_id;
    tr.children[1].textContent = mc;
    tr.children[2].textContent = ac;
    tr.children[3].textContent = ok ? "一致" : "不一致（期望 " + v.activation_code + "）";
    tr.children[3].className = ok ? "ok" : "bad";
    tbody.appendChild(tr);
  }
  const cross = __CROSS__;
  const mcross = render(activationIndices(machineIndices(cross.machine_id), cross.foreign_app_id));
  const crossOk = mcross === cross.foreign_activation_code;
  if (crossOk) pass++;
  const tr = document.createElement("tr");
  tr.innerHTML = "<td></td><td></td><td></td><td></td>";
  tr.children[0].textContent = "交叉隔离（" + cross.foreign_app_id + "）";
  tr.children[1].textContent = cross.machine_id;
  tr.children[2].textContent = mcross;
  tr.children[3].textContent = crossOk ? "一致" : "不一致（期望 " + cross.foreign_activation_code + "）";
  tr.children[3].className = crossOk ? "ok" : "bad";
  tbody.appendChild(tr);
  const badge = document.getElementById("selftest-badge");
  const text = document.getElementById("selftest-text");
  const all = pass === vectors.length + 1;
  badge.textContent = all ? "通过" : "失败";
  badge.className = "badge " + (all ? "ok" : "bad");
  text.textContent = all
    ? "自检通过：" + (vectors.length + 1) + " 条向量与客户端逐词一致"
    : (vectors.length + 1 - pass) + " 条向量不一致，结果不可信，勿用本页生成激活码";
}

// --- The page's two entries.
function generate() {
  const code = document.getElementById("machine-code").value;
  try {
    const midx = indicesOfCode(code);
    document.getElementById("result").textContent = render(activationIndices(midx));
    document.getElementById("error").textContent = "";
  } catch (e) {
    document.getElementById("result").textContent = "";
    document.getElementById("error").textContent = e.message;
  }
}
function copyResult() {
  const text = document.getElementById("result").textContent;
  if (text && navigator.clipboard) navigator.clipboard.writeText(text);
}
function generateFromId() {
  const id = document.getElementById("machine-id").value;
  if (!id.trim()) return;
  document.getElementById("id-machine-code").textContent = render(machineIndices(id));
  document.getElementById("id-activation-code").textContent = render(activationIndices(machineIndices(id)));
}
selfTest();
</script>
</body>
</html>
"""

if __name__ == "__main__":
    main()
