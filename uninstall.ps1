$ErrorActionPreference = "Stop"
$exe = Join-Path $env:LOCALAPPDATA "Programs\Sara\sara.exe"
if (-not (Test-Path $exe)) {
    $exe = Join-Path $PSScriptRoot "target\debug\sara.exe"
}
if (Test-Path $exe) {
    & $exe --uninstall
} else {
    Write-Host "Sara Browser is not installed."
}
