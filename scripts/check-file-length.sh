#!/usr/bin/env bash
# Lint: no Rust source file under crates/ may exceed MAX_LINES (default 500) lines.
# Usage: scripts/check-file-length.sh [max-lines]
set -u
max="${1:-${MAX_LINES:-500}}"
cd "$(dirname "$0")/.."
fail=0
while IFS= read -r -d '' file; do
  lines=$(wc -l < "$file" | tr -d ' ')
  if [ "$lines" -gt "$max" ]; then
    echo "error: $file has $lines lines (limit $max)"
    fail=$((fail + 1))
  fi
done < <(find crates -name '*.rs' -not -path '*/target/*' -print0 | sort -z)
if [ "$fail" -gt 0 ]; then
  echo "file-length lint: $fail file(s) exceed $max lines"
  exit 1
fi
echo "file-length lint: OK (limit $max lines)"
