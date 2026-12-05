#!/usr/bin/env bash
# Phase 0 verification (POSIX). The Windows-only checks (MSVC target, Visual Studio,
# link.exe) are in verify-phase-0.ps1; this version checks the portable parts.
set -u
cd "$(dirname "$0")/.."
ROOT="$(pwd)"
PINNED_COMMIT="1f876ba4bf6e582a6d50e37b6ebc715f2a573137"
SUBMODULE="external/generals-game-code"
passed=0
failed=0

check() { # name, condition-exit-code, details
  if [ "$2" -eq 0 ]; then echo "[PASS] $1 ${3:-}"; passed=$((passed + 1));
  else echo "[FAIL] $1 ${3:-}"; failed=$((failed + 1)); fi
}

echo; echo "=== PHASE 0 VERIFICATION ==="

command -v git >/dev/null 2>&1; check "Git installed" $?
command -v rustc >/dev/null 2>&1; rust=$?
check "Rust installed" $rust
if [ "$rust" -eq 0 ]; then rustc --version; cargo --version; rustup show active-toolchain 2>/dev/null; fi

if [ -e "$SUBMODULE/.git" ]; then
  check "Upstream submodule exists" 0
  head="$(git -C "$SUBMODULE" rev-parse HEAD 2>/dev/null)"
  [ "$head" = "$PINNED_COMMIT" ]; check "Upstream commit pinned correctly" $? "$head"
  echo "Submodule status: $(git submodule status -- "$SUBMODULE")"
else
  check "Upstream submodule exists" 1
fi

dll=""
for c in "$ROOT/steam_api64.dll" "$ROOT/target/debug/steam_api64.dll" "$ROOT/target/release/steam_api64.dll" \
         "$ROOT/external/steamworks-sdk/redistributable_bin/win64/steam_api64.dll"; do
  [ -f "$c" ] && { dll="$c"; break; }
done
[ -n "$dll" ]; check "Steamworks steam_api64.dll found" $? "$dll"

echo; echo "Checking Cargo workspace..."
cargo metadata --no-deps --format-version 1 >/dev/null 2>&1; check "Cargo workspace metadata" $?
bash scripts/check-file-length.sh 500; check "File-length lint (max 500 lines)" $?

echo; echo "========== SUMMARY =========="
echo "Passed: $passed"; echo "Failed: $failed"
if [ "$failed" -gt 0 ]; then echo; echo "Phase 0 verification is NOT complete."; exit 1; fi
echo; echo "All Phase 0 checks passed!"
