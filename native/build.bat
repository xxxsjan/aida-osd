@echo off
setlocal
cd /d "%~dp0"

call "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"
if errorlevel 1 (
    echo [ERROR] vcvars64.bat failed
    exit /b 1
)

echo [1/2] Compiling C++/CLI bridge...
cl /clr /LD /nologo /O2 /Fe:ohm_bridge.dll ohm_bridge.cpp
if errorlevel 1 (
    echo [ERROR] compilation failed
    exit /b 1
)

echo [2/2] Copying outputs to project root...
copy /Y ohm_bridge.dll ..\ohm_bridge.dll >nul
copy /Y ohm_bridge.lib ..\ohm_bridge.lib >nul
copy /Y LibreHardwareMonitorLib.dll ..\LibreHardwareMonitorLib.dll >nul

echo [OK] Built ohm_bridge.dll
endlocal
