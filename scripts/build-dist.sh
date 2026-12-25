#!/usr/bin/env bash
# Static binaries for any x86-64-v3 Linux (no Rust/Go needed where they run): dist/lab, dist/sortlab.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p lab
(cd go/sortlab && CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o ../../dist/sortlab .)
mkdir -p dist && cp target/release/lab dist/lab
ls -la dist
