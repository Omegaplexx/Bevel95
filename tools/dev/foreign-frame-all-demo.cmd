@echo off
setlocal
set "demo=%~dp0..\..\target\x86_64-pc-windows-gnu\debug\examples\foreign_frame.exe"
if not exist "%demo%" (
  echo Build the example first; see docs/foreign-frame-prototype.md.
  pause
  exit /b 1
)
echo Applying the current Bevel95 look to compatible standard Win32 windows.
echo Ctrl+Shift+F10 removes ALL frames. No time limit.
"%demo%" --all --theme auto
if errorlevel 1 pause
