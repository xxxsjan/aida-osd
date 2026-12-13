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

$metadataJson = & cargo metadata --no-deps --format-version 1 2>$null
if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace(($metadataJson -join "`n"))) {
    Write-Host "[ERROR] cargo metadata failed."
    exit 1
}
$metadata = ($metadataJson -join "`n") | ConvertFrom-Json
$exe = Join-Path ([string]$metadata.target_directory) "debug\xn-monitor.exe"
$outputDir = Split-Path -Parent $exe

# xn-monitor uses the windows subsystem, so it receives neither console Ctrl+C nor
# the close event of this window. Put it in a kill-on-close job object: whenever the
# launcher process goes away (Ctrl+C, force kill, window close), the kernel ends it.
if (-not ("XnJob" -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;

public static class XnJob
{
    [StructLayout(LayoutKind.Sequential)]
    private struct JOBOBJECT_BASIC_LIMIT_INFORMATION
    {
        public long PerProcessUserTimeLimit;
        public long PerJobUserTimeLimit;
        public uint LimitFlags;
        public UIntPtr MinimumWorkingSetSize;
        public UIntPtr MaximumWorkingSetSize;
        public uint ActiveProcessLimit;
        public UIntPtr Affinity;
        public uint PriorityClass;
        public uint SchedulingClass;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct IO_COUNTERS
    {
        public ulong ReadOperationCount;
        public ulong WriteOperationCount;
        public ulong OtherOperationCount;
        public ulong ReadTransferCount;
        public ulong WriteTransferCount;
        public ulong OtherTransferCount;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct JOBOBJECT_EXTENDED_LIMIT_INFORMATION
    {
        public JOBOBJECT_BASIC_LIMIT_INFORMATION BasicLimitInformation;
        public IO_COUNTERS IoInfo;
        public UIntPtr ProcessMemoryLimit;
        public UIntPtr JobMemoryLimit;
        public UIntPtr PeakProcessMemoryUsed;
        public UIntPtr PeakJobMemoryUsed;
    }

    private const int JobObjectExtendedLimitInformation = 9;
    private const uint JobObjectLimitKillOnJobClose = 0x2000;

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern IntPtr CreateJobObject(IntPtr attributes, string name);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool SetInformationJobObject(IntPtr job, int infoClass, IntPtr info, uint infoLength);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);

    private static IntPtr handle = IntPtr.Zero;

    public static void Create()
    {
        if (handle != IntPtr.Zero) return;
        handle = CreateJobObject(IntPtr.Zero, null);
        if (handle == IntPtr.Zero) throw new Win32Exception(Marshal.GetLastWin32Error());

        JOBOBJECT_EXTENDED_LIMIT_INFORMATION info = new JOBOBJECT_EXTENDED_LIMIT_INFORMATION();
        info.BasicLimitInformation.LimitFlags = JobObjectLimitKillOnJobClose;
        int size = Marshal.SizeOf(typeof(JOBOBJECT_EXTENDED_LIMIT_INFORMATION));
        IntPtr buffer = Marshal.AllocHGlobal(size);
        try
        {
            Marshal.StructureToPtr(info, buffer, false);
            if (!SetInformationJobObject(handle, JobObjectExtendedLimitInformation, buffer, (uint)size))
                throw new Win32Exception(Marshal.GetLastWin32Error());
        }
        finally
        {
            Marshal.FreeHGlobal(buffer);
        }
    }

    public static void Assign(int processId)
    {
        if (handle == IntPtr.Zero) throw new InvalidOperationException("job object is not created");
        using (Process process = Process.GetProcessById(processId))
        {
            if (!AssignProcessToJobObject(handle, process.Handle))
                throw new Win32Exception(Marshal.GetLastWin32Error());
        }
    }
}
"@
}

function Get-RunningApp {
    param([string]$Path)
    Get-Process -Name "xn-monitor" -ErrorAction SilentlyContinue | Where-Object {
        try {
            [string]::Equals($_.Path, $Path, [StringComparison]::OrdinalIgnoreCase)
        } catch {
            $false
        }
    }
}

function Copy-IfChanged {
    param([string]$Source, [string]$Destination)
    if (Test-Path -LiteralPath $Destination) {
        $sourceHash = Get-FileHashHex -Path $Source
        $destinationHash = Get-FileHashHex -Path $Destination
        if ($sourceHash -eq $destinationHash) {
            return
        }
    }
    Copy-Item -LiteralPath $Source -Destination $Destination -Force
}

$script:App = $null
$script:Stop = $false

function Stop-App {
    if ($null -eq $script:App) {
        return $true
    }
    if ($script:App.HasExited) {
        $script:App = $null
        return $true
    }

    Write-Host "[stop] stopping PID $($script:App.Id)"
    & taskkill /PID $script:App.Id /T /F 2>$null | Out-Null
    [void]$script:App.WaitForExit(3000)

    $stopped = $script:App.HasExited
    if (-not $stopped) {
        Write-Host "[stop] PID $($script:App.Id) is still running."
    }
    $script:App = $null
    return $stopped
}

$running = @(Get-RunningApp -Path $exe)
foreach ($process in $running) {
    Write-Host "[stop] stopping PID $($process.Id)"
    Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
}
if ($running.Count -gt 0) {
    Start-Sleep -Milliseconds 500
    if (@(Get-RunningApp -Path $exe).Count -gt 0) {
        Write-Host "[ERROR] xn-monitor is still running. Exit it from the tray or rerun as administrator."
        exit 1
    }
}

& cargo build -p xn-monitor --features no-console
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

if (-not (Test-Path -LiteralPath $exe)) {
    Write-Host "[ERROR] executable not found: $exe"
    exit 1
}

foreach ($dll in @("ohm_bridge.dll", "LibreHardwareMonitorLib.dll")) {
    $source = Join-Path $Root $dll
    if (Test-Path -LiteralPath $source) {
        try {
            Copy-IfChanged -Source $source -Destination (Join-Path $outputDir $dll)
        } catch {
            Write-Host "[WARN] cannot update $(Split-Path -Leaf $source). Using root copy as fallback."
        }
    }
}

try {
    [Console]::add_CancelKeyPress({
        param($sender, $eventArgs)
        $eventArgs.Cancel = $true
        $script:Stop = $true
    }) | Out-Null

    try {
        [XnJob]::Create()
    } catch {
        Write-Host "[WARN] cannot create job object: $($_.Exception.Message)"
    }

    $script:App = Start-Process -FilePath $exe -WorkingDirectory $Root -PassThru
    Start-Sleep -Milliseconds 300
    if ($script:App.HasExited) {
        Write-Host "[exit] xn-monitor exited immediately (code $($script:App.ExitCode))."
        $script:App = $null
        exit 1
    }

    try {
        [XnJob]::Assign($script:App.Id)
    } catch {
        Write-Host "[WARN] cannot bind xn-monitor to this window: $($_.Exception.Message)"
        Write-Host "       Closing this window may leave xn-monitor running."
    }

    Write-Host "[run] xn-monitor started (PID $($script:App.Id)); Ctrl+C or close this window stops it."

    while (-not $script:Stop -and -not $script:App.HasExited) {
        Start-Sleep -Milliseconds 300
    }

    if ($script:App.HasExited) {
        Write-Host "[exit] xn-monitor exited (code $($script:App.ExitCode))."
    }
} finally {
    [void](Stop-App)
}
