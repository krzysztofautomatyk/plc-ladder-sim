# The checks of every change, run on this computer. Stops at the first failure.
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Split-Path $PSScriptRoot)

npm ci
npm run build
npm test
npm run test:e2e
npm run check
npm run structure
npm audit
Set-Location src-tauri
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
if (Get-Command cargo-audit -ErrorAction SilentlyContinue) { cargo audit --deny warnings }
else { Write-Warning "cargo-audit is not installed: cargo install cargo-audit" }
