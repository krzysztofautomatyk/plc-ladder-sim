<#
.SYNOPSIS
  Builds a release for Windows and Linux on this computer and puts it in a draft.

.DESCRIPTION
  Windows is built here, Linux in WSL from the committed state of the repository.
  Nothing runs on GitHub. A Mac adds its files afterwards, see docs/RELEASES.md.
  -SkipLinux leaves Linux out, -Publish makes the draft the latest release.

.EXAMPLE
  pwsh scripts/release.ps1
  pwsh scripts/release.ps1 -Publish
#>
param(
  [string]$Distribution = "Ubuntu-22.04",
  [switch]$SkipLinux,
  [switch]$Publish
)
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Split-Path $PSScriptRoot)

if (git status --porcelain) { throw "Commit or remove your changes first: a release is built from a commit." }
if (-not (git branch -r --contains HEAD)) { throw "Push this commit first: the release tag points at it." }

Remove-Item -Recurse -Force release-assets -ErrorAction SilentlyContinue
node scripts/release.mjs build

if (-not $SkipLinux) {
  # WSL sees only the variables that are named here.
  $env:WSLENV = (@($env:WSLENV, "TAURI_SIGNING_PRIVATE_KEY_PASSWORD") | Where-Object { $_ }) -join ":"
  wsl -d $Distribution -- bash scripts/build-linux.sh
}

node scripts/release.mjs upload
if ($Publish) { node scripts/release.mjs publish }
else { Write-Host "Draft is ready. Check it, then: node scripts/release.mjs publish" }
