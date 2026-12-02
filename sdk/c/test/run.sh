#!/bin/sh
# Native C SDK test: compile SDK + mock host with gcc and run it.
set -u

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
C_DIR=$(dirname "$HERE")
CC=${CC:-gcc}
FLAGS="-std=c11 -Wall -Wextra -Werror"

TMP_DIR=$(mktemp -d)
trap 'rm -rf "$TMP_DIR"' EXIT INT TERM

BIN="$TMP_DIR/test_wac_sdk"

echo "[C SDK] compiling with $CC $FLAGS"
if ! "$CC" $FLAGS -I"$C_DIR/include" \
        "$C_DIR/src/wac_sdk.c" "$HERE/test_wac_sdk.c" -o "$BIN"; then
    echo "[C SDK] FAIL: compilation failed"
    exit 1
fi

echo "[C SDK] running native mock-host test"
if "$BIN"; then
    echo "[C SDK] RESULT: PASS"
    exit 0
else
    echo "[C SDK] RESULT: FAIL (test binary exited non-zero)"
    exit 1
fi
