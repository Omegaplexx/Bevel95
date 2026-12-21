@echo off
setlocal
set "demo=%~dp0..\..\target\x86_64-pc-windows-gnu\debug\examples\foreign_frame.exe"
if not exist "%demo%" (
  echo Build the example first; see docs/foreign-frame-prototype.md.
  pause
  exit /b 1
)
echo Character Map follows the current Bevel95 look, including its inactive state.
echo Drag the caption to move the window; release buttons to activate them.
echo Ctrl+Shift+F10 stops the frame. There is no time limit.
"%demo%" --launch "%SystemRoot%\System32\charmap.exe" --theme auto
if errorlevel 1 pause
