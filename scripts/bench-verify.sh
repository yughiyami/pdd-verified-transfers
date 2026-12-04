#!/usr/bin/env bash
# Runs verification BENCH_RUNS (default 10) times and records mean/stddev seconds.
source "$(dirname "$0")/_env.sh"
"$PY" scripts/pdd_stats.py bench
