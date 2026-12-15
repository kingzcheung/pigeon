#!/bin/sh
# 打包 .app bundle（M5-1）：用法 bundle.sh <binary> <out-dir>
# 只组装结构；签名与 DMG 在 release.sh（M5-3/M5-4）。
set -eu

BIN=$1
OUT=$2
ROOT=$(cd "$(dirname "$0")/.." && pwd)
APP="$OUT/Pigeon.app"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/pigeon"
cp "$ROOT/assets/brand/Pigeon.icns" "$APP/Contents/Resources/Pigeon.icns"
cp "$ROOT/assets/brand/Info.plist" "$APP/Contents/Info.plist"
chmod +x "$APP/Contents/MacOS/pigeon"

echo "bundled: $APP"