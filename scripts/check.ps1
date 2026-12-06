# Developer script (not used by CI or agents): format, lint, test and build.
# Usage: scripts/check.ps1 [-Release]
# Runs every check; a failing check never blocks the next one.
# Output per check:
#   [PASS|FAIL] <CHECK>
#   <ERRORS>
param([switch]$Release)

$ErrorActionPreference = "Continue"
Set-Location (Split-Path -Parent $PSScriptRoot)

$script:Failed = 0

function Run-Check($Name, [scriptblock]$Body) {
    $global:LASTEXITCODE = 0
    $out = & {
        $ErrorActionPreference = "Continue"
        & $Body 2>&1 | ForEach-Object { "$_" }
    }
    $code = $LASTEXITCODE
    if ($code -eq 0) {
        Write-Host "[PASS] $Name" -ForegroundColor Green
    } else {
        Write-Host "[FAIL] $Name" -ForegroundColor Red
        $text = ($out -join "`n").TrimEnd()
        if ($text) { Write-Host $text }
        $script:Failed++
    }
}

$Profile = @()
if ($Release) { $Profile = @("--release") }

Run-Check "cargo fmt"        { cargo fmt --all }
Run-Check "file-length lint" { & "$PSScriptRoot/check-file-length.ps1" -MaxLines 500 }
Run-Check "provenance lint"  { & "$PSScriptRoot/check-provenance.ps1" }
Run-Check "cargo clippy"     { cargo clippy --workspace --all-targets --no-deps -- -D warnings }
Run-Check "cargo test"       { cargo test --workspace }
Run-Check "cargo build"      { cargo build --workspace @Profile }

if ($script:Failed -gt 0) { exit 1 }
exit 0
