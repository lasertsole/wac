#!/bin/sh
# Run the Python wac SDK unittest suite from any working directory.
set -eu

if python3 -m unittest discover -s "$(dirname "$0")" -v; then
    echo "PASS"
else
    echo "FAIL"
    exit 1
fi
