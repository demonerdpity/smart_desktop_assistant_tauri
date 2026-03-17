$ErrorActionPreference = "Stop"

$vswhere = "${env:ProgramFiles(x86)}\\Microsoft Visual Studio\\Installer\\vswhere.exe"
if (-not (Test-Path $vswhere)) {
  throw "vswhere not found at: $vswhere"
}

$installPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $installPath) {
  throw "Visual C++ Build Tools not found. Install VS Build Tools with VC tools + Windows SDK."
}

$devCmd = Join-Path $installPath "Common7\\Tools\\VsDevCmd.bat"
if (-not (Test-Path $devCmd)) {
  throw "VsDevCmd.bat not found at: $devCmd"
}

$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$cmdLine = "`"$devCmd`" -no_logo -arch=amd64 && set PATH=%USERPROFILE%\\.cargo\\bin;%PATH% && cd /d `"$projectRoot`" && npx tauri build --debug --bundles nsis"
cmd /c $cmdLine

