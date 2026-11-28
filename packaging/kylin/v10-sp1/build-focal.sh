#!/usr/bin/env bash
# 在裸 ubuntu:20.04 (focal) arm64 容器内原生编译 Rust release 二进制。
# 由 ARM runner（或 x64 + QEMU）宿主 docker run 调用——ZCode 验证过的形态；
# focal 容器把二进制的 glibc 需求固化到 2.31（目标麒麟 V10 SP1 的上限）。
#
# 用法（容器内）: build-focal.sh
# 前置：仓库已挂载到工作目录（cargo build 读 Cargo.toml，产物落 ./target）。
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive

# ---- apt 源：arm64 包在 ports.ubuntu.com/ubuntu-ports（archive.ubuntu.com 是
# amd64/i386 归档，不收 binary-arm64 索引——实测 404）；focal 仍在原地服务
# （未迁 old-releases）。Release 的 Valid-Until 已过期，必须显式关闭校验，云网络限时。
# 三套 suite 全要（closure job 已证明该组合可取）：只开 main 时版本连续性会断，
# apt 报 "held broken packages"。 ----
apt_log=/tmp/apt-prep.log
: > "$apt_log"
cat > /etc/apt/sources.list <<'EOF'
deb http://ports.ubuntu.com/ubuntu-ports focal main universe
deb http://ports.ubuntu.com/ubuntu-ports focal-updates main universe
deb http://ports.ubuntu.com/ubuntu-ports focal-security main universe
EOF
printf 'Acquire::http::Timeout "30";\nAcquire::https::Timeout "30";\nAcquire::Check-Valid-Until "false";\n' > /etc/apt/apt.conf.d/99-timeouts
if ! timeout 1200 apt-get update >>"$apt_log" 2>&1; then
  echo "[build-focal] E: apt-get update 失败：" >&2
  tail -30 "$apt_log" >&2
  exit 1
fi
if ! timeout 1200 apt-get install -y --no-install-recommends \
    build-essential pkg-config curl ca-certificates >>"$apt_log" 2>&1; then
  # 二次机会：让 apt 自修破损状态（held broken packages），冗长输出全留日志
  echo "[build-focal] apt-get install 未成功，--fix-broken 重试" >&2
  timeout 1200 apt-get -f install -y >>"$apt_log" 2>&1 || true
fi

# 硬门禁：工具链是否真齐（cargo 的实际前置）；缺了就响亮失败并 dump apt 输出。
missing=""
for c in cc gcc ar ld objdump pkg-config curl; do
  command -v "$c" > /dev/null || missing="$missing $c"
done
if [ -n "$missing" ]; then
  echo "[build-focal] E: 工具链不齐，缺:$missing —— apt 输出末 40 行：" >&2
  tail -40 "$apt_log" >&2
  exit 1
fi

# 工具链装进容器（每次运行全新；/repo 是宿主挂载，target/ 在同宿主的重跑间复用）。
if ! command -v rustup > /dev/null; then
  curl -fsSL -o /tmp/rustup-init.sh https://sh.rustup.rs
  sh /tmp/rustup-init.sh -y --profile minimal --default-toolchain stable
fi
export PATH="$HOME/.cargo/bin:$PATH"

cargo build --release --locked -p rustgis -p rustgis-cli
