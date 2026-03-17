$ErrorActionPreference = "Stop"

$projectRoot = (Resolve-Path $PSScriptRoot).Path

Write-Host "Building NSIS installer (debug)..." -ForegroundColor Yellow
& (Join-Path $projectRoot "scripts\\tauri-bundle-nsis.ps1")

$outDir = Join-Path $projectRoot "src-tauri\\target\\debug\\bundle\\nsis"
if (Test-Path $outDir) {
  Write-Host "Output folder: $outDir" -ForegroundColor Green
  Get-ChildItem -Path $outDir -Filter "*setup*.exe" -ErrorAction SilentlyContinue | Select-Object -First 5 | ForEach-Object {
    Write-Host ("- " + $_.FullName)
  }
}

