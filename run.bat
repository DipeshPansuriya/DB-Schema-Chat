@echo off
rem The app at http://127.0.0.1:5080 (run setup.bat once first).
rem run.bat --reset-password EMAIL prints a new password for that account and ends.
rem Not yet run on a Windows computer (2027-01-01).
setlocal

rem Double-clicked: keep the window open if the app ends with an error.
set "PAUSE_ON_ERROR="
if not "%~1"=="" goto :start
setlocal EnableDelayedExpansion
set "LINE=!cmdcmdline!"
if not "!LINE:%~nx0=!"=="!LINE!" (endlocal & set "PAUSE_ON_ERROR=1") else (endlocal)

:start
cd /d "%~dp0"
if errorlevel 1 exit /b 1
cargo run --release --offline --locked -p dbsc-app -- %*
set "RESULT=%ERRORLEVEL%"
if not "%RESULT%"=="0" if defined PAUSE_ON_ERROR pause
exit /b %RESULT%
