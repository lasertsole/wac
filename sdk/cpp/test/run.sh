#!/bin/sh
# Native C++ SDK test: link the C SDK object with the C++ wrapper and mock host.
set -u

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
CPP_DIR=$(dirname "$HERE")
C_DIR="$CPP_DIR/../c"
CC=${CC:-gcc}
CXX=${CXX:-g++}
CFLAGS="-std=c11 -Wall -Wextra -Werror"
CXXFLAGS="-std=c++17 -Wall -Wextra -Werror"

TMP_DIR=$(mktemp -d)
trap 'rm -rf "$TMP_DIR"' EXIT INT TERM

COBJ="$TMP_DIR/wac_sdk.o"
BIN="$TMP_DIR/test_wac_sdk"

echo "[C++ SDK] compiling C SDK with $CC $CFLAGS"
if ! "$CC" $CFLAGS -I"$C_DIR/include" -c "$C_DIR/src/wac_sdk.c" -o "$COBJ"; then
    echo "[C++ SDK] FAIL: C SDK compilation failed"
    exit 1
fi

echo "[C++ SDK] compiling wrapper + test with $CXX $CXXFLAGS"
if ! "$CXX" $CXXFLAGS -I"$CPP_DIR/include" \
        "$CPP_DIR/src/wac_sdk.cpp" "$HERE/test_wac_sdk.cpp" "$COBJ" -o "$BIN"; then
    echo "[C++ SDK] FAIL: compilation failed"
    exit 1
fi

echo "[C++ SDK] running native mock-host test"
if "$BIN"; then
    echo "[C++ SDK] RESULT: PASS"
    exit 0
else
    echo "[C++ SDK] RESULT: FAIL (test binary exited non-zero)"
    exit 1
fi
