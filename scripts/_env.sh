#!/usr/bin/env bash
# Shared environment for the PDD scripts: locates Verus, Python and the repo root.
set -euo pipefail
export PYTHONUTF8=1
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
if ! command -v verus >/dev/null 2>&1 && ! command -v verus.exe >/dev/null 2>&1; then
  for d in "${VERUS_DIR:-}" "$ROOT/../tools/verus-x86-win" "$HOME/verus" "$ROOT/.verus"; do
    if [ -n "$d" ] && { [ -x "$d/verus" ] || [ -x "$d/verus.exe" ]; }; then export PATH="$d:$PATH"; break; fi
  done
fi
if command -v verus >/dev/null 2>&1; then export VERUS=verus; elif command -v verus.exe >/dev/null 2>&1; then export VERUS=verus.exe; else
  echo "error: verus not found. Set VERUS_DIR to the directory containing verus and cargo-verus." >&2; exit 2; fi
PY=""
for c in python3 python; do
  if command -v "$c" >/dev/null 2>&1 && "$c" -c "import sys; sys.exit(0)" >/dev/null 2>&1; then PY="$c"; break; fi
done
[ -n "$PY" ] || { echo "error: python not found" >&2; exit 2; }
export PY
mkdir -p results
