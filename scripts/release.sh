#!/bin/sh
# M5-2/3/4 发布链：release 构建 → 组装 .app → ad-hoc 签名 → DMG（拖入 Applications 即用）。
# 不做公证（M5-3 口径）；干净机器首启需右键「打开」放行。
set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

cargo build --release

# target 目录可能由 ~/.cargo/config.toml 指定（本机为 ~/.cache/target），问 cargo 拿
TARGET_DIR=$(cargo metadata --no-deps --format-version 1 2>/dev/null \
  | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
BIN="$TARGET_DIR/release/pigeon"

DIST=/tmp/pigeon-dist
rm -rf "$DIST"
mkdir -p "$DIST"
sh scripts/bundle.sh "$BIN" "$DIST"

APP="$DIST/Pigeon.app"
# ad-hoc 签名：无证书时 `codesign -s -`；标识符取 Info.plist 的 bundle id。
codesign --force --sign - "$APP"
codesign --verify --verbose=2 "$APP" 2>&1 | tail -2

# DMG：staging 目录放 app + Applications 软链，拖入即安装。
STAGE="$DIST/stage"
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "斑鸠助手" -srcfolder "$STAGE" -ov -format UDZO "$DIST/Pigeon-0.1.0.dmg"

ls -la "$DIST" | tail -4
echo "release ok: $DIST/Pigeon-0.1.0.dmg"