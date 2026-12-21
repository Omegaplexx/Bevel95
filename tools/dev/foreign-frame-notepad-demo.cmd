@echo off
setlocal
set "demo=%~dp0..\..\target\x86_64-pc-windows-gnu\debug\examples\foreign_frame.exe"
set "app=%SystemRoot%\System32\notepad.exe"
if not exist "%demo%" (
  echo Build the example first; see docs/foreign-frame-prototype.md.
  pause
  exit /b 1
)
if not exist "%app%" (
  echo Notepad is not installed at the expected path.
  pause
  exit /b 1
)
echo Notepad follows the current Bevel95 look.
echo Try dragging the caption and resizing the edges and corners.
echo Ctrl+Shift+F10 stops the frame. There is no time limit.
"%demo%" --launch "%app%" --theme auto
if errorlevel 1 pause
