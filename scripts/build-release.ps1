$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
npm run build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
npx tauri build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$nsis = Get-ChildItem -Path "src-tauri\target\release\bundle\nsis" -Filter "*.exe" | Select-Object -First 1
if (-not $nsis) { throw "NSIS installer was not produced." }
New-Item -ItemType Directory -Force -Path "release", "installer" | Out-Null
Copy-Item $nsis.FullName "release\GLASSCORE-setup.exe" -Force
Copy-Item $nsis.FullName "installer\GLASSCORE-setup.exe" -Force
Write-Output "Installer: $root\release\GLASSCORE-setup.exe"
