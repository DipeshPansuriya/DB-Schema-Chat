@echo off
rem Setup after "git clone" on Windows. Safe to run again. Then start the app with run.bat
rem It installs no program. It makes .env if there is none, downloads the packages in Cargo.lock and builds the app.
rem Not yet run on a Windows computer (2027-01-01).
setlocal
cd /d "%~dp0"
if errorlevel 1 goto :no_folder

rem Double-clicked (no arguments, and cmd was started for this file): keep the window open at the end.
set "PAUSE_AT_END="
if not "%~1"=="" goto :start
setlocal EnableDelayedExpansion
set "LINE=!cmdcmdline!"
if not "!LINE:%~nx0=!"=="!LINE!" (endlocal & set "PAUSE_AT_END=1") else (endlocal)

:start
call :main
set "RESULT=%ERRORLEVEL%"
if defined PAUSE_AT_END pause
exit /b %RESULT%

:main
set "MISSING="

set "CARGO_VERSION="
for /f "tokens=2" %%v in ('cargo --version 2^>nul') do set "CARGO_VERSION=%%v"
if not defined CARGO_VERSION goto :no_rust
set "MAJOR=0"
set "MINOR=0"
for /f "tokens=1,2 delims=." %%a in ("%CARGO_VERSION%") do (set "MAJOR=%%a" & set "MINOR=%%b")
if %MAJOR% GTR 1 goto :rust_ok
if %MAJOR% EQU 1 if %MINOR% GEQ 100 goto :rust_ok
echo MISSING: Rust 1.100 or later, found %CARGO_VERSION%. Update with: rustup update stable
echo          https://www.rust-lang.org/tools/install
set "MISSING=1"
goto :compiler

:no_rust
echo MISSING: Rust 1.100 or later. Get it from https://www.rust-lang.org/tools/install
echo          If you have just installed it, open a new window and run this again.
set "MISSING=1"
goto :compiler

:rust_ok
echo Found: cargo %CARGO_VERSION%

:compiler
rem A Rust for the "gnu" target brings its own linker; the usual "msvc" one needs the Microsoft build tools.
rustc -vV 2>nul | findstr /c:"windows-gnu" >nul
if not errorlevel 1 goto :ollama
where cl >nul 2>&1
if not errorlevel 1 goto :ollama
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" goto :no_compiler
"%VSWHERE%" -latest -products * -requiresAny -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 Microsoft.VisualStudio.Component.VC.Tools.ARM64 -property installationPath 2>nul | findstr /r "." >nul
if not errorlevel 1 goto :ollama

:no_compiler
echo MISSING: the C compiler: the MSVC build tools that rustup asks for, "Desktop development with C++".
echo          https://visualstudio.microsoft.com/visual-cpp-build-tools/
set "MISSING=1"

:ollama
where ollama >nul 2>&1
if not errorlevel 1 goto :checked
if exist "%LOCALAPPDATA%\Programs\Ollama\ollama.exe" goto :checked
echo WARNING: Ollama was not found. The app starts without it, but the AI step needs it: https://ollama.com

:checked
if not defined MISSING goto :env_file
echo Setup stopped: install what is marked MISSING, then run this again.
exit /b 1

:env_file
rem .env: made from .env.example if absent. An existing value is never changed, and the key is never printed.
powershell -NoProfile -NonInteractive -Command "$ErrorActionPreference = 'Stop'; $path = Join-Path (Get-Location).ProviderPath '.env'; if (-not (Test-Path -LiteralPath $path)) { Copy-Item -LiteralPath '.env.example' -Destination $path; Write-Host 'Created .env from .env.example.' }; $lines = @([IO.File]::ReadAllLines($path)); if (@($lines -match '^\s*APP_MASTER_KEY\s*=\s*\S').Count -gt 0) { Write-Host '.env already has APP_MASTER_KEY: left as it is.'; exit 0 }; $bytes = New-Object byte[] 32; [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes); $new = 'APP_MASTER_KEY=' + [Convert]::ToBase64String($bytes); $at = -1; for ($n = 0; $n -lt $lines.Count; $n++) { if ($lines[$n] -match '^\s*APP_MASTER_KEY\s*=\s*$') { $at = $n; break } }; if ($at -ge 0) { $lines[$at] = $new } else { $lines += $new }; [IO.File]::WriteAllLines($path, [string[]]$lines); Write-Host 'Added a new random APP_MASTER_KEY to .env (not shown). Keep .env: saved passwords cannot be read without it.'"
if errorlevel 1 goto :no_env

echo Downloading the packages once from crates.io: cargo fetch --locked
cargo fetch --locked
if errorlevel 1 goto :no_fetch
echo Building the app. The first build takes some minutes.
cargo build --release --offline --locked -p dbsc-app
if errorlevel 1 goto :no_build

echo.
echo Done. Start the app with run.bat and open http://127.0.0.1:5080 (not localhost).
echo Tick "I am new: create my account", then pick the model in the AI step.
exit /b 0

:no_folder
echo Setup stopped: cannot open the folder of this file. Copy the project to a local drive.
pause
exit /b 1

:no_env
echo Setup stopped: could not write .env.
exit /b 1

:no_fetch
echo Setup stopped: the download did not finish. Check the internet connection and run this again.
exit /b 1

:no_build
echo Setup stopped: the build failed. The reason is above.
exit /b 1
