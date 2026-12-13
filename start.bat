@echo off
setlocal EnableExtensions EnableDelayedExpansion
cd /d "%~dp0"
title xn-monitor

set "MODE=run"
if /i "%~1"=="dev" set "MODE=dev"

where cargo >nul 2>&1
if errorlevel 1 (
    echo [ERROR] cargo not found. Make sure Rust is installed and in PATH.
    pause
    exit /b 1
)

net session >nul 2>&1
if errorlevel 1 (
    echo.
    echo [Note] Not running as admin. CPU / motherboard temperature may show --.
    set /p "elevate=Elevate to get full temperatures? (Y/n, default Y): "
    if /i not "!elevate!"=="n" (
        echo Requesting administrator privilege...
        powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -ArgumentList '%MODE%' -Verb RunAs"
        exit /b 0
    )
    echo Continuing without admin.
)

echo.
if /i "%MODE%"=="dev" (
    echo Starting xn-monitor development watcher...
    powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\dev.ps1"
) else (
    echo Starting xn-monitor GUI...
    powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\launch.ps1"
)

set "EXITCODE=%errorlevel%"
if not "%EXITCODE%"=="0" (
    echo.
    echo [ERROR] xn-monitor exited with code %EXITCODE%.
    pause
)
exit /b %EXITCODE%
