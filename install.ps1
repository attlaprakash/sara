$ErrorActionPreference = "Stop"
$exe = Join-Path $PSScriptRoot "target\debug\sara.exe"
if (-not (Test-Path $exe)) {
    $exe = Join-Path $PSScriptRoot "target\release\sara.exe"
}
if (-not (Test-Path $exe)) {
    throw "sara.exe not found. Run 'cargo build -p arc-app --offline' first."
}
& $exe --install
