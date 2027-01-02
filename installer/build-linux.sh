#!/bin/sh
# 构建 MarkReader 的 Linux 安装包（.deb）与便携包（.tar.gz）。
#
# 用法（仓库根目录）：
#   sh installer/build-linux.sh [版本]
#
# 版本号默认取 Cargo.toml 的 version。输出：
#   target/installer/markreader_<版本>_amd64.deb
#   target/installer/markreader-v<版本>-linux-x86_64.tar.gz
#
# 需要先执行 cargo build --release；打包依赖 dpkg-deb、strip、objdump
# 与 python3 + Pillow（生成各尺寸 hicolor 图标）。
#
# 可用环境变量 MARKREADER_BIN 指定其他可执行文件（例如用 cargo zigbuild
# 针对较低 glibc 交叉编译的产物），默认用 target/release/markreader。
#
# 注意：deb 的 libc6 最低版本按二进制实际引用的 GLIBC_* 符号推算，
# 在较新发行版上构建的包只能安装到同等或更新的系统；发布用的包建议在
# 较老的基线系统（如 GitHub Actions 的 ubuntu-24.04）上构建。
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/target/installer"
bin=${MARKREADER_BIN:-$root/target/release/markreader}

if [ ! -x "$bin" ]; then
  echo "找不到 $bin：请先执行 cargo build --release" >&2
  exit 1
fi

version=${1:-}
if [ -z "$version" ]; then
  version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/Cargo.toml" | head -n 1)
fi
if [ -z "$version" ]; then
  echo "无法从 Cargo.toml 读取版本号" >&2
  exit 1
fi

# 二进制实际需要的最低 glibc 版本（用于 deb 的 Depends）
glibc_min=2.39
if command -v objdump >/dev/null 2>&1; then
  detected=$(objdump -T "$bin" 2>/dev/null \
    | grep -oE 'GLIBC_[0-9]+\.[0-9]+' \
    | sed 's/^GLIBC_//' \
    | sort -V \
    | tail -n 1 || true)
  if [ -n "$detected" ]; then
    glibc_min=$detected
  fi
fi

echo "构建 MarkReader $version 的 Linux 包（最低 glibc $glibc_min）"
rm -rf "$out/linux"
stage="$out/linux/markreader_${version}_amd64"
mkdir -p "$stage/DEBIAN" \
  "$stage/usr/bin" \
  "$stage/usr/share/applications" \
  "$stage/usr/share/icons/hicolor/scalable/apps" \
  "$stage/usr/share/doc/markreader"

# 可执行文件（strip 后体积约减到三分之一）
install -Dm755 "$bin" "$stage/usr/bin/markreader"
if command -v strip >/dev/null 2>&1; then
  strip --strip-all "$stage/usr/bin/markreader" 2>/dev/null || true
fi

# 桌面入口与矢量图标
install -Dm644 "$root/assets/markreader.desktop" \
  "$stage/usr/share/applications/markreader.desktop"
install -Dm644 "$root/assets/icon.svg" \
  "$stage/usr/share/icons/hicolor/scalable/apps/markreader.svg"

# 各尺寸 PNG 图标（hicolor 主题）
python3 - "$root/assets/icon.png" "$stage/usr/share/icons/hicolor" <<'PY'
import os
import sys
from PIL import Image

src, base = sys.argv[1], sys.argv[2]
img = Image.open(src).convert("RGBA")
for size in [16, 24, 32, 48, 64, 128, 256, 512]:
    target = os.path.join(base, f"{size}x{size}", "apps")
    os.makedirs(target, exist_ok=True)
    img.resize((size, size), Image.LANCZOS).save(os.path.join(target, "markreader.png"))
PY

# 文档与版权
install -Dm644 "$root/README.md" "$stage/usr/share/doc/markreader/README.md"
cat > "$stage/usr/share/doc/markreader/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: MarkReader
Source: https://github.com/xxyloker/MarkReader

Files: *
License: MIT
EOF

# 维护脚本：刷新图标缓存与桌面数据库
cat > "$stage/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = "configure" ]; then
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
  fi
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
  fi
fi
EOF
cat > "$stage/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = "remove" ] || [ "$1" = "purge" ]; then
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
  fi
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
  fi
fi
EOF
chmod 755 "$stage/DEBIAN/postinst" "$stage/DEBIAN/postrm"

installed_kb=$(du -sk "$stage" | cut -f1)
cat > "$stage/DEBIAN/control" <<EOF
Package: markreader
Version: $version
Architecture: amd64
Maintainer: MarkReader <https://github.com/xxyloker/MarkReader>
Section: editors
Priority: optional
Installed-Size: $installed_kb
Depends: libc6 (>= $glibc_min), libgcc-s1, libxcb1, libxcb-xkb1, libxkbcommon0, libxkbcommon-x11-0
Recommends: fonts-noto-cjk
Homepage: https://github.com/xxyloker/MarkReader
Description: 参考 Typora 的 GPUI 原生 Markdown 编辑器
 源码编辑 + 实时预览（GFM、公式、Mermaid 原生渲染），多套预置主题，
 支持导出独立 HTML 与纯 Rust 排版 PDF。
EOF

deb="$out/markreader_${version}_amd64.deb"
dpkg-deb --root-owner-group --build "$stage" "$deb" >/dev/null

# 便携包（tar.gz）：可执行文件 + 图标与桌面入口安装脚本 + README
tb="$out/linux/markreader-v${version}-linux-x86_64"
mkdir -p "$tb/assets"
install -m755 "$stage/usr/bin/markreader" "$tb/markreader"
for f in icon.png icon.svg markreader.desktop install-linux-icon.sh; do
  install -m644 "$root/assets/$f" "$tb/assets/$f"
done
chmod 755 "$tb/assets/install-linux-icon.sh"
install -m644 "$root/README.md" "$tb/README.md"
tarball="$out/markreader-v${version}-linux-x86_64.tar.gz"
tar -C "$out/linux" -czf "$tarball" "markreader-v${version}-linux-x86_64"

echo "安装包：$deb"
echo "便携包：$tarball"
