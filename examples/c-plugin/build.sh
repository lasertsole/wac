#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

# 1. 从 WIT 生成 C 绑定
wit-bindgen c ../../wit/cordis.wit --out-dir generated

# 2. 用 wasi-sdk 编译到 wasm32-wasi（wasi-sdk 需自行安装并设 WASI_SDK_PATH）
: "${WASI_SDK_PATH:?set WASI_SDK_PATH to your wasi-sdk install}"
CC="$WASI_SDK_PATH/bin/clang"
SYSROOT="$WASI_SDK_PATH/share/wasi-sysroot"

"$CC" --target=wasm32-wasi --sysroot="$SYSROOT" -O2 \
  -Igenerated \
  plugin.c generated/cordis.c \
  -o c-plugin.wasm

# 3. 适配成 Component Model 组件并裁剪
wasm-tools component new c-plugin.wasm -o c-plugin.component.wasm \
  --adapt wasi_snapshot_preview1.reactor.wasm
wasm-opt -Oz c-plugin.component.wasm -o c-plugin.final.wasm
wasm-tools component strip c-plugin.final.wasm -o c-plugin.stripped.wasm

echo "built: c-plugin.stripped.wasm"
