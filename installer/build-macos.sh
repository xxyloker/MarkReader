#!/bin/sh
# 在 macOS 上构建 MarkReader 的 .app / .dmg / .zip（ad-hoc 签名）。
#
# 用法（仓库根目录）：
#   sh installer/build-macos.sh [版本] [目标...]
#
# 版本号默认取 Cargo.toml 的 version；目标默认为两个架构：
#   aarch64-apple-darwin x86_64-apple-darwin
#
# 输出（target/installer/）：
#   markreader-<版本>-<目标>.dmg
#   markreader-<版本>-<目标>.zip
#
# 需要 Xcode Command Line Tools（codesign / ditto / hdiutil）、Rust 目标
# （rustup target add aarch64-apple-darwin x86_64-apple-darwin）与 cargo-bundle
# （cargo install cargo-bundle --locked）。
#
# 注意：仅为 ad-hoc 签名，未做 Developer ID 签名与公证，首次打开需右键「打开」。
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/target/installer"

if ! command -v cargo-bundle >/dev/null 2>&1; then
  echo "缺少 cargo-bundle：请先执行 cargo install cargo-bundle --locked" >&2
  exit 1
fi

version=${1:-}
if [ -n "$version" ]; then
  shift
fi
if [ -z "$version" ]; then
  version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/Cargo.toml" | head -n 1)
fi
if [ -z "$version" ]; then
  echo "无法从 Cargo.toml 读取版本号" >&2
  exit 1
fi

if [ "$#" -gt 0 ]; then
  targets="$*"
else
  targets="aarch64-apple-darwin x86_64-apple-darwin"
fi

mkdir -p "$out"

for target in $targets; do
  case " aarch64-apple-darwin x86_64-apple-darwin " in
    *" $target "*) ;;
    *)
      echo "不支持的架构: $target（可选 aarch64-apple-darwin / x86_64-apple-darwin）" >&2
      exit 1
      ;;
  esac

  if ! rustup target list --installed 2>/dev/null | grep -qx "$target"; then
    echo "缺少 Rust 目标 $target：请先执行 rustup target add $target" >&2
    exit 1
  fi

  echo "构建 macOS 包 $version / $target"
  (cd "$root" && cargo bundle --release --target "$target")

  app=$(find "$root/target/$target/release/bundle/osx" -maxdepth 1 -name '*.app' 2>/dev/null | head -n 1)
  if [ -z "$app" ]; then
    echo "未找到 target/$target/release/bundle/osx 下的 .app：请确认 Cargo.toml 配置了 [package.metadata.bundle]" >&2
    exit 1
  fi

  # ad-hoc 签名（正式分发需 Developer ID 证书 + 公证）
  codesign --force --deep --sign - "$app"

  zip="$out/markreader-$version-$target.zip"
  dmg="$out/markreader-$version-$target.dmg"
  rm -f "$zip" "$dmg"
  ditto -c -k --keepParent "$app" "$zip"
  hdiutil create -quiet -volname "MarkReader" -srcfolder "$app" -ov -format UDZO "$dmg"
  echo "  → $zip"
  echo "  → $dmg"
done

echo "macOS 安装包已生成于 $out"
