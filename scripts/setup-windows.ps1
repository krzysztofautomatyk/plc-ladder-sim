<#
.SYNOPSIS
  Sprawdza, czy ten komputer jest gotowy do pracy nad PLC Ladder Simulator Pro.

.DESCRIPTION
  Bez opcji niczego nie instaluje: pokazuje, co jest, a czego brakuje.
  -Install doinstalowuje brakujące programy przez winget (Windows zapyta o zgodę)
  i pobiera zależności projektu. Działa też w Windows PowerShell 5.1.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1
  powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1 -Install
#>
param([switch]$Install)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot)
$missing = New-Object System.Collections.Generic.List[string]

function Update-Path {
  $env:Path = [Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [Environment]::GetEnvironmentVariable("Path", "User") + ";$env:USERPROFILE\.cargo\bin"
}
function Show-Result([bool]$good, [string]$name, [string]$text) {
  if ($good) { Write-Host "  [OK]    $name  $text" -ForegroundColor Green }
  else { Write-Host "  [BRAK]  $name  $text" -ForegroundColor Yellow }
}
function Get-Version([string]$program, [string]$argument) {
  if (-not (Get-Command $program -ErrorAction SilentlyContinue)) { return $null }
  $text = (& $program $argument | Select-Object -First 1) -join ""
  if ($text -match "\d+\.\d+(\.\d+)?") { return [version]$Matches[0] }
  return $null
}
function Test-BuildTools {
  $where = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
  if (-not (Test-Path $where)) { return $false }
  return [bool](& $where -products * -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
}
function Test-WebView {
  $id = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
  $keys = "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$id", "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$id"
  return [bool]($keys | Where-Object { Test-Path $_ })
}
function Install-Program([string]$id, [string]$more) {
  if (-not (Get-Command winget -ErrorAction SilentlyContinue)) { throw "Brak programu winget. Zainstaluj 'App Installer' z Microsoft Store." }
  $list = @("install", "--id", $id, "--exact", "--source", "winget")
  if ($more) { $list += @("--override", $more) }
  & winget @list
  if ($LASTEXITCODE -ne 0) { Write-Warning "winget: $id zakończył się kodem $LASTEXITCODE" }
  Update-Path
}
function Confirm-Tool([string]$name, [scriptblock]$test, [string]$id, [string]$more = "") {
  $good = & $test
  if (-not $good -and $Install) {
    Write-Host "  Instaluję: $name"
    Install-Program $id $more
    $good = & $test
  }
  Show-Result ([bool]$good) $name ""
  if (-not $good) { $missing.Add($name) }
}

Write-Host "Programy potrzebne do pracy"
Confirm-Tool "Git" { Get-Command git -ErrorAction SilentlyContinue } "Git.Git"
Confirm-Tool "Node.js 22.12 lub nowszy" { (Get-Version node --version) -ge [version]"22.12" } "OpenJS.NodeJS.LTS"
Confirm-Tool "Visual Studio Build Tools (C++)" { Test-BuildTools } "Microsoft.VisualStudio.2022.BuildTools" "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
Confirm-Tool "Rust 1.88 lub nowszy" { (Get-Version rustc --version) -ge [version]"1.88" } "Rustlang.Rustup"
Confirm-Tool "WebView2" { Test-WebView } "Microsoft.EdgeWebView2Runtime"

Write-Host "Potrzebne do testów i wydań"
Confirm-Tool "PowerShell 7" { Get-Command pwsh -ErrorAction SilentlyContinue } "Microsoft.PowerShell"
Confirm-Tool "GitHub CLI" { Get-Command gh -ErrorAction SilentlyContinue } "GitHub.cli"
Confirm-Tool "Google Chrome (testy e2e)" { (Test-Path "$env:ProgramFiles\Google\Chrome\Application\chrome.exe") -or (Test-Path "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe") } "Google.Chrome"

Write-Host "Tylko Ty możesz to zrobić"
$signed = $false
if (Get-Command gh -ErrorAction SilentlyContinue) {
  # gh pisze na stderr, co w PowerShell 5.1 przerwałoby skrypt.
  $ErrorActionPreference = "Continue"
  & gh auth status *> $null
  $signed = $LASTEXITCODE -eq 0
  $ErrorActionPreference = "Stop"
}
Show-Result $signed "Logowanie do GitHuba" $(if (-not $signed) { "gh auth login" })
$key = Test-Path "$env:USERPROFILE\.tauri\plc-ladder-sim.key"
Show-Result $key "Klucz podpisu wydań" $(if (-not $key) { "przenieś ~/.tauri/plc-ladder-sim.key; potrzebny tylko do wydań" })
$tia = Test-Path "HKLM:\SOFTWARE\Siemens\Automation\Openness"
Show-Result $tia "TIA Portal z Openness" $(if (-not $tia) { "tylko do importu i transferu z TIA" })
if ($tia) {
  $member = [bool](& "$env:SystemRoot\System32\whoami.exe" /groups | Select-String "Siemens TIA Openness")
  Show-Result $member "Grupa 'Siemens TIA Openness'" $(if (-not $member) { "w aplikacji: TIA Portal > Sprawdź dostęp" })
}

if ($missing.Count) {
  Write-Host ""
  Write-Host "Brakuje: $($missing -join ', ')." -ForegroundColor Yellow
  if (-not $Install) { Write-Host "Uruchom jeszcze raz z opcją -Install." }
  else { Write-Host "Po instalacji otwórz nowe okno terminala i uruchom skrypt jeszcze raz." }
  exit 1
}
if ($Install) {
  Write-Host "Zależności projektu"
  & npm ci
  if ($LASTEXITCODE -ne 0) { throw "npm ci nie powiodło się" }
  & cargo fetch --locked --manifest-path src-tauri/Cargo.toml
  if ($LASTEXITCODE -ne 0) { throw "cargo fetch nie powiodło się" }
}
Write-Host ""
Write-Host "Gotowe. Start aplikacji: npm run tauri:dev" -ForegroundColor Green
