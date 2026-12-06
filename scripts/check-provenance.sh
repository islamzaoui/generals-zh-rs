#!/usr/bin/env bash
# Lint: every C++ source path cited in a Rust comment must exist in the pinned upstream tree.
# Usage: scripts/check-provenance.sh
#
# AGENTS.md section 4 requires citing real paths under external/generals-game-code.
# This script scans Rust comments for path-like `.cpp` / `.h` / `.inl` references and
# verifies each one against the submodule checkout.
set -u
root="$(cd "$(dirname "$0")/.." && pwd)"
upstream="$root/external/generals-game-code"

if [ ! -d "$upstream" ]; then
  echo "provenance lint: external/generals-game-code is not present; skipping"
  exit 0
fi

failed=0
while IFS= read -r line; do
  file="${line%%:*}"
  rest="${line#*:}"
  line_number="${rest%%:*}"
  text="${rest#*:}"
  trimmed="${text#"${text%%[![:space:]]*}"}"
  case "$trimmed" in
    //*|/\**|'*'*) ;;
    *) continue ;;
  esac
  while IFS= read -r path; do
    [ -n "$path" ] || continue
    case "$path" in
      http*) continue ;;
    esac
    path="${path#external/generals-game-code/}"
    if [ ! -e "$upstream/$path" ]; then
      echo "error: ${file#"$root/"}:$line_number cites missing upstream path $path"
      failed=$((failed + 1))
    fi
  done < <(grep -oE '([A-Za-z0-9_.-]+/)+[A-Za-z0-9_.-]+\.(cpp|h|inl)' <<<"$text")
done < <(grep -rEn '\.(cpp|h|inl)' "$root/crates" --include='*.rs')

if [ "$failed" -gt 0 ]; then
  echo "provenance lint: $failed citation(s) do not exist at the pinned revision"
  exit 1
fi
echo "provenance lint: OK"
exit 0
