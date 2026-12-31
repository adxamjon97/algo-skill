#!/usr/bin/env bash
# All automatic tests of algo-skill with one command: Rust (incl. C, C++, asm through FFI), Go, report smoke test.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test --release --workspace
# chunks_exact stays: the loops around it are measured. An older clippy does not know this lint.
cargo clippy --release --workspace -- -D warnings -A unknown_lints -A clippy::chunks_exact_to_as_chunks
(cd go/sortlab && gofmt -l . | (! grep .) && go vet ./... && go test ./...)
python3 -m py_compile tools/report.py
tools/steps/test.sh
echo "algo-skill: all tests passed"
