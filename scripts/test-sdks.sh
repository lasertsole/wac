#!/usr/bin/env bash
# Run multi-language SDK tests. Missing optional toolchains are reported as SKIP
# by each language script; CI installs them and runs the same entry point.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

LANG="${1:-all}"

run_one() {
  local name="$1"
  local script="$2"
  echo
  echo "=== SDK: $name ==="
  bash "$script"
}

case "$LANG" in
  rust)
    run_one rust sdk/rust/test/run.sh
    ;;
  c)
    run_one c sdk/c/test/run.sh
    ;;
  cpp)
    run_one cpp sdk/cpp/test/run.sh
    ;;
  python)
    run_one python sdk/python/test/run.sh
    ;;
  javascript|js)
    run_one javascript sdk/javascript/test/run.sh
    ;;
  go)
    run_one go sdk/go/test/run.sh
    ;;
  java)
    run_one java sdk/java/test/run.sh
    ;;
  csharp|dotnet)
    run_one csharp sdk/csharp/test/run.sh
    ;;
  contract)
    python3 scripts/check-sdk-contract.py
    ;;
  all)
    python3 scripts/check-sdk-contract.py
    run_one rust sdk/rust/test/run.sh
    run_one c sdk/c/test/run.sh
    run_one cpp sdk/cpp/test/run.sh
    run_one python sdk/python/test/run.sh
    run_one javascript sdk/javascript/test/run.sh
    run_one go sdk/go/test/run.sh
    run_one java sdk/java/test/run.sh
    run_one csharp sdk/csharp/test/run.sh
    echo
    echo "=== ALL SDK CHECKS COMPLETE ==="
    ;;
  *)
    echo "usage: $0 {all|rust|c|cpp|python|javascript|go|java|csharp|contract}" >&2
    exit 2
    ;;
esac
