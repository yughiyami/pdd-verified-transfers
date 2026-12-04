#!/usr/bin/env bash
# Before/after evaluation of the naive v0 transfer (tests vs property tests vs Verus).
source "$(dirname "$0")/_env.sh"
"$PY" scripts/baseline.py
