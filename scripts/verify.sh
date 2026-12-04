#!/usr/bin/env bash
# Verifies the verified crate with Verus (cargo-verus integration + direct run) and records time.
source "$(dirname "$0")/_env.sh"
"$PY" scripts/pdd_stats.py verify
