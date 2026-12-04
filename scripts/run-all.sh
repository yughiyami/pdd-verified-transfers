#!/usr/bin/env bash
# Regenerates every results/*.json and the receipt. Stops at the first failure.
source "$(dirname "$0")/_env.sh"
echo "== 1/7 verify";        "$PY" scripts/pdd_stats.py verify
echo "== 2/7 bench";         "$PY" scripts/pdd_stats.py bench
echo "== 3/7 mutation";      "$PY" scripts/mutate.py
echo "== 4/7 baseline";      "$PY" scripts/baseline.py
echo "== 5/7 tests";         "$PY" scripts/pdd_stats.py tests
echo "== 6/7 summary";       "$PY" scripts/pdd_stats.py summary
echo "== 7/7 receipt+docs";  "$PY" scripts/pdd_stats.py receipt && "$PY" scripts/pdd_stats.py summary >/dev/null && "$PY" scripts/pdd_stats.py docs
echo "done: results/summary.json results/receipt.json docs/pdd/09-receipt.md"
