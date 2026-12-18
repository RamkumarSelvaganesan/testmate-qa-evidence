<#
.SYNOPSIS
  Developer pre-check for Windows: finds missing build tools and installs the
  latest stable version of each with winget. Safe to run again at any time.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\setup-dev.ps1          # check and install
  powershell -ExecutionPolicy Bypass -File scripts\setup-dev.ps1 -Check   # report only

.NOTES
  Every tool comes from its evergreen channel (winget latest, rustup stable,
  the WebView2 Evergreen runtime), never a version pinned here.
#>
param([switch]$Check)
$ErrorActionPreference = 'Stop'
$script:Missing = 0

function Ok($m)   { Write-Host "  [ok] $m" -ForegroundColor Green }
function Miss($m) { Write-Host "  [..] $m" -ForegroundColor Yellow }

function Install-Tool($what, [scriptblock]$cmd) {
  if ($Check) { Miss "${what}: missing (run without -Check to install)"; $script:Missing = 1; return }
  Write-Host "  -> installing $what"
  & $cmd
}

function Has($name) { [bool](Get-Command $name -ErrorAction SilentlyContinue) }

function Winget-Install($id) {
  winget install --id $id --exact --silent --accept-package-agreements --accept-source-agreements --source winget
}

Write-Host "Testmate QA Evidence developer pre-check (Windows)"

if (-not (Has 'winget')) { throw "winget (App Installer) is required. Install 'App Installer' from the Microsoft Store, then run again." }

# 1. Visual Studio Build Tools with the C++ workload (MSVC linker and Windows SDK)
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$hasMsvc = (Test-Path $vswhere) -and (& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
if ($hasMsvc) { Ok "Visual Studio C++ Build Tools" } else {
  Install-Tool "Visual Studio 2022 Build Tools (C++)" {
    winget install --id Microsoft.VisualStudio.2022.BuildTools --exact --silent --accept-package-agreements --accept-source-agreements `
      --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
  }
}

# 2. WebView2 Runtime (Evergreen: always the current version)
$wv = Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue
if (-not $wv) { $wv = Get-ItemProperty 'HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue }
if ($wv -and $wv.pv -and $wv.pv -ne '0.0.0.0') { Ok "WebView2 Runtime $($wv.pv)" } else {
  Install-Tool "WebView2 Runtime (Evergreen)" { Winget-Install 'Microsoft.EdgeWebView2Runtime' }
}

# 3. Rust (rustup, stable) + WebAssembly target
if (Has 'rustup') {
  if (-not $Check) { rustup toolchain install stable --profile minimal -c rustfmt -c clippy | Out-Null; rustup update stable | Out-Null }
  Ok "Rust $((rustc --version).Split(' ')[1])"
} else {
  Install-Tool "Rust (rustup, stable)" { Winget-Install 'Rustlang.Rustup'; $env:Path += ";$env:USERPROFILE\.cargo\bin"; rustup default stable }
}
if (Has 'rustup') {
  if ((rustup target list --installed) -contains 'wasm32-unknown-unknown') { Ok "wasm32-unknown-unknown target" } else {
    Install-Tool "wasm32-unknown-unknown target" { rustup target add wasm32-unknown-unknown }
  }
}

# 4. Node.js LTS
if (Has 'node') { Ok "Node.js $(node --version)" } else { Install-Tool "Node.js LTS" { Winget-Install 'OpenJS.NodeJS.LTS' } }

# 5. Tauri CLI (latest)
$tauri = $false; try { cargo tauri --version *> $null; $tauri = $LASTEXITCODE -eq 0 } catch {}
if ($tauri) { Ok "Tauri CLI" } else { Install-Tool "Tauri CLI (latest)" { cargo install tauri-cli --locked } }

Write-Host ""
if ($script:Missing -eq 0) { Write-Host "Ready. Run: cargo test --workspace" } else { Write-Host "Some tools are missing. Run scripts\setup-dev.ps1 to install them."; exit 2 }
