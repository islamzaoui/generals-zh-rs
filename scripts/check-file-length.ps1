# Lint: no Rust source file under crates/ may exceed MaxLines (default 500) lines.
# Usage: scripts/check-file-length.ps1 [-MaxLines 500]
param([int]$MaxLines = 500)

$Root = Split-Path -Parent $PSScriptRoot
$Fail = 0
Get-ChildItem -Path (Join-Path $Root "crates") -Recurse -Filter *.rs -File |
    Where-Object { $_.FullName -notmatch '[\/]target[\/]' } |
    Sort-Object FullName |
    ForEach-Object {
        $lines = [System.IO.File]::ReadAllLines($_.FullName).Count
        if ($lines -gt $MaxLines) {
            $rel = $_.FullName.Substring($Root.Length + 1).Replace('\', '/')
            Write-Host "error: $rel has $lines lines (limit $MaxLines)"
            $Fail++
        }
    }

if ($Fail -gt 0) {
    Write-Host "file-length lint: $Fail file(s) exceed $MaxLines lines"
    exit 1
}
Write-Host "file-length lint: OK (limit $MaxLines lines)"
exit 0
