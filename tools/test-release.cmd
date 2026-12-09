@echo off
rem Tests release reproductibles : toolchain GNU + MinGW portable.
cd /d "%~dp0.."
set PATH=%USERPROFILE%\.cargo\bin;%USERPROFILE%\.local\mingw64\mingw64\bin;%PATH%
if exist test-done.txt del test-done.txt
cargo +stable-x86_64-pc-windows-gnu test --release > test.log 2>&1
echo %ERRORLEVEL% > test-done.txt
