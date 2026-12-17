#!/usr/bin/env bash
# 在 x64 宿主上组装银河麒麟 V10 SP1 aarch64 离线 deb 并做构建期硬门禁
# （参照 ZCode 的 packaging/kylin/v10-sp1/build-offline-deb.sh，载荷布局按 RustGIS 调整）。
#
# 依据 Kylin V10 SP1 离线 deb 规范：
# - 载荷 = ARM 构建 job 的产物（aarch64 的 rustgis / rustgis-cli + 图标）；
# - Depends 只声明真正的 ELF 依赖（libc6 (>= 2.31) + libgcc-s1）：窗口与 GPU 库
#   是运行时 dlopen 的，目标机桌面环境自带，不做严格 Depends（不同发行版包名差异太大），
#   它们由离线闭包携带、install-deps.sh 在裸机上补齐；
# - 构建后必须做两类自检：dpkg-deb -c 载荷断言 + 全量 ELF 的 GLIBC_ 符号扫描（<= 2.31）。
#
# 用法: build-offline-deb.sh <payload-dir> <closure-dir> <version> <out-dir>
set -euo pipefail

PAYLOAD="${1:?usage: build-offline-deb.sh <payload-dir> <closure-dir> <version> <out-dir>}"
CLOSURE_DIR="${2:?usage: build-offline-deb.sh <payload-dir> <closure-dir> <version> <out-dir>}"
VERSION="${3:?usage: build-offline-deb.sh <payload-dir> <closure-dir> <version> <out-dir>}"
OUT_DIR="${4:?usage: build-offline-deb.sh <payload-dir> <closure-dir> <version> <out-dir>}"

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
# 脚本在 <repo>/packaging/kylin/v10-sp1，上三级才是仓库根（多写一级会指到仓库的父目录）
REPO_ROOT=$(cd -- "$SCRIPT_DIR/../../.." && pwd)
GLIBC_MAX="2.31"
PACKAGE_NAME="rustgis"
DELIVERABLE="RustGIS-${VERSION}-kylin-v10-sp1-aarch64-glibc2.31-offline.deb"

for f in "$PAYLOAD/rustgis" "$PAYLOAD/rustgis-cli"; do
  [ -f "$f" ] || { echo "E: 载荷缺少 $f（ARM 构建产物不完整）" >&2; exit 1; }
done
for s in 32 64 128 256 512; do
  [ -f "$PAYLOAD/rustgis-${s}.png" ] || { echo "E: 载荷缺少图标 rustgis-${s}.png" >&2; exit 1; }
done
[ -x "$SCRIPT_DIR/install-deps.sh" ] || { echo "E: 缺少 install-deps.sh" >&2; exit 1; }
command -v dpkg-deb >/dev/null || { echo "E: 需要 dpkg-deb" >&2; exit 1; }
command -v objdump >/dev/null || { echo "E: 需要 objdump（binutils）" >&2; exit 1; }

[ -f "$REPO_ROOT/LICENSE" ] || { echo "E: 缺少仓库 LICENSE" >&2; exit 1; }
[ -f "$REPO_ROOT/THIRD-PARTY-LICENSES.txt" ] || { echo "E: 缺少 THIRD-PARTY-LICENSES.txt（先跑 cargo xtask notices）" >&2; exit 1; }

STAGING=$(mktemp -d)
trap 'rm -rf "$STAGING"' EXIT
mkdir -p "$STAGING/usr/bin" \
  "$STAGING/usr/share/applications" "$STAGING/usr/share/mime/packages" \
  "$STAGING/usr/share/icons/hicolor" "$STAGING/usr/share/doc/rustgis" \
  "$STAGING/usr/share/rustgis/deps" "$STAGING/DEBIAN"

# ---- 载荷 ----
install -m 0755 "$PAYLOAD/rustgis" "$STAGING/usr/bin/rustgis"
install -m 0755 "$PAYLOAD/rustgis-cli" "$STAGING/usr/bin/rustgis-cli"
install -m 0644 "$REPO_ROOT/packaging/linux/rustgis.desktop" "$STAGING/usr/share/applications/rustgis.desktop"
install -m 0644 "$REPO_ROOT/packaging/linux/rustgis-mime.xml" "$STAGING/usr/share/mime/packages/rustgis.xml"
for s in 32 64 128 256 512; do
  mkdir -p "$STAGING/usr/share/icons/hicolor/${s}x${s}/apps"
  install -m 0644 "$PAYLOAD/rustgis-${s}.png" "$STAGING/usr/share/icons/hicolor/${s}x${s}/apps/rustgis.png"
done
# MIME 类型图标：文件管理器（UKUI 的 peony 等）按 freedesktop 规则到 mimetypes/ 下找以
# MIME 类型命名的图标（application/x-rustgis-project），找不到就回退到文本/JSON 的通用图标，
# .rgis 因此显示不出自己的文件类型图标。
for s in 16 32 48 64 128 256; do
  mkdir -p "$STAGING/usr/share/icons/hicolor/${s}x${s}/mimetypes"
  install -m 0644 "$PAYLOAD/rustgis-${s}.png" "$STAGING/usr/share/icons/hicolor/${s}x${s}/mimetypes/application-x-rustgis-project.png"
done
install -m 0644 "$REPO_ROOT/LICENSE" "$STAGING/usr/share/doc/rustgis/copyright"
install -m 0644 "$REPO_ROOT/THIRD-PARTY-LICENSES.txt" "$STAGING/usr/share/doc/rustgis/THIRD-PARTY-LICENSES.txt"
install -m 0755 "$SCRIPT_DIR/install-deps.sh" "$STAGING/usr/share/rustgis/deps/install-deps.sh"
# 离线用户指南（帮助 › 学习资源 在本地浏览器打开）：随包分发的静态 HTML。
[ -d "$REPO_ROOT/share/user-guide" ] || { echo "E: 缺少 $REPO_ROOT/share/user-guide（先跑 scripts/build-user-guide-html.sh）" >&2; exit 1; }
install -d -m 0755 "$STAGING/usr/share/rustgis/user-guide"
cp -R "$REPO_ROOT/share/user-guide/." "$STAGING/usr/share/rustgis/user-guide/"
chmod -R a+r "$STAGING/usr/share/rustgis/user-guide"
# 维护者的激活码生成页不随包分发（能派生激活码，留在维护者手里）。

# ---- 随包标准地图（中国标准地图）----
# layer.addBundle 从 /usr/share/rustgis/china 就地读取（manifest.json + china.gpkg + 许可说明）。
# 缺载荷时跳过（deb 仍可装，只是没有随包标准地图条目），不视为构建失败。
if [ -d "$REPO_ROOT/packaging/china" ]; then
  install -d -m 0755 "$STAGING/usr/share/rustgis/china"
  cp -R "$REPO_ROOT/packaging/china/." "$STAGING/usr/share/rustgis/china/"
  chmod -R a+r "$STAGING/usr/share/rustgis/china"
else
  echo "W: 缺少 $REPO_ROOT/packaging/china（随包标准地图不随本 deb 分发）" >&2
fi

# ---- 离线依赖闭包 ----
deb_count=0
for deb in "$CLOSURE_DIR"/*.deb; do
  [ -e "$deb" ] || continue
  cp "$deb" "$STAGING/usr/share/rustgis/deps/"
  deb_count=$((deb_count + 1))
done
[ "$deb_count" -ge 1 ] || { echo "E: 闭包为空: $CLOSURE_DIR" >&2; exit 1; }
cp "$CLOSURE_DIR/closure-manifest.txt" "$STAGING/usr/share/rustgis/deps/closure-manifest.txt"

# ---- control ----
# Debian 排序上预发布版本要用 ~ 才排在正式版前（0.2.0~rc.1）；资产文件名保留原 dash 形式。
# sed 做替换：bash 的 ${VAR//-/~} 的替换串 ~ 会经历波浪号展开（变成 $HOME），deb 版本就毁了。
pkgver="$(printf '%s' "$VERSION" | sed 's/-/~/g')"
installed_size=$(du -sk --apparent-size "$STAGING/usr" | awk '{s+=$1} END {print s}')
cat > "$STAGING/DEBIAN/control" <<EOF
Package: ${PACKAGE_NAME}
Version: ${pkgver}
Section: science
Priority: optional
Architecture: arm64
Installed-Size: ${installed_size}
Depends: libc6 (>= ${GLIBC_MAX}), libgcc-s1
Maintainer: RustGIS <giswqs@gmail.com>
Homepage: https://rustgis.app
Description: Fast, open-source GIS for mapping, analyzing and sharing geospatial data (Kylin V10 SP1 aarch64 offline build)
 桌面端 + rustgis-cli（麒麟 V10 SP1 aarch64 离线构建）。内含离线依赖闭包
 （/usr/share/rustgis/deps）与补齐脚本 install-deps.sh：只装系统缺失的包，
 绝不升级已装组件。目标系统：银河麒麟桌面 V10 SP1（glibc 2.31，focal 同源）。
EOF

# ---- 维护脚本 ----
install -m 0755 "$SCRIPT_DIR/postinst" "$STAGING/DEBIAN/postinst"
install -m 0755 "$SCRIPT_DIR/postrm" "$STAGING/DEBIAN/postrm"

# ---- GLIBC 符号门禁（全量 ELF，构建期红线） ----
# 逐 ELF 用 objdump -T 取最高 GLIBC_ 引用；宿主 binutils 的 BFD 支持跨架构读取。
# 报告按版本倒序，超基线立即失败。
report_dir="$OUT_DIR"
mkdir -p "$report_dir"
scan_report="$report_dir/glibc-scan-report.txt"
: > "$scan_report"
max_seen="0"
while IFS= read -r -d '' f; do
  magic=$(head -c 4 "$f" | od -An -tx1 | tr -d ' \n')
  [ "$magic" = "7f454c46" ] || continue
  top=$(objdump -T "$f" 2>/dev/null | grep -oE 'GLIBC_[0-9.]+' | sort -uV | tail -1 || true)
  [ -n "$top" ] || continue
  top="${top#GLIBC_}"
  echo "$top $f" >> "$scan_report"
  higher=$(printf '%s\n%s\n' "$max_seen" "$top" | sort -V | tail -1)
  [ "$higher" = "$max_seen" ] || max_seen="$top"
done < <(find "$STAGING/usr" -type f -print0)
sort -rV -o "$scan_report" "$scan_report"

higher=$(printf '%s\n%s\n' "$GLIBC_MAX" "$max_seen" | sort -V | tail -1)
if [ "$higher" != "$GLIBC_MAX" ]; then
  echo "E: GLIBC 基线超标：载荷最高引用 ${max_seen} > 允许 ${GLIBC_MAX}" >&2
  echo "E: 超标文件（前 10）:" >&2
  head -10 "$scan_report" >&2
  echo "::error::GLIBC baseline violated: max GLIBC_${max_seen} > ${GLIBC_MAX} (Kylin V10 SP1 aarch64)" >&2
  exit 1
fi
echo "[deb] GLIBC 门禁通过：载荷最高引用 GLIBC_${max_seen} <= ${GLIBC_MAX}"

# ---- 构建 deb ----
mkdir -p "$OUT_DIR"
internal_deb="$OUT_DIR/${PACKAGE_NAME}_${pkgver}_arm64.deb"
dpkg-deb --build --root-owner-group -Zgzip "$STAGING" "$internal_deb"

# ---- 构建后载荷自检（dpkg-deb -c 断言，曾发生漏拷应用本体的事故） ----
listing=$(dpkg-deb -c "$internal_deb")
assert_entry() {
  local label="$1" pattern="$2" hits=0
  hits=$(printf '%s\n' "$listing" | grep -c -- "$pattern" || true)
  if [ "$hits" -lt 1 ]; then
    echo "E: 载荷自检失败：deb 中缺少 $label" >&2
    exit 1
  fi
}
assert_entry "应用本体 /usr/bin/rustgis" '\./usr/bin/rustgis$'
assert_entry "命令行 /usr/bin/rustgis-cli" '\./usr/bin/rustgis-cli$'
assert_entry "依赖补齐脚本" '\./usr/share/rustgis/deps/install-deps\.sh$'
assert_entry "桌面文件" '\./usr/share/applications/rustgis\.desktop$'
assert_entry "MIME 定义" '\./usr/share/mime/packages/rustgis\.xml$'
assert_entry "hicolor 图标" '\./usr/share/icons/hicolor/256x256/apps/rustgis\.png$'
assert_entry "MIME 类型图标" '\./usr/share/icons/hicolor/256x256/mimetypes/application-x-rustgis-project\.png$'
assert_entry "许可证公告" '\./usr/share/doc/rustgis/THIRD-PARTY-LICENSES\.txt$'
packed_debs=$(printf '%s\n' "$listing" | grep -c '\./usr/share/rustgis/deps/.*\.deb$' || true)
if [ "$packed_debs" -lt "$deb_count" ]; then
  echo "E: 载荷自检失败：闭包不完整（打包 $packed_debs / 预期 $deb_count）" >&2
  exit 1
fi

# ---- 元数据校验 ----
[ "$(dpkg-deb -f "$internal_deb" Architecture)" = "arm64" ] || { echo "E: Architecture 不是 arm64" >&2; exit 1; }
[ "$(dpkg-deb -f "$internal_deb" Package)" = "$PACKAGE_NAME" ] || { echo "E: Package 名不符" >&2; exit 1; }
[ "$(dpkg-deb -f "$internal_deb" Version)" = "$pkgver" ] || { echo "E: Version 不符" >&2; exit 1; }

# ---- 交付物命名与校验和 ----
cp "$internal_deb" "$OUT_DIR/$DELIVERABLE"
(
  cd "$OUT_DIR"
  sha256sum "$DELIVERABLE" > "$DELIVERABLE.sha256"
)
cp "$CLOSURE_DIR/closure-manifest.txt" "$OUT_DIR/closure-manifest.txt" 2>/dev/null || true

size_mb=$(du -m "$internal_deb" | cut -f1)
echo "[deb] 完成: $internal_deb (${size_mb}MB, 闭包 ${deb_count} 个)"
echo "[deb] 交付物: $OUT_DIR/$DELIVERABLE"
