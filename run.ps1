$ErrorActionPreference = "Stop"

$projectRoot = (Resolve-Path $PSScriptRoot).Path

$releaseExe = Join-Path $projectRoot "src-tauri\\target\\release\\app.exe"
$debugExe = Join-Path $projectRoot "src-tauri\\target\\debug\\app.exe"

$exeToRun = $null
if (Test-Path $releaseExe) {
  $exeToRun = $releaseExe
} elseif (Test-Path $debugExe) {
  $exeToRun = $debugExe
}

if (-not $exeToRun) {
  Write-Host "app.exe not found. Building (debug, no bundle)..." -ForegroundColor Yellow
  & (Join-Path $projectRoot "scripts\\tauri-build.ps1")

  if (Test-Path $debugExe) {
    $exeToRun = $debugExe
  } elseif (Test-Path $releaseExe) {
    $exeToRun = $releaseExe
  } else {
    throw "Build finished but app.exe was not found under src-tauri\\target\\(debug|release)."
  }
}

Write-Host "Starting: $exeToRun" -ForegroundColor Green
Start-Process -FilePath $exeToRun

