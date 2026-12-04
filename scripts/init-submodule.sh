#!/usr/bin/env bash
set -euo pipefail

PINNED_COMMIT="a54a976724b7d794ce348160396f55fc38a861a5"
SUBMODULE_PATH="external/generals-game-code"
REPO_URL="https://github.com/TheSuperHackers/GeneralsGameCode.git"

if [ ! -d "$SUBMODULE_PATH/.git" ] && [ ! -f "$SUBMODULE_PATH/.git" ]; then
  git submodule add -b weekly-2026-11-27 "$REPO_URL" "$SUBMODULE_PATH" || git submodule update --init --recursive "$SUBMODULE_PATH"
fi

git -C "$SUBMODULE_PATH" fetch --tags origin
git -C "$SUBMODULE_PATH" checkout "$PINNED_COMMIT"
echo "Submodule $SUBMODULE_PATH is at $(git -C "$SUBMODULE_PATH" rev-parse HEAD)"
