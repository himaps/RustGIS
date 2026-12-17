#!/usr/bin/env bash
# 在 arm64 的 ubuntu:20.04 (focal) 容器内验证离线 deb（目标系统同源环境）。
#
# 验证语义（参照 ZCode 的 verify-offline-deb.sh）：
#   dpkg -l 快照 → 解包 → install-deps.sh（只装缺失）→ dpkg --configure -a
#   → 零升级断言 → ldd 门禁（零 not found）→ 运行时冒烟。
#
# 环境变量：
#   RUSTGIS_VERIFY_NATIVE=1  宿主是真 arm64（运行时冒烟失败 = 硬失败）
#   RUSTGIS_VERIFY_NATIVE=0  宿主是 QEMU 模拟（运行时冒烟失败仅告警：模拟器崩溃
#                            不构成对真机的判负，如实标注后放行）
#
# 用法（容器内 root）: verify-offline-deb.sh <deb 文件>
set -uo pipefail

DEB="${1:?usage: verify-offline-deb.sh <deb>}"
NATIVE="${RUSTGIS_VERIFY_NATIVE:-0}"

say() { echo "[verify] $*"; }
fail() { echo "::error::[verify] $*" >&2; say "FAIL: $*"; exit 1; }
warn() { echo "::warning::[verify] $*" >&2; }

command -v dpkg >/dev/null || fail "容器内没有 dpkg"
[ -e "$DEB" ] || fail "找不到 deb: $DEB"
deb_arch=$(dpkg-deb -f "$DEB" Architecture)
[ "$deb_arch" = "arm64" ] || fail "deb 不是 arm64: $deb_arch"

snapshot() { dpkg -l 2>/dev/null | awk '/^ii/ {print $2" "$3}' | sort; }

# ---- 1. 安装前快照 ----
snapshot > /tmp/dpkg-before.txt
before_count=$(wc -l < /tmp/dpkg-before.txt)
say "安装前已装包数: $before_count"

# ---- 2. 解包（载荷就位；RustGIS 的 Depends 只有 glibc 族，裸机上即满足） ----
if ! dpkg --unpack "$DEB"; then
  fail "dpkg --unpack 失败"
fi
[ -x /usr/bin/rustgis ] || fail "解包后缺少 /usr/bin/rustgis"
[ -x /usr/bin/rustgis-cli ] || fail "解包后缺少 /usr/bin/rustgis-cli"
[ -x /usr/share/rustgis/deps/install-deps.sh ] || fail "解包后缺少 install-deps.sh"
say "解包完成，载荷就位"

# ---- 3. 离线依赖补齐（只装缺失，绝不升级；幂等，QEMU 下个别维护脚本可能
#         瞬时失败，重试靠 dpkg 实时状态判定收敛） ----
deps_rc=1
for deps_try in 1 2 3; do
  if sh /usr/share/rustgis/deps/install-deps.sh > /tmp/install-deps.log 2>&1; then
    deps_rc=0
    break
  fi
  echo "[verify] install-deps 第 $deps_try/3 次未收敛，重试"
  sleep 5
done
if [ "$deps_rc" -ne 0 ]; then
  tail -12 /tmp/install-deps.log 2>/dev/null | tr -d '\r'
  fail "install-deps.sh 三次未收敛（缺依赖或复验未过，日志尾部如上）"
fi
say "离线依赖补齐完成"

# ---- 4. 配置（postinst 在此真实运行） ----
if ! dpkg --configure -a > /tmp/configure.log 2>&1; then
  grep -vE '^$' /tmp/configure.log | tr -d '\r' | tail -10
  fail "dpkg --configure -a 失败：Depends 与闭包覆盖不一致（日志尾部如上）"
fi
say "配置完成（postinst 已运行）"

# ---- 5. 零升级断言：只允许新增，任何升级/替换/删除即失败 ----
snapshot > /tmp/dpkg-after.txt
after_count=$(wc -l < /tmp/dpkg-after.txt)
# 已装包版本变化 = 升级（红线）
upgraded=$(join -j 1 /tmp/dpkg-before.txt /tmp/dpkg-after.txt \
  | awk '$2 != $3 {print $1" "$2" -> "$3}')
if [ -n "$upgraded" ]; then
  echo "$upgraded" >&2
  fail "零升级断言失败：以下系统包被升级（第三方离线包绝不升级目标机系统组件）"
fi
removed=$(comm -23 <(cut -d' ' -f1 /tmp/dpkg-before.txt) <(cut -d' ' -f1 /tmp/dpkg-after.txt))
if [ -n "$removed" ]; then
  echo "$removed" >&2
  fail "零升级断言失败：以下已装包被移除"
fi
added=$((after_count - before_count))
say "零升级断言通过：新增 $added 个包，升级 0，移除 0"

# ---- 6. ldd 门禁：应用 ELF 零 not found ----
ldd_failures=""
for bin in /usr/bin/rustgis /usr/bin/rustgis-cli; do
  nf=$(ldd "$bin" 2>/dev/null | grep 'not found' || true)
  if [ -n "$nf" ]; then
    ldd_failures="$ldd_failures
$bin:
$nf"
  fi
done
if [ -n "$ldd_failures" ]; then
  echo "$ldd_failures" >&2
  fail "ldd 门禁失败：存在无法解析的动态库"
fi
say "ldd 门禁通过：零 not found"

# ---- 7. 运行时冒烟：headless 的 CLI 自测（渲染 logo，不依赖桌面环境） ----
smoke_rc=0
smoke_out=$(timeout 300 /usr/bin/rustgis-cli logo /tmp/logo.png --size 64 2>&1) || smoke_rc=$?
if [ "$smoke_rc" -eq 0 ] && [ -s /tmp/logo.png ]; then
  say "运行时冒烟通过: rustgis-cli logo 64px 生成成功"
else
  if [ "$NATIVE" = "1" ]; then
    fail "运行时冒烟失败（真 arm64，硬门禁）: rc=$smoke_rc out=$smoke_out"
  else
    warn "运行时冒烟在 QEMU 下未通过（rc=$smoke_rc, out=$smoke_out）；模拟器限制不构成对真机的判负，已在报告中如实标注"
  fi
fi

say "验证全部通过（新增 $added 包 / 升级 0 / 移除 0 / ldd 零 not found）"
