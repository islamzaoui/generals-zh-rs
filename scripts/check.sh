#!/usr/bin/env bash
# Developer script (not used by CI or agents): format, lint, test and build.
# Usage: scripts/check.sh [--release]
# Runs every check; a failing check never blocks the next one.
# Output per check:
#   [PASS|FAIL] <CHECK>
#   <ERRORS>
set -u
cd "$(dirname "$0")/.."

profile=()
[ "${1:-}" = "--release" ] && profile=(--release)

failed=0

# run_check <name> <command...>
run_check() {
  local name="$1"; shift
  local out
  if out=$("$@" 2>&1); then
    echo "[PASS] $name"
  else
    echo "[FAIL] $name"
    [ -n "$out" ] && echo "$out"
    failed=$((failed + 1))
  fi
}

run_check "cargo fmt"        cargo fmt --all
run_check "file-length lint" bash scripts/check-file-length.sh 500
run_check "provenance lint"  bash scripts/check-provenance.sh
run_check "cargo clippy"     cargo clippy --workspace --all-targets --no-deps -- -D warnings
run_check "cargo test"       cargo test --workspace
run_check "cargo build"      cargo build --workspace "${profile[@]}"

[ "$failed" -eq 0 ] || exit 1
