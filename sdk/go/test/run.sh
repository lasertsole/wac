#!/usr/bin/env bash
set -euo pipefail

# Run from sdk/go so that ./... covers both the wac package and the example.
cd "$(dirname "$0")/.."

if ! command -v go >/dev/null 2>&1; then
    echo "SKIP go not found"
    exit 0
fi

echo "== go version =="
go version

echo "== go test ./... =="
go test ./...

echo "== wasm build check =="
GOOS=wasip1 GOARCH=wasm go build -o /dev/null ./examples/provider

echo "OK"
