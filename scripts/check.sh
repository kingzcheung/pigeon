#!/bin/sh
# 统一校验：fmt / check / test / clippy，一次跑通（AGENTS 下班打卡）。
# 注意：bin 目标尚未接入 mtp-rs / futures-lite / rfd，manifest 级
# unused_dependency 警告属预期，M3/M4 接入 src/ 后消失。
set -e
cd "$(dirname "$0")/.."

echo "== cargo fmt --check =="
cargo fmt --check

echo "== cargo check =="
cargo check

echo "== cargo test =="
cargo test

echo "== 视图无硬编码色值（M1-1 验收）=="
if grep -rqE '0x[0-9A-Fa-f]{6}' src/ui/; then
    echo "fail: src/ui/ 含硬编码色值，必须走 theme.rs 语义 token"
    exit 1
fi

echo "== cargo clippy =="
cargo clippy --all-targets -- -D warnings

echo "全部校验通过"