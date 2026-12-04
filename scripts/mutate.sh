#!/usr/bin/env bash
# Mutation check: plants one bug per mutant and asserts that Verus rejects every one.
source "$(dirname "$0")/_env.sh"
"$PY" scripts/mutate.py
