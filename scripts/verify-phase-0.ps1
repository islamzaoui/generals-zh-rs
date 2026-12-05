
$ErrorActionPreference = "Continue"

$Root = (Get-Location).Path
$PinnedCommit = "1f876ba4bf6e582a6d50e37b6ebc715f2a573137"
$Submodule = Join-Path $Root "external/generals-game-code"

$Passed = 0
$Failed = 0

function Check($Name, $Condition, $Details = "") {
    if ($Condition) {
        Write-Host "[PASS] $Name $Details" -ForegroundColor Green
        $script:Passed++
    } else {
        Write-Host "[FAIL] $Name $Details" -ForegroundColor Red
        $script:Failed++
    }
}

Write-Host "`n=== PHASE 0 VERIFICATION ===" -ForegroundColor Cyan

# 1. Windows
Check "Windows 10/11" `
    ([Environment]::OSVersion.Platform -eq "Win32NT") `
    ([Environment]::OSVersion.Version.ToString())

# 2. Git
$Git = Get-Command git -ErrorAction SilentlyContinue
Check "Git installed" ($null -ne $Git)

# 3. Rust
$Rust = Get-Command rustc -ErrorAction SilentlyContinue
Check "Rust installed" ($null -ne $Rust)

if ($Rust) {
    rustc --version
    cargo --version
    rustup show active-toolchain
}

# 4. Required Rust target
$Targets = rustup target list --installed 2>$null
Check "MSVC target installed" `
    ($Targets -contains "x86_64-pc-windows-msvc")

# 5. Visual Studio C++ Build Tools
$VsWhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$VS = $null

if (Test-Path $VsWhere) {
    $VS = & $VsWhere -latest -products '*' `
        -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
        -property installationPath
}

Check "Visual Studio C++ Build Tools" `
    (-not [string]::IsNullOrWhiteSpace($VS))

# 6. MSVC linker
$Link = Get-Command link.exe -ErrorAction SilentlyContinue
Check "MSVC linker available in PATH" ($null -ne $Link)

# 7. Submodule
$SubmoduleExists = Test-Path $Submodule
Check "Upstream submodule exists" $SubmoduleExists

if ($SubmoduleExists) {
    $Head = git -C $Submodule rev-parse HEAD 2>$null
    Check "Upstream commit pinned correctly" `
        ($Head -eq $PinnedCommit) $Head

    $SubStatus = git submodule status -- external/generals-game-code
    Write-Host "Submodule status: $SubStatus"
}

# 8. Steamworks redistributable
$DllCandidates = @(
    "$Root\steam_api64.dll",
    "$Root\target\debug\steam_api64.dll",
    "$Root\target\release\steam_api64.dll",
    "$Root\external\steamworks-sdk\redistributable_bin\win64\steam_api64.dll",
    "$env:ProgramFiles(x86)\Steam\steamapps\common\Steamworks SDK\redistributable_bin\win64\steam_api64.dll"
)

$SteamDll = $DllCandidates | Where-Object { Test-Path $_ } |
    Select-Object -First 1

Check "Steamworks steam_api64.dll found" `
    ($null -ne $SteamDll) $SteamDll

# 9. Workspace lint
Write-Host "`nChecking Cargo workspace..." -ForegroundColor Cyan

cargo metadata --no-deps --format-version 1 *> $null
Check "Cargo workspace metadata" ($LASTEXITCODE -eq 0)

& "$PSScriptRoot/check-file-length.ps1" -MaxLines 500
Check "File-length lint (max 500 lines)" ($LASTEXITCODE -eq 0)

# 10. Summary
Write-Host "`n========== SUMMARY ==========" -ForegroundColor Cyan
Write-Host "Passed: $Passed" -ForegroundColor Green
Write-Host "Failed: $Failed" -ForegroundColor Red

if ($Failed -gt 0) {
    Write-Host "`nPhase 0 verification is NOT complete." -ForegroundColor Red
    exit 1
}

Write-Host "`nAll Phase 0 checks passed!" -ForegroundColor Green
exit 0
