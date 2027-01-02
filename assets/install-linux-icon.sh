#!/bin/sh
# 把 assets 中的应用图标安装到当前用户的 Linux 图标主题（hicolor）+ 桌面入口，
# 让 GNOME/KDE 等桌面按 app_id=markreader 显示任务栏 / 启动器图标。
#
# 用法：assets/install-linux-icon.sh [markreader 可执行文件路径]
# 默认指向 target/release/markreader。依赖 python3 + Pillow 缩放 PNG。
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="${1:-$root/target/release/markreader}"

python3 - "$root/assets/icon.png" "$data/icons/hicolor" <<'PY'
import os
import sys
from PIL import Image

src, base = sys.argv[1], sys.argv[2]
img = Image.open(src).convert("RGBA")
for size in [16, 24, 32, 48, 64, 128, 256, 512]:
    target = os.path.join(base, f"{size}x{size}", "apps")
    os.makedirs(target, exist_ok=True)
    img.resize((size, size), Image.LANCZOS).save(os.path.join(target, "markreader.png"))
print("icons installed to", base)
PY

mkdir -p "$data/icons/hicolor/scalable/apps" "$data/applications"
cp "$root/assets/icon.svg" "$data/icons/hicolor/scalable/apps/markreader.svg"

cat > "$data/applications/markreader.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=MarkReader
Comment=参考 Typora 的 GPUI 原生 Markdown 编辑器
Exec=$bin %F
Icon=markreader
Terminal=false
Categories=Office;TextEditor;
StartupWMClass=markreader
EOF

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$data/icons/hicolor" >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$data/applications" >/dev/null 2>&1 || true
fi
echo "desktop entry installed: $data/applications/markreader.desktop -> $bin"
