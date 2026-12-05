#!/usr/bin/env python3
"""Build the maintainer's activation page (design/√注册与激活设计/rustgis-activation-tool.html)
from the single source of truth, crates/engine/activation/vectors.json: the 64-word table, the
constants and the golden vectors all come from that one file, so the page's SHA-256 can never
drift from the client's (spec §2: the table is loaded from one source, one copy in the repo).

The page derives activation codes, so it is for the maintainer only: it is not shipped with
any installer and the `design/` folder is git-ignored — keep it out of packages and commits.

The page is fully offline: its SHA-256 is a small pure-JS implementation (FIPS 180-4, the
padding done as ceil((len+9)/64)*64 blocks — the trap the spec's appendix describes), and on
load it re-derives every golden vector and shows whether each word matches. Regenerate after
vectors.json changes: `python scripts/build-activation-tool.py`.

The look is the maintainer-side 生成器 card of the design prototype ("RustGIS 离线激活 ——
界面设计原型.html", view 06): the 640pt tool-card, the gold 生成 button, the dashed green
output box and the gold warnbar.
"""

import json
import math
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
SPEC = ROOT / "crates" / "engine" / "activation" / "vectors.json"
OUT = ROOT / "design" / "√注册与激活设计" / "rustgis-activation-tool.html"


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
:root{
  --ink:#0B1B1D; --deep:#0E2225; --card:#17322F;
  --line:rgba(255,255,255,.10); --line-strong:rgba(255,255,255,.16);
  --gold:#E3A93C; --gold-dim:rgba(227,169,60,.14); --gold-line:rgba(227,169,60,.32);
  --green:#4FBF8B; --green-dim:rgba(79,191,139,.12);
  --red:#E2585E; --red-dim:rgba(226,88,94,.12);
  --text:#E9EFEA; --muted:#8FA5A1; --faint:#5E7370;
  --font:-apple-system,BlinkMacSystemFont,"Segoe UI","HarmonyOS Sans SC","Source Han Sans SC","Noto Sans CJK SC","Microsoft YaHei",sans-serif;
  --mono:"JetBrains Mono","SF Mono",ui-monospace,Menlo,Consolas,monospace;
}
*{box-sizing:border-box;margin:0;padding:0}
body{
  min-height:100vh;display:flex;justify-content:center;align-items:flex-start;padding:56px 20px 72px;
  color:var(--text);font:15px/1.65 var(--font);
  background:radial-gradient(1100px 480px at 50% -140px, rgba(227,169,60,.08), transparent 62%), var(--ink);
}
.wrap{width:640px;max-width:100%}
.eyebrow{font-size:11px;letter-spacing:.16em;font-weight:700;color:var(--gold)}
h1{font-size:24px;font-weight:600;margin-top:10px;display:flex;align-items:center;gap:10px}
h1 svg{flex:0 0 auto}
.desc{font-size:11.5px;color:var(--faint);margin-top:6px;line-height:1.7}

.card{background:var(--card);border:1px solid var(--line-strong);border-radius:16px;padding:24px 26px 20px;margin-top:16px}
.card h4{font-size:15px;font-weight:600;color:var(--text);display:flex;align-items:center;gap:8px}
.card .desc{margin-top:5px}
.tool-row{display:flex;gap:10px;align-items:stretch;margin-top:16px}
input{
  flex:1;height:42px;background:rgba(9,22,24,.7);border:1px solid var(--line-strong);border-radius:9px;
  color:var(--gold);font-family:var(--mono);font-size:15px;letter-spacing:.06em;padding:0 13px;outline:none;
}
input:focus{border-color:var(--gold-line);box-shadow:0 0 0 3px rgba(227,169,60,.1)}
.gen{all:unset;cursor:pointer;padding:0 20px;border-radius:9px;font-size:13px;font-weight:600;color:#132022;
  background:linear-gradient(180deg,#EFB94F,#DC9E2F)}
.gen:hover{filter:brightness(1.06)}
.out{
  margin-top:16px;border:1px dashed rgba(79,191,139,.35);background:rgba(9,22,24,.6);border-radius:10px;
  padding:12px 16px;display:flex;align-items:center;justify-content:space-between;gap:12px;min-height:52px;
}
.out .code{font-family:var(--mono);font-size:17px;font-weight:600;letter-spacing:.1em;color:var(--green);word-break:break-all}
.out .code.empty{color:#4E6561;font-weight:400;letter-spacing:.02em;font-size:12.5px;font-family:var(--font)}
.btn-sm{
  all:unset;cursor:pointer;flex:0 0 auto;height:30px;padding:0 13px;border-radius:8px;
  border:1px solid var(--line-strong);color:var(--muted);font-size:12px;font-family:var(--font);
}
.btn-sm:hover{color:var(--text);border-color:rgba(255,255,255,.3)}
.msg{margin-top:8px;font-size:12px;color:var(--red);min-height:18px}
.meta{display:flex;gap:22px;margin-top:14px;font-size:11px;color:var(--faint);font-family:var(--mono);flex-wrap:wrap}
.warnbar{margin-top:16px;font-size:11px;line-height:1.75;color:#B08A4E;background:rgba(227,169,60,.07);
  border:1px solid rgba(227,169,60,.18);border-radius:8px;padding:10px 12px}
.badge{display:inline-block;padding:2px 12px;border-radius:999px;font-size:12.5px;font-weight:600}
.badge.ok{background:var(--green-dim);color:var(--green)}
.badge.bad{background:var(--red-dim);color:var(--red)}
.selftest-text{font-size:12px;color:var(--muted)}
table{border-collapse:collapse;width:100%;font:12.5px/1.6 var(--mono);margin-top:14px}
th,td{text-align:left;padding:6px 8px;border-bottom:1px solid var(--line);vertical-align:top}
th{color:var(--faint);font-weight:600;font-family:var(--font);font-size:11.5px}
td.ok{color:var(--green);white-space:nowrap}
td.bad{color:var(--red);white-space:nowrap}
td:first-child{font-family:var(--font);color:var(--muted)}
.duo{display:grid;grid-template-columns:1fr;gap:12px;margin-top:16px}
.duo .lab{font-size:11.5px;color:var(--faint);margin-bottom:6px}
</style>
</head>
<body>
<div class="wrap">
  <div class="eyebrow">维护者工具 · 离线 · 不联网</div>
  <h1>
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="#E3A93C" stroke-width="1.8" stroke-linecap="round"><path d="M14.7 6.3a4 4 0 0 0 5 5l-9.4 9.4a2.1 2.1 0 0 1-3-3z"></path><path d="M9 3l3 3"></path></svg>
    RustGIS 激活码生成器
  </h1>
  <p class="desc">纯静态离线页面，不联网。算法与客户端逐字节一致：同一机器码在 RustGIS 与其他产品中生成不同激活码。打开本页先看自检——全部一致才可信。</p>

  <div class="card">
    <h4>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#E3A93C" stroke-width="1.8" stroke-linecap="round"><path d="M14.7 6.3a4 4 0 0 0 5 5l-9.4 9.4a2.1 2.1 0 0 1-3-3z"></path><path d="M9 3l3 3"></path></svg>
      机器码 → 激活码
    </h4>
    <div class="tool-row">
      <input id="machine-code" placeholder="粘贴用户机器码，如：高原-河流-湖泊-平原" autocomplete="off" spellcheck="false">
      <button class="gen" onclick="generate()">生成</button>
    </div>
    <div class="out">
      <span class="code empty" id="result">生成后出现在这里</span>
      <button class="btn-sm" id="copyBtn" onclick="copyResult()">复制</button>
    </div>
    <div class="msg" id="error"></div>
    <div class="meta">
      <span>词表 64 · 固定 4 词</span>
      <span>APP_ID = rustgis</span>
      <span>SHA-256 · 离线派生</span>
    </div>
  </div>

  <div class="card">
    <h4>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#E3A93C" stroke-width="1.8" stroke-linecap="round"><rect x="4" y="10" width="16" height="10" rx="2"></rect><path d="M8 10V7a4 4 0 0 1 8 0v3"></path></svg>
      机器标识 → 机器码 / 激活码
    </h4>
    <p class="desc">UUID / machine-id / MachineGuid 原值；自动去空白并转小写，一步出两码。</p>
    <div class="tool-row">
      <input id="machine-id" placeholder="如 3f2504e0-4f89-11d3-9a0c-0305e82c3301" autocomplete="off" spellcheck="false">
      <button class="gen" onclick="generateFromId()">生成</button>
    </div>
    <div class="duo">
      <div>
        <div class="lab">机器码</div>
        <div class="out"><span class="code empty" id="id-machine-code">生成后出现在这里</span></div>
      </div>
      <div>
        <div class="lab">激活码</div>
        <div class="out"><span class="code empty" id="id-activation-code">生成后出现在这里</span></div>
      </div>
    </div>
  </div>

  <div class="card">
    <h4>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#E3A93C" stroke-width="1.8" stroke-linecap="round"><path d="M20 6L9 17l-5-5"></path></svg>
      自检（金向量对拍）
    </h4>
    <p class="desc" style="margin-top:5px">每次打开本页，逐词重推 crates/engine/activation/vectors.json 的每条向量；任何一条不一致，下面的码都不能用。</p>
    <div style="display:flex;gap:12px;align-items:center;margin-top:12px">
      <span id="selftest-badge" class="badge">…</span>
      <span id="selftest-text" class="selftest-text"></span>
    </div>
    <table id="selftest-table">
      <thead><tr><th>向量</th><th>机器码</th><th>激活码</th><th>结果</th></tr></thead>
      <tbody></tbody>
    </table>
    <div class="warnbar">KEY 随分发物一起发布，门禁定位是「正版提示 + 防误用」，不是抗逆向机制。若要提高强度，改用 Ed25519 许可证签名（私钥只在维护者手里）。获取激活码：把本机机器码发至 license@fangyu.dev；试用期不延长。</div>
  </div>
</div>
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
function setOut(id, text) {
  const el = document.getElementById(id);
  el.textContent = text || "生成后出现在这里";
  el.classList.toggle("empty", !text);
}
function generate() {
  const code = document.getElementById("machine-code").value;
  const error = document.getElementById("error");
  try {
    const midx = indicesOfCode(code);
    setOut("result", render(activationIndices(midx)));
    error.textContent = "";
  } catch (e) {
    setOut("result", "");
    error.textContent = e.message;
  }
}
function copyResult() {
  const el = document.getElementById("result");
  if (!el.textContent || el.classList.contains("empty") || !navigator.clipboard) return;
  navigator.clipboard.writeText(el.textContent);
  const btn = document.getElementById("copyBtn");
  btn.textContent = "已复制";
  setTimeout(() => { btn.textContent = "复制"; }, 1200);
}
function generateFromId() {
  const id = document.getElementById("machine-id").value;
  if (!id.trim()) return;
  setOut("id-machine-code", render(machineIndices(id)));
  setOut("id-activation-code", render(activationIndices(machineIndices(id))));
}
// Enter in either input runs its own generation.
document.getElementById("machine-code").addEventListener("keydown", (e) => { if (e.key === "Enter") generate(); });
document.getElementById("machine-id").addEventListener("keydown", (e) => { if (e.key === "Enter") generateFromId(); });
selfTest();
</script>
</body>
</html>
"""

if __name__ == "__main__":
    main()
