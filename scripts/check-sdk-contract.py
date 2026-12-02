#!/usr/bin/env python3
"""Static contract check for every language SDK.

The current runtime truth source is the Flat ABI in sdk/ABI.md. This script
verifies that each SDK implementation mentions all 13 imports, so a missing
language binding cannot silently ship.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

REQUIRED = [
    "log",
    "resource_new",
    "resource_len",
    "resource_read",
    "resource_drop",
    "ring_write",
    "ring_read",
    "provide",
    "get",
    "call",
    "effect",
    "on",
    "emit",
]

SOURCES = {
    "rust": ["sdk/rust/src/*.rs", "sdk/rust/examples/*.rs"],
    "c": ["sdk/c/include/*.h", "sdk/c/src/*.c", "sdk/c/examples/*.c"],
    "cpp": ["sdk/cpp/include/*.hpp", "sdk/cpp/src/*.cpp", "sdk/cpp/examples/*.cpp"],
    "go": ["sdk/go/wac/*.go", "sdk/go/examples/**/*.go"],
    "python": ["sdk/python/wac_sdk/*.py", "sdk/python/examples/*.py"],
    "java": ["sdk/java/src/main/java/**/*.java", "sdk/java/examples/*.java"],
    "csharp": ["sdk/csharp/src/*.cs", "sdk/csharp/examples/*.cs"],
    "javascript": ["sdk/javascript/src/*.mjs", "sdk/javascript/examples/*.mjs"],
}


def normalize(text: str) -> str:
    return re.sub(r"[^a-z0-9]", "", text.lower())


def collect(patterns: list[str]) -> str:
    chunks: list[str] = []
    for pattern in patterns:
        for path in sorted(ROOT.glob(pattern)):
            if "generated" in path.parts:
                continue
            chunks.append(path.read_text(encoding="utf-8", errors="replace"))
    return "\n".join(chunks)


def main() -> int:
    failures: list[str] = []
    for lang, patterns in SOURCES.items():
        text = normalize(collect(patterns))
        missing = [name for name in REQUIRED if normalize(name) not in text]
        if missing:
            failures.append(f"{lang}: missing {', '.join(missing)}")
        else:
            print(f"PASS {lang}: 13 Flat ABI symbols present")

    if failures:
        print("\nFAIL SDK contract:", file=sys.stderr)
        for failure in failures:
            print(f"  - {failure}", file=sys.stderr)
        return 1

    print("PASS all SDKs satisfy the Flat ABI contract")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
