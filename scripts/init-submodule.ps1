$ErrorActionPreference = "Stop"

$PinnedCommit = "a54a976724b7d794ce348160396f55fc38a861a5"
$SubmodulePath = "external/generals-game-code"
$RepoUrl = "https://github.com/TheSuperHackers/GeneralsGameCode.git"

if (-not (Test-Path "$SubmodulePath/.git")) {
    git submodule add -b weekly-2026-11-27 $RepoUrl $SubmodulePath
    if ($LASTEXITCODE -ne 0) {
        git submodule update --init --recursive $SubmodulePath
    }
}

git -C $SubmodulePath fetch --tags origin
git -C $SubmodulePath checkout $PinnedCommit
$Head = git -C $SubmodulePath rev-parse HEAD
Write-Host "Submodule $SubmodulePath is at $Head"
