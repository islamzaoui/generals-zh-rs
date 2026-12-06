# Lint: every C++ source path cited in a Rust comment must exist in the pinned upstream tree.
# Usage: scripts/check-provenance.ps1
#
# AGENTS.md section 4 requires citing real paths under external/generals-game-code.
# This script scans Rust comments for path-like `.cpp` / `.h` / `.inl` references and
# verifies each one against the submodule checkout.
$Root = Split-Path -Parent $PSScriptRoot
$Upstream = Join-Path $Root "external/generals-game-code"

if (-not (Test-Path $Upstream)) {
    Write-Host "provenance lint: external/generals-game-code is not present; skipping"
    exit 0
}

$Fail = 0
$Pattern = '(?:[A-Za-z0-9_.\-]+/)+[A-Za-z0-9_.\-]+\.(?:cpp|h|inl)'

Get-ChildItem -Path (Join-Path $Root "crates") -Recurse -Filter *.rs -File |
    Where-Object { $_.FullName -notmatch '[\/]target[\/]' } |
    Sort-Object FullName |
    ForEach-Object {
        $file = $_
        $lineNumber = 0
        foreach ($line in [System.IO.File]::ReadAllLines($file.FullName)) {
            $lineNumber++
            $trimmed = $line.TrimStart()
            if (-not ($trimmed.StartsWith("//") -or $trimmed.StartsWith("/*") -or $trimmed.StartsWith("*"))) {
                continue
            }
            foreach ($match in [regex]::Matches($line, $Pattern)) {
                $path = $match.Value.Replace('\', '/')
                if ($path.StartsWith('http')) { continue }
                $path = $path -replace '^external/generals-game-code/', ''
                if (-not (Test-Path (Join-Path $Upstream $path))) {
                    $rel = $file.FullName.Substring($Root.Length + 1).Replace('\', '/')
                    Write-Host "error: ${rel}:${lineNumber} cites missing upstream path $path"
                    $Fail++
                }
            }
        }
    }

if ($Fail -gt 0) {
    Write-Host "provenance lint: $Fail citation(s) do not exist at the pinned revision"
    exit 1
}
Write-Host "provenance lint: OK"
exit 0
