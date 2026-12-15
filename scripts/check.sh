#!/bin/sh
# Every check a commit must pass: format, build, tests, frontend types. Stops at the first failure.
set -e
cargo fmt --all --check
cargo build -q --workspace
cargo test -q --workspace >/dev/null
bun run check >/dev/null
echo "all checks passed"
