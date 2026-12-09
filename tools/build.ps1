# Compile Papier sous Windows sans Visual Studio, avec MinGW portable.
# Usage : powershell -ExecutionPolicy Bypass -File tools\build.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$mingw = "$env:USERPROFILE\.local\mingw64\mingw64\bin"
if (-not (Test-Path "$mingw\x86_64-w64-mingw32-gcc.exe")) {
    throw "MinGW introuvable dans $mingw (voir README, section Construire)."
}
$env:Path = "$env:USERPROFILE\.cargo\bin;$mingw;$env:Path"

$toolchain = "stable-x86_64-pc-windows-gnu"
if (-not (& rustup toolchain list | Select-String -SimpleMatch $toolchain)) {
    rustup toolchain install $toolchain --profile minimal --component cargo,rust-std
}

cargo "+$toolchain" build --release
if ($LASTEXITCODE -ne 0) { throw "la compilation a echoue" }

New-Item -ItemType Directory -Force -Path "$root\dist" | Out-Null
Copy-Item "$root\target\release\papier.exe" "$root\dist\papier.exe" -Force
$size = [math]::Round((Get-Item "$root\dist\papier.exe").Length / 1MB, 2)
Write-Host "OK : dist\papier.exe ($size Mo)"
