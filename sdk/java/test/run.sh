#!/usr/bin/env bash
set -euo pipefail

# Run from sdk/java so all paths below are relative to the Java SDK root.
cd "$(dirname "$0")/.."

if ! command -v javac >/dev/null 2>&1; then
    echo "SKIP javac not found"
    exit 0
fi
if ! command -v java >/dev/null 2>&1; then
    echo "SKIP java not found"
    exit 0
fi

echo "== java version =="
java -version

mkdir -p build/classes
# Do not compile bridge/: it depends on TeaVM and is experimental.
find src/main/java src/test/java examples -name '*.java' -print > build/sources.txt

echo "== javac =="
javac -d build/classes @build/sources.txt

echo "== WacTest =="
java -cp build/classes io.github.lasertsole.wac.sdk.WacTest

echo "OK"
