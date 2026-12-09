@echo off
rem Build release reproductible : toolchain GNU + MinGW portable.
cd /d "%~dp0.."
set PATH=%USERPROFILE%\.cargo\bin;%USERPROFILE%\.local\mingw64\mingw64\bin;%PATH%
if exist build-done.txt del build-done.txt
cargo +stable-x86_64-pc-windows-gnu build --release > build.log 2>&1
echo %ERRORLEVEL% > build-done.txt
