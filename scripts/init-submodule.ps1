$ErrorActionPreference = "Stop"

$PinnedCommit = "1f876ba4bf6e582a6d50e37b6ebc715f2a573137"
$SubmodulePath = "external/generals-game-code"
$RepoUrl = "https://github.com/TheSuperHackers/GeneralsGameCode.git"

if (-not (Test-Path "$SubmodulePath/.git")) {
    git submodule add -b weekly-2026-11-20 $RepoUrl $SubmodulePath
    if ($LASTEXITCODE -ne 0) {
        git submodule update --init --recursive $SubmodulePath
    }
}

git -C $SubmodulePath fetch --tags origin
git -C $SubmodulePath checkout $PinnedCommit
$Head = git -C $SubmodulePath rev-parse HEAD
Write-Host "Submodule $SubmodulePath is at $Head"
