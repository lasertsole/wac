#!/usr/bin/env bash
# Run the JavaScript SDK Flat ABI tests. No packages, no network needed.
set -uo pipefail

cd "$(dirname "$0")/.." || exit 1

if node test/test.mjs; then
  echo "PASS"
  exit 0
else
  echo "FAIL"
  exit 1
fi
