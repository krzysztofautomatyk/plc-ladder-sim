<#
.SYNOPSIS
  Builds the Windows installers of a release on this computer.

.DESCRIPTION
  Registers this computer as a GitHub runner for ONE job, runs that job and takes
  the runner away again. The repository is public, so a runner must not stay
  registered: a pull request of a stranger could ask for it.

  Needs: gh (signed in, admin of the repository), git, Node.js 20+, Rust, and the
  GitHub runner. Give its folder once with -Source, or unpack it into -Folder from
  https://github.com/actions/runner/releases.

.EXAMPLE
  gh workflow run release.yml -f windows_runner=plc-release
  pwsh scripts/local-runner.ps1 -Source C:\actions-runner
#>
param(
  [string]$Folder = "$HOME\actions-runner-plc",
  [string]$Source,
  [string]$Repository = "krzysztofautomatyk/plc-ladder-sim"
)
$ErrorActionPreference = "Stop"

if (-not (Test-Path "$Folder\bin\Runner.Listener.exe")) {
  if (-not $Source) { throw "No runner in $Folder. See -Source and -Folder in the help of this script." }
  # Only the program: the registration of another runner must not come along.
  New-Item -ItemType Directory -Force $Folder | Out-Null
  foreach ($item in "bin", "externals", "config.cmd", "run.cmd", "run-helper.cmd.template") {
    Copy-Item -Recurse "$Source\$item" "$Folder\$item"
  }
}
if (Test-Path "$Folder\.runner") { throw "$Folder is registered already. Remove it with config.cmd remove." }

# `bash` of the job must be the one of Git, not the one of WSL.
$git = Split-Path (Split-Path (Get-Command git).Source)
$env:PATH = "$git\bin;$git\usr\bin;$env:PATH"

$token = gh api -X POST "repos/$Repository/actions/runners/registration-token" --jq .token
if ($LASTEXITCODE -ne 0 -or -not $token) { throw "No registration token. Is gh signed in as an admin?" }
$name = "plc-release-" + [guid]::NewGuid().ToString("N").Substring(0, 8)

Push-Location $Folder
try {
  & .\config.cmd --unattended --ephemeral --disableupdate --url "https://github.com/$Repository" `
    --token $token --name $name --labels plc-release --no-default-labels --work _work
  if ($LASTEXITCODE -ne 0) { throw "The runner was not registered." }
  & .\run.cmd
}
finally {
  # After its one job the runner is gone by itself. This is for an interrupted run.
  if (Test-Path "$Folder\.runner") {
    $token = gh api -X POST "repos/$Repository/actions/runners/remove-token" --jq .token
    & .\config.cmd remove --token $token
  }
  Pop-Location
}
