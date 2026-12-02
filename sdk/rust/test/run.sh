#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
SDK="$ROOT/sdk/rust"

echo "[Rust SDK] unit tests"
cargo test --manifest-path "$SDK/Cargo.toml" --quiet

if ! rustup target list --installed | grep -qx wasm32-unknown-unknown; then
  echo "[Rust SDK] FAIL wasm32-unknown-unknown target is not installed" >&2
  exit 1
fi

echo "[Rust SDK] build wasm provider"
cargo build --manifest-path "$SDK/Cargo.toml" \
  --target wasm32-unknown-unknown --example provider --quiet

echo "[Rust SDK] end-to-end cross-plugin call"
cd "$ROOT"
cargo run --quiet -p wac-cli -- run sdk/rust/examples/manifest.runnable.yml

echo "[Rust SDK] RESULT: PASS"
