#!/usr/bin/env bash
# Native C# SDK test: build libwac.so from the mock, then run the console tests.
# Missing toolchains are SKIPped so local runs stay green; CI installs dotnet 8.
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v dotnet >/dev/null 2>&1; then
    echo "SKIP dotnet not found"
    exit 0
fi
if ! command -v gcc >/dev/null 2>&1; then
    echo "SKIP gcc not found"
    exit 0
fi

echo "== build native mock =="
gcc -shared -fPIC -o tests/Native/libwac.so tests/Native/wac_mock.c

echo "== dotnet test =="
export LD_LIBRARY_PATH="$PWD/tests/Native${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
# Constrained CI/VMs may fail to reserve the default ARM64 GC heap.
export DOTNET_GCHeapHardLimit="${DOTNET_GCHeapHardLimit:-0x40000000}"
dotnet run --project tests

echo "OK"
