#!/usr/bin/env bash
# Tests of the step timers: Python and Rust; the 1C one is checked by syntax only.
set -euo pipefail
cd "$(dirname "$0")"
uv run --no-project --with pytest pytest -q test_steps.py
out=$(mktemp -d -p "${TMPDIR:-/tmp}"); trap 'rm -r "$out"' EXIT
rustc --edition 2021 -D warnings --test steps.rs -o "$out/steps" && "$out/steps" -q
