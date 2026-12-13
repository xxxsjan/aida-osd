$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $Root

& cargo build -p xn-monitor --features no-console
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$metadataJson = & cargo metadata --no-deps --format-version 1 2>$null
if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace(($metadataJson -join "`n"))) {
    Write-Host "[ERROR] cargo metadata failed."
    exit 1
}
$metadata = ($metadataJson -join "`n") | ConvertFrom-Json
$exe = Join-Path ([string]$metadata.target_directory) "debug\xn-monitor.exe"
if (-not (Test-Path -LiteralPath $exe)) {
    Write-Host "[ERROR] executable not found: $exe"
    exit 1
}

$outputDir = Split-Path -Parent $exe
foreach ($dll in @("ohm_bridge.dll", "LibreHardwareMonitorLib.dll")) {
    $source = Join-Path $Root $dll
    if (Test-Path -LiteralPath $source) {
        Copy-Item -LiteralPath $source -Destination (Join-Path $outputDir $dll) -Force
    }
}

Start-Process -FilePath $exe -WorkingDirectory $Root