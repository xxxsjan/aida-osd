$ErrorActionPreference = "Stop"

# 部分环境下 Get-FileHash 不可用（模块路径异常），改用 .NET 直接计算 SHA256
function Get-FileHashHex {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) {
        return ""
    }
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        $sha = [System.Security.Cryptography.SHA256]::Create()
        $bytes = $sha.ComputeHash($stream)
        return ([System.BitConverter]::ToString($bytes)).Replace("-", "")
    } finally {
        $stream.Dispose()
    }
}

$Root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $Root

if ($null -eq (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "[error] cargo not found. Install Rust from https://rustup.rs first."
    exit 1
}

$metadataJson = & cargo metadata --no-deps --format-version 1 2>$null
if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace(($metadataJson -join "`n"))) {
    Write-Host "[error] cargo metadata failed; cannot locate the target directory."
    exit 1
}
$metadata = ($metadataJson -join "`n") | ConvertFrom-Json
$TargetRoot = [string]$metadata.target_directory
if ([string]::IsNullOrWhiteSpace($TargetRoot)) {
    Write-Host "[error] cargo did not report a target directory."
    exit 1
}

$OutDir = Join-Path $TargetRoot "debug"
$Exe = Join-Path $OutDir "xn-monitor.exe"
$RunsRoot = Join-Path (Join-Path $TargetRoot "dev-runs") "xn-monitor"
$RuntimeDlls = @("ohm_bridge.dll", "LibreHardwareMonitorLib.dll")

$WatchPaths = @()
foreach ($candidate in @(
    (Join-Path $Root "crates"),
    (Join-Path $Root "Cargo.toml"),
    (Join-Path $Root "rust-toolchain.toml")
)) {
    if (Test-Path -LiteralPath $candidate) {
        $WatchPaths += $candidate
    }
}

$script:App = $null
$script:Stop = $false

function Get-Fingerprint {
    $files = @()
    foreach ($path in $WatchPaths) {
        if (Test-Path -LiteralPath $path -PathType Container) {
            $files += Get-ChildItem -LiteralPath $path -Recurse -File -Force -ErrorAction SilentlyContinue
        } else {
            $item = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
            if ($null -ne $item) {
                $files += $item
            }
        }
    }

    if ($files.Count -eq 0) {
        return "empty"
    }

    $max = [DateTime]::MinValue
    $length = [long]0
    foreach ($file in $files) {
        if ($file.LastWriteTimeUtc -gt $max) {
            $max = $file.LastWriteTimeUtc
        }
        $length += $file.Length
    }
    return "{0}:{1}:{2}" -f $files.Count, $length, $max.Ticks
}

function Build-App {
    Write-Host "[build] cargo build -p xn-monitor"
    & cargo build -p xn-monitor
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[build] failed; keeping the current instance."
        return $false
    }
    if (-not (Test-Path -LiteralPath $Exe)) {
        Write-Host "[build] executable not found: $Exe"
        return $false
    }
    foreach ($dll in $RuntimeDlls) {
        $source = Join-Path $Root $dll
        if (Test-Path -LiteralPath $source) {
            Copy-Item -LiteralPath $source -Destination (Join-Path $OutDir $dll) -Force
        }
    }
    return $true
}

function Stop-App {
    if ($null -eq $script:App) {
        return $true
    }
    if ($script:App.HasExited) {
        $script:App = $null
        return $true
    }

    Write-Host "[stop] stopping PID $($script:App.Id)"
    & taskkill /PID $script:App.Id /T 2>$null | Out-Null
    [void]$script:App.WaitForExit(3000)

    if (-not $script:App.HasExited) {
        & taskkill /PID $script:App.Id /T /F 2>$null | Out-Null
        [void]$script:App.WaitForExit(2000)
    }

    $stopped = $script:App.HasExited
    if (-not $stopped) {
        Write-Host "[stop] PID $($script:App.Id) is still running."
    }
    $script:App = $null
    return $stopped
}

function Start-App {
    if (-not (Test-Path -LiteralPath $RunsRoot)) {
        New-Item -ItemType Directory -Path $RunsRoot | Out-Null
    }

    $runDir = Join-Path $RunsRoot ("run-" + (Get-Date -Format "yyyyMMdd-HHmmss-fff"))
    New-Item -ItemType Directory -Path $runDir | Out-Null

    $image = Join-Path $runDir "xn-monitor.exe"
    Copy-Item -LiteralPath $Exe -Destination $image
    foreach ($dll in $RuntimeDlls) {
        $src = Join-Path $OutDir $dll
        if (Test-Path -LiteralPath $src) {
            Copy-Item -LiteralPath $src -Destination (Join-Path $runDir $dll)
        }
    }

    $script:App = Start-Process -FilePath $image -WorkingDirectory $Root -PassThru -NoNewWindow
    Start-Sleep -Milliseconds 400
    if ($script:App.HasExited) {
        Write-Host "[run] process exited immediately (code $($script:App.ExitCode))."
        $script:App = $null
        return $false
    }

    Write-Host "[run] started PID $($script:App.Id)"
    Get-ChildItem -LiteralPath $RunsRoot -Directory |
        Where-Object { $_.FullName -ne $runDir } |
        Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    return $true
}

try {
    [Console]::add_CancelKeyPress({
        param($sender, $eventArgs)
        $eventArgs.Cancel = $true
        $script:Stop = $true
    }) | Out-Null

    $lastFingerprint = Get-Fingerprint
    $lastHash = ""

    if (-not (Build-App)) {
        exit 1
    }
    $lastHash = Get-FileHashHex -Path $Exe
    if (-not (Stop-App)) {
        Write-Host "[error] could not stop the previous instance."
        exit 1
    }
    [void](Start-App)

    Write-Host "[watch] watching crates/, Cargo.toml and rust-toolchain.toml; press Ctrl+C to quit."

    while (-not $script:Stop) {
        Start-Sleep -Milliseconds 500

        $fingerprint = Get-Fingerprint
        if ($fingerprint -eq $lastFingerprint) {
            continue
        }

        Start-Sleep -Milliseconds 300
        $lastFingerprint = Get-Fingerprint
        Write-Host "[watch] source change detected."

        if (-not (Build-App)) {
            continue
        }

        $hash = Get-FileHashHex -Path $Exe
        if ($hash -eq $lastHash -and $null -ne $script:App -and -not $script:App.HasExited) {
            Write-Host "[watch] executable unchanged; restart skipped."
            continue
        }

        if (-not (Stop-App)) {
            Write-Host "[watch] previous instance did not exit; new build was not started."
            continue
        }
        if (Start-App) {
            $lastHash = $hash
        }
    }
} finally {
    [void](Stop-App)
}